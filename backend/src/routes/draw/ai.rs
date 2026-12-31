use super::{game::DrawStroke, memory::Context, words::Theme};
use crate::{error::AppError, routes::mascot_settings::endpoint};
use axum::http::HeaderValue;
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ImageEncoder, Rgb, RgbImage, codecs::png::PngEncoder};
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use utoipa::ToSchema;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DrawBot {
    name: String,
    base_url: String,
    model: String,
    #[schema(write_only)]
    api_key: String,
    vision: bool,
}

pub struct Bot {
    pub name: String,
    client: Client,
    endpoint: Url,
    model: String,
    authorization: HeaderValue,
    vision: bool,
}

impl DrawBot {
    pub async fn prepare(self) -> Result<Bot, AppError> {
        let name = self.name.trim();
        let model = self.model.trim();
        let key = self.api_key.trim();
        let invalid = || AppError::BadRequest("请检查 AI 昵称、模型名和 API Key".into());
        if name.is_empty()
            || name.chars().count() > 16
            || name.chars().any(char::is_control)
            || model.is_empty()
            || model.len() > 128
            || model.chars().any(char::is_whitespace)
            || key.is_empty()
            || key.len() > 1024
            || !key.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(invalid());
        }
        let mut authorization =
            HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| invalid())?;
        authorization.set_sensitive(true);
        let raw = self.base_url.trim().trim_end_matches('/');
        let base = raw
            .strip_suffix("/chat/completions")
            .unwrap_or(raw)
            .trim_end_matches('/');
        let url = endpoint::public_url(base)?;
        let client = endpoint::public_client(&url).await?;
        let endpoint = endpoint::public_url(&format!("{base}/chat/completions"))?;
        Ok(Bot {
            name: name.into(),
            client,
            endpoint,
            model: model.into(),
            authorization,
            vision: self.vision,
        })
    }
}

pub enum Job {
    Draw(Arc<Bot>, String),
    Guess(Arc<Bot>, Theme, Vec<DrawStroke>),
}

pub enum Reply {
    Sketch(Vec<DrawStroke>),
    Guess(String),
}

const INVALID: &str = "返回的格式不符合游戏规则，本轮跳过";
const FAILED: &str = "请求失败，请房主检查服务地址、密钥和模型";

impl Job {
    pub(super) async fn execute(self, context: Context) -> Result<Reply, &'static str> {
        let Context { messages, scene } = context;
        match self {
            Self::Draw(bot, word) => {
                let prompt = format!(
                    "{scene}\n你是你画我猜的画手，请用清晰简洁的彩色线稿画「{word}」。画布 640x400，左上为原点，向右向下递增。不要文字、数字标签、解释或 Markdown。只输出 JSON 笔画数组，例如 [{{\"color\":0,\"size\":5,\"points\":[[200,100],[300,200],[400,100]]}}]。每笔顺序连接整数坐标点，线宽 2~16，颜色编号 0黑 1红 2橙 3黄 4绿 5蓝 6紫 7粉。主体居中放大，轮廓闭合，控制在 20 笔、150 个点内。"
                );
                sketch(&bot.complete(messages, json!(prompt), 2048).await?)
            }
            Self::Guess(bot, theme, lines) => {
                let theme = theme.label();
                let prompt = format!(
                    "{scene}\n你在玩你画我猜。不要重复本轮已经猜过的词。主题是{theme}。根据画面猜一个最可能的中文词语。只输出这个词，不要解释或标点。"
                );
                let content = if bot.vision {
                    let png = tokio::task::spawn_blocking(move || render(&lines))
                        .await
                        .map_err(|_| INVALID)??;
                    json!([{"type":"text","text":prompt},{"type":"image_url","image_url":{"url":format!("data:image/png;base64,{png}")}}])
                } else {
                    let paths = compact(&lines);
                    json!(format!(
                        "{prompt} 画布640x400，原点左上，x向右y向下。以下每行是一条折线，先是颜色，然后是[x,y]坐标序列。\n{paths}"
                    ))
                };
                let text = bot.complete(messages, content, 80).await?;
                let word = text
                    .trim()
                    .trim_matches(['。', '！', '“', '”', '"', '「', '」'])
                    .trim();
                if word.is_empty()
                    || word.chars().count() > 32
                    || word.chars().any(char::is_control)
                {
                    return Err(INVALID);
                }
                Ok(Reply::Guess(word.into()))
            }
        }
    }
}

