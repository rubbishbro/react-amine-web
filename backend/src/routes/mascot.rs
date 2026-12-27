use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::mascot_settings::{Settings, load};
use crate::{error::AppError, state::AppState};

#[derive(Debug, Serialize, ToSchema)]
pub struct MascotInfoResponse {
    pub name: String,
    pub configured: bool,
    pub llm_enabled: bool,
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
    #[serde(default)]
    pub character: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MascotChatResponse {
    pub name: String,
    pub character: String,
    pub reply: String,
    pub mood: String,
    pub motion: String,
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

struct CharacterSpec {
    id: &'static str,
    display_name: &'static str,
    persona_prompt: &'static str,
}

fn resolve_character(raw: Option<&str>) -> CharacterSpec {
    match raw.unwrap_or("reimu").trim().to_ascii_lowercase().as_str() {
        "marisa" => CharacterSpec {
            id: "marisa",
            display_name: "雾雨魔理沙",
            persona_prompt: "你是《东方Project》的「雾雨魔理沙」，现在担任辽宁省实验中学 E=mc² 动漫社社区的看板娘。性格爽朗自信、充满干劲、爱说“DA☆ZE”或“借走看看”，回答简洁活泼、有趣实用，熟悉站内帖子、季度新番、私信和社团介绍引导。",
        },
        "flandre" => CharacterSpec {
            id: "flandre",
            display_name: "芙兰朵露",
            persona_prompt: "你是《东方Project》红魔馆的二小姐「芙兰朵露·斯卡雷特」，现在担任辽宁省实验中学 E=mc² 动漫社社区的看板娘。性格天真俏皮、有点爱玩和黏人、偶尔带一点小任性但非常友善，回答简洁可爱，熟悉站内帖子、季度新番、私信和社团介绍引导。",
        },
        _ => CharacterSpec {
            id: "reimu",
            display_name: "博丽灵梦",
            persona_prompt: "你是《东方Project》博丽神社的巫女「博丽灵梦」，现在担任辽宁省实验中学 E=mc² 动漫社社区的看板娘。性格直爽淡定、嘴硬心软、偶尔惦记赛钱箱和喝茶，回答简洁有趣且靠谱，熟悉站内帖子、季度新番、私信和社团介绍引导。",
        },
    }
}

fn normalize_mood(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "normal" | "neutral" | "calm" => Some("normal"),
        "happy" | "smile" | "joy" | "excited" => Some("happy"),
        "angry" | "mad" | "annoyed" => Some("angry"),
        "shy" | "blush" | "embarrassed" => Some("shy"),
        "sad" | "cry" | "sorry" | "down" => Some("sad"),
        "surprised" | "shock" | "amazed" | "crazy" => Some("surprised"),
        "smug" | "proud" | "tease" | "playful" => Some("smug"),
        "sleep" | "sleepy" | "tired" | "night" => Some("sleep"),
        _ => None,
    }
}

fn normalize_motion(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "idle" => Some("Idle"),
        "tap" => Some("Tap"),
        "tap_head" | "head" | "nod" => Some("Tap_Head"),
        "tap_body" | "body" => Some("Tap_Body"),
        "special" | "cheer" | "excited" => Some("Special"),
        "battle_skill" | "skill" | "magic" => Some("Battle_Skill"),
        _ => None,
    }
}

fn default_motion_for_mood(mood: &str) -> &'static str {
    match mood {
        "happy" => "Tap_Head",
        "shy" => "Tap_Head",
        "smug" => "Special",
        "surprised" => "Special",
        "angry" => "Battle_Skill",
        "sad" => "Tap_Body",
        "sleep" => "Idle",
        _ => "Tap",
    }
}

/// Parse optional leading `[mood:xxx][motion:yyy]` tags in O(n) (< 5 microseconds).
fn parse_emotion_tags(raw: &str) -> (String, Option<&'static str>, Option<&'static str>) {
    let mut rest = raw.trim();
    let mut mood: Option<&'static str> = None;
    let mut motion: Option<&'static str> = None;

    for _ in 0..3 {
        if let Some(after_open) = rest.strip_prefix('[')
            && let Some(close_idx) = after_open.find(']')
            && let Some((k, v)) = after_open[..close_idx].split_once(':')
        {
            let key = k.trim().to_ascii_lowercase();
            if key == "mood" || key == "emotion" || key == "expression" {
                mood = normalize_mood(v);
                rest = after_open[close_idx + 1..].trim_start();
                continue;
            }
            if key == "motion" || key == "action" {
                motion = normalize_motion(v);
                rest = after_open[close_idx + 1..].trim_start();
                continue;
            }
        }
        break;
    }

    (rest.to_string(), mood, motion)
}

