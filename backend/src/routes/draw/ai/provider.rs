use super::{AppError, Bot, Url, endpoint};
use serde_json::{Value, json};
use std::time::Duration;

const TIMEOUT: &str = "服务商响应超时，请换用更快的模型或关闭深度思考";
const INCOMPATIBLE: &str = "未收到兼容的对话回复，请核对 API 路径和模型";
const EMPTY: &str = "模型没有返回正文，请检查模型或关闭深度思考";
const TRUNCATED: &str = "输出达到长度上限，请换用非推理模型或关闭深度思考";

pub(super) fn resolve(base: &str) -> Result<Url, AppError> {
    let base = base
        .trim()
        .trim_end_matches([',', '，', '。', '；', ';'])
        .trim_end()
        .trim_end_matches('/');
    let url = endpoint::public_url(base)?;
    match url.path() {
        "/" => endpoint::public_url(&format!("{base}/v1/chat/completions")),
        path if path.ends_with("/chat/completions") => Ok(url),
        _ => endpoint::public_url(&format!("{base}/chat/completions")),
    }
}

fn transport_error(error: reqwest::Error) -> &'static str {
    if error.is_timeout() {
        TIMEOUT
    } else if error.is_connect() {
        "服务器无法连接 AI 服务商，请检查地址、网络和 HTTPS 证书"
    } else {
        "与 AI 服务商通信中断，请稍后再试"
    }
}

// Only fixed messages can enter the room. Provider bodies and URLs can contain
// tokens, prompts and other information private to the host.
fn http_error(status: u16) -> &'static str {
    match status {
        300..=399 => "接口返回了重定向，请直接填写最终的 HTTPS API 地址",
        400 => "HTTP 400 · 请求参数不兼容，请检查模型名称和接口类型",
        401 => "HTTP 401 · API Key 无效或已过期，请检查密钥",
        402 => "HTTP 402 · 服务商余额不足，请检查账户额度",
        403 => "HTTP 403 · 服务商拒绝访问，请检查模型权限和访问地区",
        404 => "HTTP 404 · 找不到接口或模型，请检查 API 路径和模型名",
        405 => "HTTP 405 · 地址不接受对话请求，请检查 API 路径",
        408 | 504 => TIMEOUT,
        413 => "HTTP 413 · 请求过大，请改用读笔画模式",
        422 => "HTTP 422 · 服务商不支持此请求格式，请检查模型和接口类型",
        429 => "HTTP 429 · 请求受限，请检查余额或降低聊天频率",
        500..=599 => "AI 服务商暂时异常，请稍后再试",
        _ => "AI 服务商拒绝了请求，请检查接口配置",
    }
}

fn content_text(content: &Value) -> String {
    if let Some(text) = content.as_str() {
        return text.to_owned();
    }
    content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|part| matches!(part["type"].as_str(), Some("text" | "output_text")))
        .filter_map(|part| part["text"].as_str())
        .collect()
}

fn read_choice(value: &Value, streamed: bool) -> Result<String, &'static str> {
    let choice = &value["choices"][0];
    match choice["finish_reason"].as_str() {
        Some("length") => return Err(TRUNCATED),
        Some("content_filter") => return Err("服务商过滤了本次回复，请更换题词或消息"),
        _ => {}
    }
    if !choice.is_object() {
        if streamed && value["usage"].is_object() {
            return Ok(String::new());
        }
        return Err(INCOMPATIBLE);
    }
    let message = if streamed {
        &choice["delta"]
    } else {
        &choice["message"]
    };
    Ok(content_text(&message["content"]))
}

fn decode(bytes: &[u8]) -> Result<String, &'static str> {
    let raw = std::str::from_utf8(bytes)
        .map_err(|_| INCOMPATIBLE)?
        .trim_start_matches('\u{feff}')
        .trim();
    let mut text = if raw.starts_with("data:") || raw.starts_with(':') || raw.starts_with("event:")
    {
        // Some compatible gateways always return SSE, even for stream:false.
        let mut out = String::new();
        for data in raw
            .lines()
            .filter_map(|line| line.strip_prefix("data:").map(str::trim))
        {
            if data == "[DONE]" {
                break;
            }
            if data.is_empty() {
                continue;
            }
            let value: Value = serde_json::from_str(data).map_err(|_| INCOMPATIBLE)?;
            out.push_str(&read_choice(&value, true)?);
        }
        out
    } else {
        let value: Value = serde_json::from_str(raw).map_err(|_| INCOMPATIBLE)?;
        read_choice(&value, false)?
    };
    // Never expose reasoning fields or inline reasoning as chat or guesses.
    while let Some(start) = text.find("<think>") {
        let end = text[start..].find("</think>").ok_or(EMPTY)? + start + "</think>".len();
        text.replace_range(start..end, "");
    }
    if let Some((_, rest)) = text.rsplit_once("</think>") {
        text = rest.to_owned();
    }
    let text = text.trim();
    if text.is_empty() {
        return Err(EMPTY);
    }
    Ok(text.to_owned())
}