impl Bot {
    pub(super) async fn chat(&self, context: Context, text: Option<&str>) -> Option<String> {
        let task = match text {
            Some(text) => format!("请回应房主的问题：{text}"),
            None => "主动接话。可以接最近的梗、聊战况、给画手加油，或回忆上几轮趣事。不要重复之前的话，不要每次都提问。".into(),
        };
        let prompt = format!(
            "{}\n只发一句轻松自然的中文，限 40 字。不猜题，不描述未揭晓的题词或画面内容。{task}",
            context.scene
        );
        let reply = tokio::time::timeout(
            Duration::from_secs(8),
            self.complete(context.messages, json!(prompt), 128),
        )
        .await
        .ok()?
        .ok()?;
        let plain: String = reply
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect();
        (!plain.is_empty()).then_some(plain)
    }

    async fn complete(
        &self,
        mut messages: Vec<Value>,
        content: Value,
        tokens: u32,
    ) -> Result<String, &'static str> {
        messages.push(json!({"role":"user","content":content}));
        let mut response = self
            .client
            .post(self.endpoint.clone())
            .timeout(Duration::from_secs(26))
            .header(reqwest::header::AUTHORIZATION, self.authorization.clone())
            .json(
                &json!({"model":self.model,"messages":messages,"max_tokens":tokens,"stream":false}),
            )
            .send()
            .await
            .map_err(|_| FAILED)?;
        if !response.status().is_success() {
            return Err(FAILED);
        }
        // Never forward error bodies or provider metadata to the room.
        let mut bytes = Vec::new();
        while let Some(part) = response.chunk().await.map_err(|_| FAILED)? {
            if bytes.len() + part.len() > 128 * 1024 {
                return Err(INVALID);
            }
            bytes.extend_from_slice(&part);
        }
        let value: Value = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
        let text = value["choices"][0]["message"]["content"]
            .as_str()
            .ok_or(INVALID)?;
        let token = self
            .authorization
            .to_str()
            .map_err(|_| FAILED)?
            .trim_start_matches("Bearer ");
        if text.contains(token) {
            return Err(INVALID);
        }
        Ok(text.into())
    }
}

fn sketch(text: &str) -> Result<Reply, &'static str> {
    let start = text.find('[').ok_or(INVALID)?;
    let end = text.rfind(']').filter(|end| *end > start).ok_or(INVALID)?;
    let strokes: Vec<DrawStroke> = serde_json::from_str(&text[start..=end]).map_err(|_| INVALID)?;
    if strokes.is_empty()
        || strokes.len() > 48
        || strokes.iter().any(|s| !s.valid() || s.color == 8)
    {
        return Err(INVALID);
    }
    Ok(Reply::Sketch(strokes))
}

// Bound text-model input independently of pointer sampling frequency.
fn compact(lines: &[DrawStroke]) -> String {
    let mut text = String::new();
    let names = ["黑", "红", "橙", "黄", "绿", "蓝", "紫", "粉", "白"];
    let per_line = (480 / lines.len().max(1)).clamp(3, 40);
    for line in lines {
        text.push_str(names[line.color as usize]);
        let n = per_line.min(line.points.len());
        for k in 0..n {
            let [x, y] = line.points[k * (line.points.len() - 1) / (n - 1).max(1)];
            text.push_str(&format!("[{x},{y}]"));
        }
        text.push('\n');
    }
    text
}

