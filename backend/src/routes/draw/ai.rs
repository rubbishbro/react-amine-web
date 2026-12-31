mod provider;

use super::{game::DrawStroke, memory::Context, words::Theme};
use crate::{error::AppError, routes::mascot_settings::endpoint};
use axum::http::HeaderValue;
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ImageEncoder, Rgb, RgbImage, codecs::png::PngEncoder};
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;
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
        let endpoint = provider::resolve(&self.base_url)?;
        let client = endpoint::public_client(&endpoint).await?;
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
    Draw(Arc<Bot>, [String; 3]),
    Guess(Arc<Bot>, Theme, Vec<DrawStroke>),
}

pub enum Reply {
    Sketch(usize, Vec<DrawStroke>),
    Guess(String),
}

const INVALID: &str = "模型返回的内容不符合游戏格式，请使用能输出 JSON 的模型";

impl Job {
    pub(super) async fn execute(self, context: Context) -> Result<Reply, &'static str> {
        let Context { messages, scene } = context;
        match self {
            Self::Draw(bot, options) => {
                let [first, second, third] = options;
                let prompt = format!(
                    "{scene}\n你是你画我猜的画手，从 1「{first}」、2「{second}」、3「{third}」中选一个最容易画的词，用清晰简洁的彩色线稿画出它。画布 640x400，左上为原点，向右向下递增。不要文字、数字标签、解释或 Markdown。只输出 JSON 对象，choice 是 1 到 3 的选词编号，strokes 是笔画数组。例如 {{\"choice\":1,\"strokes\":[{{\"color\":0,\"size\":5,\"points\":[[200,100],[300,200],[400,100]]}}]}}。每笔顺序连接整数坐标点，线宽 2~16，颜色编号 0黑 1红 2橙 3黄 4绿 5蓝 6紫 7粉。主体居中放大，轮廓闭合，控制在 20 笔、150 个点内。"
                );
                sketch(&bot.complete(messages, json!(prompt), 3072, 50).await?)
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
                let text = bot.complete(messages, content, 384, 22).await?;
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
    pub(super) async fn chat(
        &self,
        context: Context,
        text: Option<&str>,
    ) -> Result<String, &'static str> {
        let task = match text {
            Some(text) => format!("请回应房主的问题：{text}"),
            None => "主动接话。可以接最近的梗、聊战况、给画手加油，或回忆上几轮趣事。不要重复之前的话，不要每次都提问。".into(),
        };
        let prompt = format!(
            "{}\n只发一句轻松自然的中文，限 40 字。不猜题，不描述未揭晓的题词或画面内容。{task}",
            context.scene
        );
        let reply = self
            .complete(context.messages, json!(prompt), 512, 20)
            .await?;
        let plain: String = reply
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect();
        (!plain.is_empty()).then_some(plain).ok_or(INVALID)
    }
}

fn sketch(text: &str) -> Result<Reply, &'static str> {
    // Parse the first complete JSON value even with a code fence or trailing
    // explanation. Support legacy arrays as a drawing of the first option.
    let offset = text.find(['{', '[']).ok_or(INVALID)?;
    let value = serde_json::Deserializer::from_str(&text[offset..])
        .into_iter::<serde_json::Value>()
        .next()
        .ok_or(INVALID)?
        .map_err(|_| INVALID)?;
    let (index, data) = if value.is_array() {
        (0, value)
    } else {
        let choice = match value.get("choice") {
            None => 1,
            Some(n) => n
                .as_u64()
                .or_else(|| n.as_str()?.parse().ok())
                .filter(|n| (1..=3).contains(n))
                .ok_or(INVALID)?,
        };
        ((choice - 1) as usize, value["strokes"].clone())
    };
    let mut strokes = Vec::new();
    for line in data
        .as_array()
        .filter(|lines| lines.len() <= 48)
        .ok_or(INVALID)?
    {
        if let Ok(stroke) = serde_json::from_value::<DrawStroke>(line.clone())
            && stroke.valid()
            && stroke.color != 8
        {
            strokes.push(stroke);
        }
    }
    if strokes.is_empty() {
        return Err(INVALID);
    }
    Ok(Reply::Sketch(index, strokes))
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
    use serde_json::Value;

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
            Ok("我准备好了！")
        );
        let Reply::Sketch(_, lines) =
            Job::Draw(bot("artist"), ["小猫".into(), "书包".into(), "苹果".into()])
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
        let partial = r#"{"choice":3,"strokes":[{"color":0,"size":6,"points":[[10,0],[20,0]]},{"color":1,"size":4,"points":[[999,8]]}]}"#;
        assert!(matches!(sketch(partial),Ok(Reply::Sketch(2,lines)) if lines.len()==1));
        assert!(sketch(&partial.replace(":3,", ":4,")).is_err());
        assert!(sketch("[]").is_err());
        assert!(sketch(r#"[{"color":0,"size":5,"points":[[900,0]]}]"#).is_err());
    }
}
