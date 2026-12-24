use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::mascot_settings::{Settings, load};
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
pub async fn mascot_info(
    State(state): State<AppState>,
) -> Result<Json<MascotInfoResponse>, AppError> {
    let (settings, _) = load(&state).await?;
    let configured = settings.configured(&state.config);
    let name = settings.name;
    Ok(Json(MascotInfoResponse {
        greeting: format!("你好呀～我是{name}，想逛哪里都可以问我哦！"),
        name,
        configured,
        capabilities: vec!["站内功能引导", "社团介绍", "角色扮演闲聊"],
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/ai/mascot/chat",
    tag = "ai",
    request_body = MascotChatRequest,
    responses(
        (status = 200, description = "Mascot AI reply", body = MascotChatResponse),
        (status = 503, description = "Mascot is disabled or not configured")
    )
)]
pub async fn mascot_chat(
    State(state): State<AppState>,
    Json(payload): Json<MascotChatRequest>,
) -> Result<Json<MascotChatResponse>, AppError> {
    let message = payload.message.trim();
    if message.is_empty() || message.chars().count() > 4000 {
        return Err(AppError::BadRequest(
            "消息长度须在 1 到 4000 字符之间".into(),
        ));
    }

    let (settings, _) = load(&state).await?;
    if !settings.configured(&state.config) {
        return Err(AppError::ServiceUnavailable("站娘暂时休息中".into()));
    }
    let name = &settings.name;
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

    let reply = complete(&state, &settings, messages).await?;
    Ok(Json(MascotChatResponse {
        name: settings.name,
        reply,
    }))
}

pub(super) async fn complete(
    state: &AppState,
    settings: &Settings,
    messages: Vec<serde_json::Value>,
) -> Result<String, AppError> {
    let endpoint = format!("{}/chat/completions", settings.base_url);
    let body = serde_json::json!({
        "model": settings.model,
        "messages": messages,
        "max_tokens": settings.max_tokens,
        "temperature": 0.7
    });

    let response = settings
        .client(state)
        .await?
        .post(&endpoint)
        .bearer_auth(
            settings
                .key(&state.config)
                .map_err(|_| AppError::ServiceUnavailable("站娘暂时休息中，请联系管理员".into()))?,
        )
        .json(&body)
        .send()
        .await
        .map_err(|_| AppError::ServiceUnavailable("无法连接站娘服务，请稍后再试".into()))?;
    if !response.status().is_success() {
        // Never forward provider response bodies or credentials.
        return Err(AppError::ServiceUnavailable(format!(
            "站娘服务请求失败（HTTP {}）",
            response.status().as_u16()
        )));
    }
    let res: OpenAiChatResponse = response
        .json()
        .await
        .map_err(|_| AppError::ServiceUnavailable("站娘服务返回格式不兼容".into()))?;

    res.choices
        .into_iter()
        .next()
        .and_then(|c| c.message.content)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AppError::ServiceUnavailable("站娘服务没有返回有效回复".into()))
}