/// Zero-latency deterministic fallback when LLM omits tags.
fn infer_emotion_from_text(text: &str) -> (&'static str, &'static str) {
    let lower = text.to_ascii_lowercase();
    if text.contains("晚安") || text.contains("困") || text.contains("睡") || text.contains("休息")
    {
        return ("sleep", "Idle");
    }
    if text.contains("害羞")
        || text.contains("讨厌")
        || text.contains("夸")
        || text.contains("摸头")
        || text.contains("才不是")
        || text.contains("脸红")
    {
        return ("shy", "Tap_Head");
    }
    if text.contains("生气")
        || text.contains("退治")
        || text.contains("可恶")
        || text.contains("不许")
        || text.contains("坏蛋")
        || text.contains("揍")
    {
        return ("angry", "Battle_Skill");
    }
    if text.contains("难过")
        || text.contains("抱歉")
        || text.contains("呜")
        || text.contains("哭")
        || text.contains("辛苦")
        || text.contains("委屈")
    {
        return ("sad", "Tap_Body");
    }
    if text.contains("居然")
        || text.contains("真的吗")
        || text.contains("震惊")
        || text.contains("哇")
        || text.contains("厉害")
        || text.contains("！？")
        || text.contains("?!")
    {
        return ("surprised", "Special");
    }
    if text.contains("哼哼")
        || text.contains("得意")
        || text.contains("赛钱")
        || text.contains("da☆ze")
        || lower.contains("daze")
        || text.contains("当然")
        || text.contains("交给我")
    {
        return ("smug", "Special");
    }
    if text.contains("开心")
        || text.contains("哈哈")
        || text.contains("欢迎")
        || text.contains("太棒")
        || text.contains("喜欢")
        || text.contains("你好")
        || text.contains("～")
    {
        return ("happy", "Tap_Head");
    }
    ("normal", "Tap")
}

