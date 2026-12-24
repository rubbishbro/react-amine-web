use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{error::AppError, state::AppState};

#[derive(Debug, Serialize, ToSchema)]
pub struct MascotInfoResponse {
    pub name: String,
    pub configured: bool,
    pub greeting: String,
    pub capabilities: Vec<&'static str>,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MascotTurn {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MascotChatRequest {
    pub message: String,
    #[serde(default)]
    pub history: Vec<MascotTurn>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MascotChatResponse {
    pub name: String,
    pub reply: String,
}

#[derive(Debug, Deserialize)]
struct OpenAiChatResponse {
    choices: Vec<OpenAiChoice>,
}

#[derive(Debug, Deserialize)]
struct OpenAiChoice {
    message: OpenAiMessage,
}

#[derive(Debug, Deserialize)]
struct OpenAiMessage {
    content: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/v1/ai/mascot/info",
    tag = "ai",
    responses((status = 200, description = "Mascot metadata", body = MascotInfoResponse))
)]
pub async fn mascot_info(State(state): State<AppState>) -> Json<MascotInfoResponse> {
    let name = state.config.llm_mascot_name.clone();
    let configured = !state.config.llm_api_key.trim().is_empty();
    Json(MascotInfoResponse {
        greeting: format!("你好呀～我是{name}，想逛哪里都可以问我哦！"),
        name,
        configured,
        capabilities: vec!["站内功能引导", "社团介绍", "角色扮演闲聊"],
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/ai/mascot/chat",
    tag = "ai",
    request_body = MascotChatRequest,
    responses(
        (status = 200, description = "Mascot AI reply", body = MascotChatResponse),
        (status = 503, description = "LLM_API_KEY not configured")
    )
)]
pub async fn mascot_chat(
    State(state): State<AppState>,
    Json(payload): Json<MascotChatRequest>,
) -> Result<Json<MascotChatResponse>, AppError> {
    if state.config.llm_api_key.trim().is_empty() {
        return Err(AppError::ServiceUnavailable(
            "AI 服务未配置（LLM_API_KEY）".into(),
        ));
    }

    let message = payload.message.trim();
    if message.is_empty() || message.chars().count() > 4000 {
        return Err(AppError::BadRequest(
            "消息长度须在 1 到 4000 字符之间".into(),
        ));
    }

    let name = &state.config.llm_mascot_name;
    let system_prompt = format!(
        "你是辽宁省实验中学动漫社社区平台的站娘「{name}」，性格友善元气、回答简洁有趣，熟悉站内帖子、番剧时间表、私信和社团活动引导。"
    );

    let mut messages = vec![serde_json::json!({
        "role": "system",
        "content": system_prompt
    })];
    for turn in payload.history.into_iter().rev().take(10).rev() {
        if matches!(turn.role.as_str(), "user" | "assistant") {
            let text = turn.content.trim();
            if !text.is_empty() && text.chars().count() <= 4000 {
                messages.push(serde_json::json!({
                    "role": turn.role,
                    "content": text
                }));
            }
        }
    }
    messages.push(serde_json::json!({
        "role": "user",
        "content": message
    }));

    let endpoint = format!(
        "{}/chat/completions",
        state.config.llm_base_url.trim_end_matches('/')
    );
    let body = serde_json::json!({
        "model": state.config.llm_model,
        "messages": messages,
        "max_tokens": state.config.llm_mascot_max_tokens,
        "temperature": 0.7
    });

    let res: OpenAiChatResponse = state
        .http_client
        .post(&endpoint)
        .bearer_auth(&state.config.llm_api_key)
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::Upstream(e.to_string()))?
        .error_for_status()
        .map_err(|e| AppError::Upstream(e.to_string()))?
        .json()
        .await
        .map_err(|e| AppError::Upstream(e.to_string()))?;

    let reply = res
        .choices
        .into_iter()
        .next()
        .and_then(|c| c.message.content)
        .unwrap_or_else(|| "小安刚才走神啦，可以再说一遍吗～".to_string());

    Ok(Json(MascotChatResponse {
        name: name.clone(),
        reply,
    }))
}