impl Bot {
    pub(super) async fn complete(
        &self,
        mut messages: Vec<Value>,
        content: Value,
        tokens: u32,
        seconds: u64,
    ) -> Result<String, &'static str> {
        messages.push(json!({"role":"user","content":content}));
        let mut body = json!({"model":self.model,"messages":messages,"stream":false});
        let model = self
            .model
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let modern = ["gpt-5", "o1", "o3", "o4"]
            .iter()
            .any(|prefix| model.starts_with(prefix));
        if modern {
            body["max_completion_tokens"] = json!(tokens);
        } else {
            body["max_tokens"] = json!(tokens);
        }
        let mut response = self
            .client
            .post(self.endpoint.clone())
            .timeout(Duration::from_secs(seconds))
            .header(reqwest::header::AUTHORIZATION, self.authorization.clone())
            .header(reqwest::header::ACCEPT, "application/json")
            .header(reqwest::header::USER_AGENT, "Amine-Club/2.0")
            .json(&body)
            .send()
            .await
            .map_err(transport_error)?;
        if !response.status().is_success() {
            return Err(http_error(response.status().as_u16()));
        }
        let mut bytes = Vec::new();
        while let Some(part) = response.chunk().await.map_err(transport_error)? {
            if bytes.len() + part.len() > 512 * 1024 {
                return Err("服务商回复过大，请换用精简输出的模型");
            }
            bytes.extend_from_slice(&part);
        }
        let text = decode(&bytes)?;
        let token = self
            .authorization
            .to_str()
            .map_err(|_| INCOMPATIBLE)?
            .strip_prefix("Bearer ")
            .ok_or(INCOMPATIBLE)?;
        if text.contains(token) {
            return Err(INCOMPATIBLE);
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_base_and_completion_urls_without_changing_private_network_rules() {
        for base in [
            "https://example.org",
            "https://example.org/v1，",
            "https://example.org/v1/",
            "https://example.org/v1/chat/completions/",
        ] {
            assert_eq!(
                resolve(base).unwrap().as_str(),
                "https://example.org/v1/chat/completions"
            );
        }
        assert_eq!(
            resolve("https://example.org/custom/v2").unwrap().path(),
            "/custom/v2/chat/completions"
        );
        assert_eq!(
            resolve("https://example.org/chat/completions")
                .unwrap()
                .path(),
            "/chat/completions"
        );
        for bad in [
            "http://example.org/v1",
            "https://localhost/v1",
            "https://127.0.0.1/v1",
            "https://example.org/v1?key=fake",
        ] {
            assert!(resolve(bad).is_err());
        }
    }

    #[test]
    fn multiple_response_formats_only_read_visible_text() {
        let structured = json!({"choices":[{"message":{"content":[{"type":"reasoning","text":"ignore"},{"type":"text","text":"画"},{"type":"output_text","text":"好了"}]}}]});
        assert_eq!(decode(structured.to_string().as_bytes()).unwrap(), "画好了");
        let stream = "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"ignore\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"好\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"呀\"}}]}\n\ndata: [DONE]\n";
        assert_eq!(decode(stream.as_bytes()).unwrap(), "好呀");
        assert_eq!(
            decode(br#"{"choices":[{"message":{"content":"<think>ignore</think> Hi"}}]}"#).unwrap(),
            "Hi"
        );
        assert_eq!(
            decode(br#"{"choices":[{"message":{"reasoning_content":"ignore","content":""}}]}"#),
            Err(EMPTY)
        );
        assert_eq!(
            decode(br#"{"choices":[{"finish_reason":"length","message":{"content":"["}}]}"#),
            Err(TRUNCATED)
        );
        assert_eq!(decode(b"<html>private data</html>"), Err(INCOMPATIBLE));
        assert!(http_error(401).contains("401"));
        assert!(http_error(429).contains("429"));
    }
}