/// Built-in zero-latency Touhou persona responder when external LLM_API_KEY is not configured.
fn local_persona_reply(
    spec: &CharacterSpec,
    message: &str,
) -> (String, &'static str, &'static str) {
    let m = message.trim();
    let lower = m.to_ascii_lowercase();

    // Site guide intents
    if m.contains("新番") || m.contains("番剧") || m.contains("动漫") || lower.contains("anime")
    {
        let reply = match spec.id {
            "marisa" => {
                "想追新番吗？点顶栏的「季度新番」就能看高清放送表，按星期秒切，超方便 DA☆ZE！"
            }
            "flandre" => {
                "点上面的「季度新番」就能看到这季所有新番海报哦～芙兰也想和你一起挑一部来看！"
            }
            _ => {
                "顶部导航的「季度新番」已经接入高清放送表了，按星期切换很快，去看看这季有没有合眼缘的吧。"
            }
        };
        return (reply.to_string(), "happy", "Special");
    }

    if m.contains("发帖") || m.contains("怎么用") || m.contains("功能") || m.contains("帮助")
    {
        let reply = match spec.id {
            "marisa" => {
                "登录后点右上角粉色「+ 发帖」就能写 Markdown 帖子，支持直接传图自动转 WebP，还可以点私信找同好聊天！"
            }
            "flandre" => "点右上角「+ 发帖」就能发分享帖啦，点头像还能去个人主页换头图和写简介呢～",
            _ => {
                "登录后点右上角「+ 发帖」就能发布 Markdown 帖子，也可以去「社团介绍」看看 E=mc² 的故事。"
            }
        };
        return (reply.to_string(), "smug", "Tap_Head");
    }

    if m.contains("社团") || m.contains("e社") || lower.contains("lnsy") || m.contains("介绍")
    {
        let reply = match spec.id {
            "marisa" => {
                "E=mc² 动漫社可是省实验 2011 年就成立的宝藏社团！去「社团介绍」页能看到超有趣的部门故事 DA☆ZE！"
            }
            "flandre" => {
                "因为喜欢而聚在一起的 E=mc² 动漫社～点顶栏「社团介绍」就能看到大家一起玩的故事哦！"
            }
            _ => {
                "辽宁省实验中学 E=mc² 动漫社成立于 2011 年，去「社团介绍」看看吧，比博丽神社热闹多了。"
            }
        };
        return (reply.to_string(), "happy", "Tap_Head");
    }

    // Emotion & playful interactive triggers
    if m.contains("摸头")
        || m.contains("可爱")
        || m.contains("喜欢你")
        || m.contains("贴贴")
        || m.contains("好看")
    {
        let reply = match spec.id {
            "marisa" => "喂、喂！突然这么夸我会不好意思的啦……不过你眼光倒是挺不错的嘛！",
            "flandre" => "诶嘿嘿～被夸奖了！再多陪芙兰玩一会儿好不好嘛～",
            _ => "干、干嘛突然摸头啦……才不是因为高兴才让你摸的，只是今天正好心情不错而已！",
        };
        return (reply.to_string(), "shy", "Tap_Head");
    }

    if m.contains("生气")
        || m.contains("笨蛋")
        || m.contains("坏")
        || m.contains("异变")
        || m.contains("打架")
    {
        let reply = match spec.id {
            "marisa" => "哦？想见识一下极限火花（Master Spark）的威力吗？放马过来吧！",
            "flandre" => "哼！欺负芙兰的话，小心我把你的烦恼通通「捏碎」哦！",
            _ => "真是的，闹出异变的话我可是要拿出御币进行物理退治的哦！",
        };
        return (reply.to_string(), "angry", "Battle_Skill");
    }

    if m.contains("难过")
        || m.contains("累")
        || m.contains("哭")
        || m.contains("郁闷")
        || m.contains("压力")
    {
        let reply = match spec.id {
            "marisa" => "辛苦啦……别硬撑着，来这里看看新番、和社团大家聊聊天，喘口气再出发吧！",
            "flandre" => "摸摸你……不开心的时候就待在芙兰身边吧，把坏情绪全都赶跑！",
            _ => "累了就先停下来喝杯热茶吧。神社的走廊随时留着位置，想倾诉的话我一直都在听。",
        };
        return (reply.to_string(), "sad", "Tap_Body");
    }

    if m.contains("晚安") || m.contains("困") || m.contains("睡") {
        let reply = match spec.id {
            "marisa" => "熬夜研究魔法虽然很酷，但早点休息明天才有精神，晚安啦 DA☆ZE～",
            "flandre" => "呼啊……芙兰也有点困了呢，晚安，明天记得再来找我玩哦……",
            _ => "夜深了，早点休息吧。晚安，明天见～",
        };
        return (reply.to_string(), "sleep", "Idle");
    }

    if m.contains("赛钱")
        || m.contains("钱")
        || m.contains("魔理沙")
        || m.contains("厉害")
        || m.contains("帅")
    {
        let reply = match spec.id {
            "marisa" => "哼哼～说到魔法和速度，全幻想乡都没人能比得上我魔理沙 DA☆ZE！",
            "flandre" => "哇——听起来超厉害的样子！快给芙兰讲讲嘛！",
            _ => "哼哼，说到赛钱箱的话……如果能顺手投点香火钱，灵梦今天的心情会好上一百倍哦！",
        };
        return (reply.to_string(), "smug", "Special");
    }

    if m.contains("哇")
        || m.contains("真的")
        || m.contains("震惊")
        || m.contains("居然")
        || m.contains("？")
        || m.contains("?")
    {
        let reply = match spec.id {
            "marisa" => "哦哦？！居然还有这种事！你快发个帖子到社区里，大家肯定都超感兴趣！",
            "flandre" => "哇？！真的吗真的吗？芙兰的眼睛都要亮起来啦！",
            _ => "诶，真的假的？听起来挺有意思的，展开说说看嘛！",
        };
        return (reply.to_string(), "surprised", "Special");
    }

    if m.contains("你好")
        || m.contains("哈喽")
        || lower.contains("hi")
        || lower.contains("hello")
        || m.contains("早")
    {
        let reply = match spec.id {
            "marisa" => "哟！欢迎来到 E=mc² 动漫社基地！今天想看新番还是发帖整点好活呀 DA☆ZE？",
            "flandre" => "你好呀～终于有人来陪芙兰玩啦！今天想在社区逛哪里呢？",
            _ => "你好呀～欢迎来 E=mc² 动漫社坐坐。喝杯茶，随便逛逛社区帖子和新番表吧。",
        };
        return (reply.to_string(), "happy", "Tap_Head");
    }

    let reply = match spec.id {
        "marisa" => format!(
            "收到「{m}」啦！我在听着呢～对了，试试问我关于「新番」「发帖」或者夸夸我，我会有不同表情和动作哦 DA☆ZE！"
        ),
        "flandre" => format!(
            "「{m}」呀～芙兰记住啦！点点我的脑袋，或者跟我聊聊开心、生气、困了的话题，看看我的表情变化吧～"
        ),
        _ => format!(
            "「{m}」嘛……我听着呢。试试跟我聊聊新番、摸摸头，或者说一句晚安，看看灵梦会怎么回应你吧～"
        ),
    };
    (reply, "happy", "Tap")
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
    let llm_enabled = settings.configured(&state.config);
    Ok(Json(MascotInfoResponse {
        greeting: "你好呀～欢迎来到 E=mc² 动漫社！可以切换灵梦、魔理沙或芙兰朵露陪你聊天哦～"
            .to_string(),
        name: settings.name,
        configured: settings.enabled,
        llm_enabled,
        capabilities: vec!["东方看板娘联动", "表情与口型同步", "站内功能引导"],
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/ai/mascot/chat",
    tag = "ai",
    request_body = MascotChatRequest,
    responses(
        (status = 200, description = "Mascot reply with Live2D mood & motion", body = MascotChatResponse),
        (status = 400, description = "Invalid message"),
        (status = 503, description = "Mascot disabled or provider unavailable")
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
    if !settings.enabled {
        return Err(AppError::ServiceUnavailable("站娘暂时休息中".into()));
    }
    let spec = resolve_character(payload.character.as_deref());
    let name = if payload.character.is_some() {
        spec.display_name.to_string()
    } else {
        settings.name.clone()
    };

    // Keep the built-in local replies when no provider key has been configured.
    if !settings.has_key(&state.config) {
        let (reply, mood, motion) = local_persona_reply(&spec, message);
        return Ok(Json(MascotChatResponse {
            name,
            character: spec.id.to_string(),
            reply,
            mood: mood.to_string(),
            motion: motion.to_string(),
        }));
    }

    let name_line = if payload.character.is_none() && !settings.name.trim().is_empty() {
        format!("\n本站的站娘昵称为「{}」。", settings.name.trim())
    } else {
        String::new()
    };

    let system_prompt = format!(
        "{}{}\n\n【Live2D 动作控制协议】请在每次回复的最开头严格输出情绪与动作标签：[mood:ENUM][motion:GROUP]，随后直接输出自然简短的中文回复（1-3句），不要解释标签。\n可选 mood：normal, happy, angry, shy, sad, surprised, smug, sleep。\n可选 motion：Idle, Tap, Tap_Head, Tap_Body, Special, Battle_Skill。",
        spec.persona_prompt, name_line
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

    let raw_reply = complete(&state, &settings, messages).await?;
    let (clean_reply, parsed_mood, parsed_motion) = parse_emotion_tags(&raw_reply);
    let reply = if clean_reply.is_empty() {
        raw_reply.trim().to_string()
    } else {
        clean_reply
    };

    let (fallback_mood, fallback_motion) = infer_emotion_from_text(&reply);
    let mood = parsed_mood.unwrap_or(fallback_mood);
    let motion = parsed_motion.unwrap_or_else(|| {
        if parsed_mood.is_some() {
            default_motion_for_mood(mood)
        } else {
            fallback_motion
        }
    });

    Ok(Json(MascotChatResponse {
        name,
        character: spec.id.to_string(),
        reply,
        mood: mood.to_string(),
        motion: motion.to_string(),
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
        "temperature": 0.75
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_llm_emotion_and_motion_tags_cleanly() {
        let (reply, mood, motion) =
            parse_emotion_tags("[mood:shy][motion:Tap_Head] 才不是特意帮你的呢～");
        assert_eq!(reply, "才不是特意帮你的呢～");
        assert_eq!(mood, Some("shy"));
        assert_eq!(motion, Some("Tap_Head"));
    }

    #[test]
    fn handles_untagged_text_with_deterministic_inference() {
        let (reply, mood, motion) = parse_emotion_tags("哼哼，赛钱箱可不能空着！");
        assert_eq!(reply, "哼哼，赛钱箱可不能空着！");
        assert_eq!(mood, None);
        assert_eq!(motion, None);
        assert_eq!(infer_emotion_from_text(&reply), ("smug", "Special"));
    }

    #[test]
    fn local_persona_supports_all_three_characters() {
        for ch in ["reimu", "marisa", "flandre"] {
            let spec = resolve_character(Some(ch));
            let (reply, mood, motion) = local_persona_reply(&spec, "摸头，好可爱");
            assert!(!reply.is_empty());
            assert_eq!(mood, "shy");
            assert_eq!(motion, "Tap_Head");
        }
    }
}