// Only validated strokes can become model input. No arbitrary image URLs.
fn render(lines: &[DrawStroke]) -> Result<String, &'static str> {
    let palette = [
        0x25314b_u32,
        0xf04458,
        0xff8a34,
        0xffcc36,
        0x18ae83,
        0x4084f5,
        0x895ed9,
        0xff78b5,
        0xffffff,
    ];
    let mut image = RgbImage::from_pixel(640, 400, Rgb([255; 3]));
    let mut budget = 12_000_000;
    for line in lines {
        let [_, r, g, b] = palette[line.color as usize].to_be_bytes();
        let radius = (line.size as i32 / 2).max(1);
        let mut prev = line.points[0];
        for &[x, y] in &line.points {
            let [x0, y0] = prev.map(i32::from);
            let (dx, dy) = (x as i32 - x0, y as i32 - y0);
            let steps = (dx.abs().max(dy.abs()) / (radius / 2).max(1)).max(1);
            budget -= (steps + 1) * (2 * radius + 1).pow(2);
            if budget < 0 {
                return Err("画面太复杂，本轮跳过");
            }
            for t in 0..=steps {
                let (cx, cy) = (x0 + dx * t / steps, y0 + dy * t / steps);
                for j in -radius..=radius {
                    let width = ((radius * radius - j * j) as f32).sqrt() as i32;
                    if (0..400).contains(&(cy + j)) {
                        for i in (cx - width).max(0)..=(cx + width).min(639) {
                            image.put_pixel(i as u32, (cy + j) as u32, Rgb([r, g, b]));
                        }
                    }
                }
            }
            prev = [x, y];
        }
    }
    let mut bytes = vec![];
    PngEncoder::new(&mut bytes)
        .write_image(&image, 640, 400, image::ExtendedColorType::Rgb8)
        .map_err(|_| INVALID)?;
    Ok(STANDARD.encode(bytes))
}

#[cfg(test)]
pub(super) fn test_bot(model: &str, url: &str) -> Bot {
    Bot {
        name: model.into(),
        model: model.into(),
        client: Client::builder().no_proxy().build().unwrap(),
        endpoint: Url::parse(url).unwrap(),
        vision: model == "vision",
        authorization: HeaderValue::from_str(&format!("Bearer key-{model}")).unwrap(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, http::HeaderMap, routing::post};

    #[tokio::test]
    async fn separate_clients_draw_and_guess_without_sending_the_answer() {
        async fn provider(headers: HeaderMap, Json(body): Json<Value>) -> Json<Value> {
            let model = body["model"].as_str().unwrap();
            assert_eq!(headers["authorization"], format!("Bearer key-{model}"));
            let messages = body["messages"].as_array().unwrap();
            assert_eq!(messages[0]["role"], "system");
            assert_eq!(messages[2]["content"], "上一轮我画过苹果");
            let content = &messages.last().unwrap()["content"];
            let result = if model == "chat" {
                assert!(content.as_str().unwrap().ends_with("一起玩吗？"));
                assert_eq!(messages.len(), 4);
                "我准备好了！"
            } else if model == "artist" {
                assert!(content.as_str().unwrap().contains("小猫"));
                r#"[{"color":0,"size":6,"points":[[5,6],[260,300]]}]"#
            } else {
                assert!(!content.to_string().contains("小猫"));
                if model == "vision" {
                    assert!(
                        content[1]["image_url"]["url"]
                            .as_str()
                            .unwrap()
                            .starts_with("data:image/png;base64,iVBOR")
                    );
                } else {
                    assert!(content.as_str().unwrap().contains("[260,300]"));
                }
                "猫"
            };
            Json(json!({"choices":[{"message":{"content":result}}]}))
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/chat/completions", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                Router::new().route("/chat/completions", post(provider)),
            )
            .await
            .unwrap();
        });
        let bot = |model: &str| Arc::new(test_bot(model, &url));
        let mut memory = super::super::memory::Memory::default();
        memory.remember("之前画了什么".into(), "上一轮我画过苹果".into());
        let context = || memory.context("画手", "测试".into(), vec![]);
        assert_eq!(
            bot("chat")
                .chat(context(), Some("一起玩吗？"))
                .await
                .as_deref(),
            Some("我准备好了！")
        );
        let Reply::Sketch(lines) = Job::Draw(bot("artist"), "小猫".into())
            .execute(context())
            .await
            .unwrap()
        else {
            panic!()
        };
        for model in ["vision", "text"] {
            let result = Job::Guess(bot(model), Theme::Animals, lines.clone())
                .execute(context())
                .await
                .unwrap();
            assert!(matches!(result,Reply::Guess(s) if s=="猫"));
        }
        server.abort();
        assert!(sketch("[]").is_err());
        assert!(sketch(r#"[{"color":0,"size":5,"points":[[900,0]]}]"#).is_err());
    }
}
