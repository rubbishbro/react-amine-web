use super::game::{DrawEvent, DrawStroke};
use crate::error::AppError;
use serde::Serialize;
use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};
use utoipa::ToSchema;

const CHAT_LIMIT: usize = 60;

#[derive(Clone, Serialize, ToSchema)]
pub struct DrawChat {
    id: u32,
    player_id: i32,
    name: String,
    round: usize,
    text: String,
    notice: bool,
    #[serde(skip)]
    private: bool,
}

#[derive(Default)]
pub(super) struct Chat {
    lines: VecDeque<DrawChat>,
    sequence: u32,
    members: HashMap<i32, (u32, Option<Instant>)>,
}

impl Chat {
    pub fn join(&mut self, id: i32, name: &str, round: usize) {
        self.members.insert(id, (self.sequence, None));
        self.push(id, name, round, "加入了房间", true, false);
    }

    pub fn leave(&mut self, id: i32, name: &str, round: usize) {
        self.members.remove(&id);
        self.push(id, name, round, "离开了房间", true, false);
    }

    pub fn send(
        &mut self,
        id: i32,
        name: &str,
        round: usize,
        text: &str,
        private: bool,
    ) -> Result<(), AppError> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 120 || text.chars().any(char::is_control) {
            return Err(AppError::BadRequest(
                "聊天内容请控制在 1～120 字，不能换行".into(),
            ));
        }
        let (_, last) = self
            .members
            .get_mut(&id)
            .ok_or_else(|| AppError::Forbidden("请先加入房间".into()))?;
        if last.is_some_and(|t| t.elapsed() < Duration::from_millis(800)) {
            return Err(AppError::TooManyRequests {
                detail: "发言太快了，请稍等一下".into(),
                retry_after: 1,
            });
        }
        *last = Some(Instant::now());
        self.push(id, name, round, text, false, private);
        Ok(())
    }

    pub fn bot_reply(&mut self, id: i32, name: &str, round: usize, text: &str) {
        self.push(id, name, round, text, false, false);
    }

    pub fn ai_notice(&mut self, host: i32, name: &str, round: usize, text: &str) {
        self.push(host, name, round, text, true, true);
    }

    fn push(
        &mut self,
        player_id: i32,
        name: &str,
        round: usize,
        text: &str,
        notice: bool,
        private: bool,
    ) {
        self.sequence += 1;
        if self.lines.len() >= CHAT_LIMIT {
            self.lines.pop_front();
        }
        self.lines.push_back(DrawChat {
            id: self.sequence,
            player_id,
            name: name.into(),
            round,
            text: text.into(),
            notice,
            private,
        });
    }

    pub fn sequence(&self) -> u32 {
        self.sequence
    }

    // Include only public conversation since this match started. No usernames,
    // join notices, private guesses or direct prompts to other providers.
    pub fn recent(&self, after: u32, me: i32) -> Vec<&str> {
        let mut lines = self
            .lines
            .iter()
            .rev()
            .filter(|line| {
                line.id > after
                    && !line.private
                    && !line.notice
                    && line.player_id != me
                    && !line.text.starts_with('@')
            })
            .take(5)
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>();
        lines.reverse();
        lines
    }

    pub fn visible(&self, viewer: i32) -> Vec<DrawChat> {
        let Some(&(after, _)) = self.members.get(&viewer) else {
            return vec![];
        };
        // The sender sees their own text in either case. Chat must not provide
        // an extra way of checking guesses for free.
        self.lines
            .iter()
            .filter(|line| line.id > after && (!line.private || line.player_id == viewer))
            .cloned()
            .collect()
    }
}

#[derive(Clone, Serialize, ToSchema)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum BoardEdit {
    Stroke { stroke: DrawStroke },
    Undo,
    Clear,
}

#[derive(Clone, Serialize, ToSchema)]
pub struct DrawFrame {
    at_ms: u32,
    edit: BoardEdit,
}

#[derive(Clone, Serialize, ToSchema)]
pub struct DrawReplay {
    cycle: u8,
    drawer: String,
    answer: Option<String>,
    frames: Vec<DrawFrame>,
    events: Vec<DrawEvent>,
    duration_ms: u32,
}

impl DrawReplay {
    pub fn new(drawer: String, cycle: u8) -> Self {
        Self {
            cycle,
            drawer,
            answer: None,
            frames: vec![],
            events: vec![],
            duration_ms: 0,
        }
    }

    pub fn record(&mut self, at_ms: u32, edit: BoardEdit, before: &[DrawStroke]) {
        // Bound undo/clear spam without dropping the current picture.
        if self.frames.len() >= 512 {
            self.frames = before
                .iter()
                .map(|s| DrawFrame {
                    at_ms: 0,
                    edit: BoardEdit::Stroke { stroke: s.clone() },
                })
                .collect();
        }
        self.frames.push(DrawFrame { at_ms, edit });
    }

    pub fn finish(&mut self, answer: Option<String>, events: &[DrawEvent], duration_ms: u32) {
        self.answer = answer;
        self.events = events.to_vec();
        self.duration_ms = duration_ms;
    }
}
