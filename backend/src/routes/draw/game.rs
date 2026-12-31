use super::{
    SEATS,
    ai::{Bot, Job, Reply},
    memory::{Context, Memory},
    rules::DrawRules,
    timeline::{BoardEdit, Chat, DrawChat, DrawReplay},
    words::{Theme, Word},
};
use crate::{auth_extract::UserRow, error::AppError};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};
use utoipa::ToSchema;
use uuid::Uuid;

const MAX_GUESSES: u8 = 3;
const MAX_STROKES: usize = 200;
#[derive(Clone, Serialize, Deserialize, ToSchema)]
pub struct DrawStroke {
    pub color: u8,
    pub size: u8,
    pub points: Vec<[u16; 2]>,
}

impl DrawStroke {
    pub fn valid(&self) -> bool {
        self.color <= 8
            && (1..=32).contains(&self.size)
            && (1..=400).contains(&self.points.len())
            && self.points.iter().all(|&[x, y]| x <= 640 && y <= 400)
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DrawAction {
    Start {
        turn: u32,
    },
    Choose {
        turn: u32,
        index: usize,
    },
    Stroke {
        turn: u32,
        stroke: DrawStroke,
    },
    Undo {
        turn: u32,
    },
    Clear {
        turn: u32,
    },
    Guess {
        turn: u32,
        text: String,
    },
    Chat {
        turn: u32,
        text: String,
        ask: Option<i32>,
    },
    Skip {
        turn: u32,
    },
    Leave,
}

#[derive(Clone, Serialize, ToSchema)]
pub struct DrawPlayer {
    id: i32,
    name: String,
    bot: bool,
    score: u16,
    guesses: u8,
    solved: bool,
}

impl DrawPlayer {
    fn new(id: i32, name: String) -> Self {
        Self {
            id,
            name,
            bot: id < 0,
            score: 0,
            guesses: 0,
            solved: false,
        }
    }
}

#[derive(Clone, Serialize, ToSchema)]
pub struct DrawEvent {
    at_ms: u32,
    name: String,
    text: String,
    correct: bool,
}

#[derive(Serialize, ToSchema, Copy, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DrawPhase {
    Lobby,
    Choosing,
    Drawing,
    Break,
    Finished,
}

#[derive(Serialize, ToSchema)]
pub struct DrawView {
    code: String,
    host: i32,
    theme: Theme,
    rules: DrawRules,
    cycle: u8,
    revision: u32,
    turn: u32,
    round: usize,
    total: usize,
    phase: DrawPhase,
    remaining_ms: u32,
    drawer: i32,
    players: Vec<DrawPlayer>,
    choices: Vec<String>,
    answer: Option<String>,
    strokes: Vec<DrawStroke>,
    events: Vec<DrawEvent>,
    chat: Vec<DrawChat>,
    replying: Option<i32>,
    can_replay: bool,
}

struct Agent {
    bot: Arc<Bot>,
    busy: bool,
    memory: Memory,
    talk_ready: Instant,
    seen: u32,
    ready: Instant,
}

pub(crate) struct Room {
    pub id: Uuid,
    code: String,
    pub host: i32,
    pub host_seen: Instant,
    theme: Theme,
    rules: DrawRules,
    cycle: u8,
    pub revision: u32,
    pub turn: u32,
    round: usize,
    phase: DrawPhase,
    deadline: Instant,
    players: Vec<DrawPlayer>,
    agents: HashMap<i32, Agent>,
    order: VecDeque<(u8, i32)>,
    deck: Vec<&'static Word>,
    drawer: i32,
    word: Option<&'static Word>,
    strokes: Vec<DrawStroke>,
    pending: VecDeque<DrawStroke>,
    board_version: u32,
    events: Vec<DrawEvent>,
    chat: Chat,
    replying: Option<i32>,
    last_mention: Option<Instant>,
    question: Option<String>,
    auto_replying: Option<i32>,
    next_talk: Instant,
    talk_cursor: usize,
    chat_start: u32,
    replays: Vec<DrawReplay>,
    participants: Vec<i32>,
}

impl Room {
    pub fn new(
        code: String,
        host: i32,
        name: String,
        theme: Theme,
        bots: Vec<Bot>,
        rules: DrawRules,
    ) -> Self {
        let now = Instant::now();
        let mut chat = Chat::default();
        chat.join(host, &name, 0);
        let mut players = vec![DrawPlayer::new(host, name)];
        let mut agents = HashMap::new();
        for (i, bot) in bots.into_iter().enumerate() {
            let id = -(i as i32 + 1);
            players.push(DrawPlayer::new(id, bot.name.clone()));
            agents.insert(
                id,
                Agent {
                    bot: Arc::new(bot),
                    busy: false,
                    memory: Memory::default(),
                    talk_ready: now,
                    seen: 0,
                    ready: now,
                },
            );
        }
        Self {
            id: Uuid::new_v4(),
            code,
            host,
            host_seen: now,
            theme,
            rules,
            cycle: 0,
            revision: 1,
            turn: 0,
            round: 0,
            phase: DrawPhase::Lobby,
            deadline: now,
            players,
            agents,
            order: VecDeque::new(),
            deck: vec![],
            drawer: 0,
            word: None,
            strokes: vec![],
            pending: VecDeque::new(),
            board_version: 0,
            events: vec![],
            chat,
            replying: None,
            last_mention: None,
            question: None,
            auto_replying: None,
            next_talk: now,
            talk_cursor: 0,
            chat_start: 0,
            replays: vec![],
            participants: vec![],
        }
    }

    pub fn contains(&self, id: i32) -> bool {
        self.players.iter().any(|p| p.id == id)
    }

    pub fn visit(&mut self, id: i32) {
        if self.host == id {
            self.host_seen = Instant::now();
        }
    }

    pub fn snapshot(&mut self, id: i32) -> DrawView {
        self.visit(id);
        let choosing = self.phase == DrawPhase::Choosing && id == self.drawer;
        let reveal =
            id == self.drawer || matches!(self.phase, DrawPhase::Break | DrawPhase::Finished);
        DrawView {
            code: self.code.clone(),
            host: self.host,
            theme: self.theme,
            rules: self.rules,
            cycle: self.cycle,
            revision: self.revision,
            turn: self.turn,
            round: self.round,
            total: self.round + self.order.len(),
            phase: self.phase,
            remaining_ms: self
                .deadline
                .saturating_duration_since(Instant::now())
                .as_millis() as u32,
            drawer: self.drawer,
            players: self.players.clone(),
            choices: if choosing {
                self.deck.iter().take(3).map(|w| w.word.clone()).collect()
            } else {
                vec![]
            },
            answer: self
                .word
                .as_ref()
                .filter(|_| reveal)
                .map(|w| w.word.clone()),
            strokes: self.strokes.clone(),
            events: self.events.clone(),
            chat: self.chat.visible(id),
            replying: self.replying,
            can_replay: self.phase == DrawPhase::Finished && self.participants.contains(&id),
        }
    }

    pub fn replay(&self, id: i32, round: usize) -> Option<DrawReplay> {
        if self.phase != DrawPhase::Finished
            || !self.contains(id)
            || !self.participants.contains(&id)
        {
            return None;
        }
        self.replays.get(round.checked_sub(1)?).cloned()
    }

    pub fn join(&mut self, user: &UserRow) -> Result<(), AppError> {
        if self.players.len() >= SEATS
            || !matches!(self.phase, DrawPhase::Lobby | DrawPhase::Finished)
        {
            return Err(AppError::Conflict("房间已满或对局进行中".into()));
        }
        self.players
            .push(DrawPlayer::new(user.id, user.username.clone()));
        self.chat.join(user.id, &user.username, 0);
        self.revision += 1;
        Ok(())
    }

    pub fn leave(&mut self, id: i32) {
        if let Some(player) = self.players.iter().find(|p| p.id == id) {
            self.chat.leave(id, &player.name, self.round);
        }
        self.participants.retain(|p| *p != id);
        self.players.retain(|p| p.id != id);
        self.order.retain(|&(_, p)| p != id);
        if self.players.len() < 2 && !matches!(self.phase, DrawPhase::Lobby | DrawPhase::Finished) {
            self.order.clear();
            self.finish();
        } else if matches!(self.phase, DrawPhase::Choosing | DrawPhase::Drawing)
            && (self.drawer == id || self.all_done())
        {
            self.finish();
        } else if self.phase == DrawPhase::Break && self.order.is_empty() {
            self.phase = DrawPhase::Finished;
        }
        self.revision += 1;
    }

    fn start_turn(&mut self) {
        self.replying = None;
        self.question = None;
        self.auto_replying = None;
        (self.cycle, self.drawer) = self.order.pop_front().expect("remaining player");
        let name = self
            .players
            .iter()
            .find(|p| p.id == self.drawer)
            .expect("drawer")
            .name
            .clone();
        self.replays.push(DrawReplay::new(name, self.cycle));
        self.round += 1;
        self.turn += 1;
        self.word = None;
        self.strokes.clear();
        self.pending.clear();
        self.board_version = 0;
        self.events.clear();
        for p in &mut self.players {
            p.guesses = 0;
            p.solved = false;
        }
        self.deck.shuffle(&mut rand::rng());
        self.phase = DrawPhase::Choosing;
        self.deadline = Instant::now() + Duration::from_secs(self.rules.choose_seconds.into());
        if let Some(a) = self.agents.get_mut(&self.drawer) {
            a.busy = false;
        }
        self.revision += 1;
    }

    fn choose(&mut self, index: usize) {
        self.word = Some(self.deck.swap_remove(index));
        self.phase = DrawPhase::Drawing;
        let now = Instant::now();
        self.deadline = now + Duration::from_secs(self.rules.draw_seconds.into());
        self.next_talk = now + Duration::from_secs(2);
        for (id, a) in &mut self.agents {
            a.seen = 0;
            a.busy = false;
            a.ready = if *id == self.drawer {
                now
            } else {
                now + Duration::from_secs(7)
            };
        }
        self.revision += 1;
    }

    fn elapsed_ms(&self) -> u32 {
        if self.phase != DrawPhase::Drawing {
            return 0;
        }
        Duration::from_secs(self.rules.draw_seconds.into())
            .saturating_sub(self.deadline.saturating_duration_since(Instant::now()))
            .as_millis() as u32
    }

    fn edit(&mut self, edit: BoardEdit) {
        let ms = self.elapsed_ms();
        self.replays
            .last_mut()
            .expect("active round")
            .record(ms, edit.clone(), &self.strokes);
        match edit {
            BoardEdit::Stroke { stroke } => self.strokes.push(stroke),
            BoardEdit::Undo => {
                self.strokes.pop();
            }
            BoardEdit::Clear => self.strokes.clear(),
        }
        self.board_version += 1;
        self.revision += 1;
    }

    fn finish(&mut self) {
        if matches!(self.phase, DrawPhase::Choosing | DrawPhase::Drawing) {
            let ms = self.elapsed_ms();
            for p in &self.players {
                if let Some(a) = self.agents.get_mut(&p.id) {
                    a.memory.reveal(
                        self.word.map_or("跳过", |w| &w.word),
                        p.id == self.drawer,
                        p.solved,
                    );
                }
            }
            self.replays.last_mut().expect("active round").finish(
                self.word.as_ref().map(|w| w.word.clone()),
                &self.events,
                ms,
            );
        }
        self.phase = if self.order.is_empty() {
            DrawPhase::Finished
        } else {
            DrawPhase::Break
        };
        self.deadline = Instant::now() + Duration::from_secs(self.rules.reveal_seconds.into());
        self.revision += 1;
    }

    fn all_done(&self) -> bool {
        self.players
            .iter()
            .all(|p| p.id == self.drawer || p.solved || p.guesses >= MAX_GUESSES)
    }

    fn guess(&mut self, id: i32, text: String) -> Result<(), AppError> {
        let at_ms = self.elapsed_ms();
        let points = 5_u16
            .saturating_sub(self.players.iter().filter(|p| p.solved).count() as u16)
            .max(1);
        let p = self
            .players
            .iter_mut()
            .find(|p| p.id == id)
            .expect("member");
        if p.id == self.drawer || p.solved || p.guesses >= MAX_GUESSES {
            return Err(AppError::Forbidden("本轮无法继续猜词".into()));
        }
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 32 || text.chars().any(char::is_control) {
            return Err(AppError::BadRequest("请输入 1～32 字的答案".into()));
        }
        let w = self.word.as_ref().expect("active word");
        let correct = w.matches(text, true);
        p.guesses += 1;
        self.events.push(DrawEvent {
            at_ms,
            name: p.name.clone(),
            correct,
            text: if correct {
                format!("猜对了！ +{points} 分")
            } else if w.matches(text, false) {
                "猜错了".into()
            } else {
                text.into()
            },
        });
        if correct {
            p.solved = true;
            p.score += points;
            if let Some(drawer) = self.players.iter_mut().find(|p| p.id == self.drawer) {
                drawer.score += 1;
            }
        }
        self.revision += 1;
        if self.all_done() {
            self.finish();
        }
        Ok(())
    }

    fn spoiler(&self, text: &str) -> bool {
        match self.phase {
            DrawPhase::Choosing | DrawPhase::Drawing if self.word.is_none() => {
                self.deck.iter().take(3).any(|w| w.matches(text, false))
            }
            DrawPhase::Drawing => self.word.as_ref().is_some_and(|w| w.matches(text, false)),
            _ => false,
        }
    }

    pub fn message(
        &mut self,
        id: i32,
        turn: u32,
        text: &str,
        ask: Option<i32>,
    ) -> Result<Option<Arc<Bot>>, AppError> {
        if self.turn != turn {
            return Err(AppError::Conflict("已换轮，请重新发送".into()));
        }
        if text.len() > 480 {
            return Err(AppError::BadRequest("聊天内容最多 120 字".into()));
        }
        let player = self
            .players
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| AppError::Forbidden("请先加入房间".into()))?;
        let private = self.spoiler(text);
        let mut shown = text.trim().to_owned();
        let mut job = None;
        if let Some(target) = ask {
            if self.host != id {
                return Err(AppError::Forbidden("只有房主可以邀请 AI 回复".into()));
            }
            if private && (id == self.drawer || player.solved) {
                return Err(AppError::BadRequest("请勿向 AI 提示本轮题词".into()));
            }
            let agent = self
                .agents
                .get(&target)
                .ok_or_else(|| AppError::BadRequest("没有这位 AI 玩家".into()))?;
            if self.replying.is_some()
                || self
                    .last_mention
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(10))
            {
                return Err(AppError::TooManyRequests {
                    detail: "请等待 AI 回复，每 10 秒最多邀请一次".into(),
                    retry_after: 10,
                });
            }
            if shown.is_empty() {
                return Err(AppError::BadRequest("请输入聊天内容".into()));
            }
            shown = format!("@{} {}", agent.bot.name, shown);
            job = Some(agent.bot.clone());
        }
        self.chat
            .send(id, &player.name, self.round, &shown, private)?;
        if ask.is_some() {
            self.replying = ask;
            self.last_mention = Some(Instant::now());
            self.question = Some(text.trim().into());
        }
        self.revision += 1;
        Ok(job)
    }

    pub(super) fn context(&self, id: i32) -> Context {
        let p = self.players.iter().find(|p| p.id == id).expect("AI player");
        let role = if self.drawer == id {
            "画手"
        } else if p.solved {
            "已猜中"
        } else {
            "猜手"
        };
        let status = match self.phase {
            DrawPhase::Lobby => "等待开局".into(),
            DrawPhase::Finished => format!("比赛结束，你得了{}分", p.score),
            DrawPhase::Break => format!("第{}轮揭晓，你已有{}分", self.round, p.score),
            _ => format!(
                "第{}/{}局，全场第{}轮，你是{}，累计{}分，已有{}人猜中，画布上有{}笔",
                self.cycle,
                self.rules.cycles,
                self.round,
                role,
                p.score,
                self.players.iter().filter(|p| p.solved).count(),
                self.strokes.len()
            ),
        };
        let conversation = if self.rules.banter.interval().is_some() {
            self.chat
                .recent(self.chat_start, id)
                .into_iter()
                .filter(|line| !self.spoiler(line))
                .collect()
        } else {
            vec![]
        };
        self.agents[&id]
            .memory
            .context(&p.name, status, conversation)
    }

    // One room-wide timer, regardless of the number of AI seats. Drawing
    // and guessing take priority. No extra calls during breaks or idle rooms.
    pub fn auto_chat(&mut self) -> Option<(i32, Arc<Bot>)> {
        let interval = self.rules.banter.interval()?;
        let now = Instant::now();
        if self.phase != DrawPhase::Drawing
            || self.word.is_none()
            || self.replying.is_some()
            || self.auto_replying.is_some()
            || now < self.next_talk
            || self.host_seen.elapsed() >= Duration::from_secs(30)
            || self.deadline.saturating_duration_since(now) < Duration::from_secs(3)
        {
            return None;
        }
        for _ in 0..self.agents.len() {
            let id = -(self.talk_cursor as i32 + 1);
            self.talk_cursor = (self.talk_cursor + 1) % self.agents.len();
            let a = &self.agents[&id];
            if a.busy || now < a.talk_ready {
                continue;
            }
            self.next_talk = now + Duration::from_secs(interval);
            self.auto_replying = Some(id);
            self.revision += 1;
            return Some((id, a.bot.clone()));
        }
        None
    }

    pub fn receive_chat(
        &mut self,
        target: i32,
        automatic: bool,
        reply: Result<String, &'static str>,
    ) {
        let pending = if automatic {
            &mut self.auto_replying
        } else {
            &mut self.replying
        };
        if *pending != Some(target) {
            return;
        }
        *pending = None;
        let question = if automatic {
            None
        } else {
            self.question.take()
        };
        let spoiler = reply.as_ref().is_ok_and(|s| self.spoiler(s));
        let agent = self.agents.get_mut(&target).unwrap();
        match reply {
            Ok(_) if spoiler => {
                if !automatic {
                    self.chat.ai_notice(
                        self.host,
                        &agent.bot.name,
                        self.round,
                        "回复可能包含本轮答案，已隐藏",
                    );
                }
            }
            Ok(answer) => {
                agent.memory.remember(
                    question.unwrap_or_else(|| format!("第{}轮主动聊天", self.round)),
                    answer.clone(),
                );
                self.chat
                    .bot_reply(target, &agent.bot.name, self.round, &answer);
                agent.talk_ready = Instant::now();
            }
            Err(reason) => {
                let kind = if automatic {
                    "主动聊天失败"
                } else {
                    "回复失败"
                };
                self.chat.ai_notice(
                    self.host,
                    &agent.bot.name,
                    self.round,
                    &format!("{kind} · {reason}"),
                );
                agent.talk_ready = Instant::now() + Duration::from_secs(30);
            }
        }
        self.revision += 1;
    }

    pub fn apply(&mut self, id: i32, action: DrawAction) -> Result<(), AppError> {
        use DrawAction::*;
        use DrawPhase::*;
        let now = Instant::now();
        let active = self.phase == Drawing && now < self.deadline;
        let pen = active && self.drawer == id;
        match action {
            Start { turn }
                if id == self.host
                    && turn == self.turn
                    && matches!(self.phase, Lobby | Finished) =>
            {
                if self.players.len() < 2 {
                    return Err(AppError::Conflict(
                        "至少需要 2 位玩家，可以邀请好友或添加 AI".into(),
                    ));
                }
                for p in &mut self.players {
                    p.score = 0;
                }
                self.round = 0;
                self.replays.clear();
                self.participants = self.players.iter().map(|p| p.id).collect();
                self.order = (1..=self.rules.cycles)
                    .flat_map(|cycle| self.players.iter().map(move |p| (cycle, p.id)))
                    .collect();
                if self.phase == Finished {
                    self.chat_start = self.chat.sequence();
                    for agent in self.agents.values_mut() {
                        agent.memory = Memory::default();
                        agent.talk_ready = now;
                    }
                }
                self.deck = self.theme.deck();
                self.start_turn();
            }
            Choose { turn, index }
                if turn == self.turn
                    && self.phase == Choosing
                    && id == self.drawer
                    && index < 3
                    && now < self.deadline =>
            {
                self.choose(index)
            }
            Skip { turn }
                if id == self.host
                    && turn == self.turn
                    && matches!(self.phase, Choosing | Drawing) =>
            {
                self.finish()
            }
            Guess { turn, text } if turn == self.turn && active && self.word.is_some() => {
                self.guess(id, text)?
            }
            Stroke { turn, stroke } if pen && turn == self.turn => {
                if !stroke.valid() || self.strokes.len() >= MAX_STROKES {
                    return Err(AppError::BadRequest(
                        "笔画无效或已达 200 笔，请撤销或清空".into(),
                    ));
                }
                self.edit(BoardEdit::Stroke { stroke });
                return Ok(());
            }
            Undo { turn } if pen && turn == self.turn => {
                self.edit(BoardEdit::Undo);
                return Ok(());
            }
            Clear { turn } if pen && turn == self.turn => {
                self.edit(BoardEdit::Clear);
                return Ok(());
            }
            _ => return Err(AppError::Forbidden("当前回合无法执行此操作".into())),
        }
        self.revision += 1;
        Ok(())
    }

    pub fn tick(&mut self) -> Vec<(i32, Job)> {
        use DrawPhase::*;
        let present = self.host_seen.elapsed() < Duration::from_secs(30);
        // The artist picks among three candidates and draws in the same
        // request. If selection runs long, only the remaining drawing time
        // may be used. No guess is accepted before the choice is committed.
        if self.phase == Choosing && self.drawer < 0 {
            let artist = self.agents.get_mut(&self.drawer).unwrap();
            if !artist.busy && present {
                artist.busy = true;
                let choices = std::array::from_fn(|i| self.deck[i].word.clone());
                return vec![(self.drawer, Job::Draw(artist.bot.clone(), choices))];
            }
            if Instant::now() >= self.deadline && artist.busy {
                self.phase = Drawing;
                self.deadline =
                    Instant::now() + Duration::from_secs(self.rules.draw_seconds.into());
                self.revision += 1;
            }
            return vec![];
        }
        if Instant::now() >= self.deadline {
            match self.phase {
                Choosing => self.choose(0),
                Drawing => {
                    if self.word.is_none() {
                        self.artist_error("作画超时，请增加作画秒数或换用更快的模型");
                    } else {
                        self.finish();
                    }
                }
                Break if present => {
                    self.start_turn();
                    return self.tick();
                }
                _ => {}
            }
        }
        let mut jobs = vec![];
        if self.phase != Drawing || self.word.is_none() {
            return jobs;
        }
        // Aim to finish the AI drawing with time left for at least one guess.
        let ticks = self
            .deadline
            .saturating_duration_since(Instant::now())
            .as_millis()
            .saturating_sub(5000)
            / 500;
        let batch = self.pending.len().div_ceil(ticks.max(1) as usize).max(2);
        for _ in 0..batch {
            if let Some(stroke) = self.pending.pop_front() {
                self.edit(BoardEdit::Stroke { stroke });
            }
        }
        // start_turn can set a new AI artist's ready time during this tick.
        let now = Instant::now();
        if !present || self.deadline.saturating_duration_since(now) < Duration::from_secs(3) {
            return jobs;
        }
        for (id, a) in &mut self.agents {
            if a.busy || now < a.ready {
                continue;
            }
            let p = self.players.iter().find(|p| p.id == *id).unwrap();
            if *id == self.drawer
                || p.solved
                || p.guesses >= MAX_GUESSES
                || self.strokes.is_empty()
                || a.seen == self.board_version
                || !self.pending.is_empty()
            {
                continue;
            }
            a.seen = self.board_version;
            a.busy = true;
            jobs.push((
                *id,
                Job::Guess(a.bot.clone(), self.theme, self.strokes.clone()),
            ));
        }
        jobs
    }

    fn artist_error(&mut self, reason: &'static str) {
        let name = &self.agents[&self.drawer].bot.name;
        self.chat.ai_notice(
            self.host,
            name,
            self.round,
            &format!("选词作画失败 · {reason}"),
        );
        self.events.push(DrawEvent {
            at_ms: self.elapsed_ms(),
            name: name.clone(),
            text: "未能完成作画，已跳过本轮".into(),
            correct: false,
        });
        self.finish();
    }

    pub fn respond(&mut self, id: i32, reply: Result<Reply, &'static str>) {
        if id == self.drawer
            && self.word.is_none()
            && matches!(self.phase, DrawPhase::Choosing | DrawPhase::Drawing)
        {
            let deadline = self.deadline;
            let drawing = self.phase == DrawPhase::Drawing;
            if drawing && Instant::now() >= deadline {
                return;
            }
            match reply {
                Ok(Reply::Sketch(index, lines)) => {
                    self.choose(index);
                    if drawing {
                        self.deadline = deadline;
                    }
                    let a = self.agents.get_mut(&id).unwrap();
                    a.memory.remember(
                        format!("第{}轮选词作画", self.round),
                        format!("我画了{}笔", lines.len()),
                    );
                    self.pending = lines.into();
                }
                Err(reason) => self.artist_error(reason),
                _ => {}
            }
            return;
        }
        if self.phase != DrawPhase::Drawing
            || self.word.is_none()
            || Instant::now() >= self.deadline
            || id == self.drawer
        {
            return;
        }
        let at_ms = self.elapsed_ms();
        let a = self.agents.get_mut(&id).unwrap();
        a.busy = false;
        a.ready = Instant::now() + Duration::from_secs(13);
        match reply {
            Ok(Reply::Guess(word)) => {
                let correct = self.word.is_some_and(|w| w.matches(&word, true));
                a.memory.remember(
                    format!("第{}轮看画猜词", self.round),
                    if correct {
                        "我已猜中".into()
                    } else {
                        word.clone()
                    },
                );
                let _ = self.guess(id, word);
            }
            Err(reason) => {
                self.chat.ai_notice(
                    self.host,
                    &a.bot.name,
                    self.round,
                    &format!("猜词失败 · {reason}"),
                );
                self.events.push(DrawEvent {
                    at_ms,
                    name: a.bot.name.clone(),
                    text: "本轮无法继续猜词".into(),
                    correct: false,
                });
                self.revision += 1;
                self.players
                    .iter_mut()
                    .find(|p| p.id == id)
                    .unwrap()
                    .guesses = MAX_GUESSES;
                if self.all_done() {
                    self.finish();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai::test_bot;
    use super::*;

    fn match_with_ai() -> Room {
        let bot = test_bot("vision", "https://example.org/v1/chat/completions");
        let mut room = Room::new(
            "ABCDEF".into(),
            1,
            "host".into(),
            Theme::School,
            vec![bot],
            DrawRules::default(),
        );
        room.apply(1, DrawAction::Start { turn: 0 }).unwrap();
        room
    }

    #[test]
    fn ai_guesses_then_draws_once_and_results_are_private() {
        let mut room = match_with_ai();
        let view = serde_json::to_string(&room.snapshot(1)).unwrap();
        assert!(!view.contains("key-vision") && !view.contains("example.org"));
        room.apply(1, DrawAction::Choose { turn: 1, index: 0 })
            .unwrap();
        let word = room.snapshot(1).answer.unwrap();
        let line = DrawStroke {
            color: 0,
            size: 5,
            points: vec![[1, 1], [2, 2]],
        };
        room.agents.get_mut(&-1).unwrap().ready = Instant::now();
        assert!(room.tick().is_empty());
        room.apply(
            1,
            DrawAction::Stroke {
                turn: 1,
                stroke: line.clone(),
            },
        )
        .unwrap();
        assert!(matches!(room.tick().as_slice(), [(-1, Job::Guess(..))]));
        assert!(room.tick().is_empty());
        room.respond(-1, Ok(Reply::Guess(word.clone())));
        assert!(room.phase == DrawPhase::Break);
        assert_eq!(room.players[1].score, 5);
        room.deadline = Instant::now();
        let jobs = room.tick();
        assert!(matches!(jobs.as_slice(),[(-1,Job::Draw(_,w))] if !w.contains(&word)));
        assert!(room.snapshot(1).answer.is_none());
        assert!(room.apply(1, DrawAction::Skip { turn: 1 }).is_err());
        room.respond(-1, Ok(Reply::Sketch(0, vec![line])));
        assert!(room.tick().is_empty());
        assert_eq!(room.snapshot(1).strokes.len(), 1);
        for _ in 0..3 {
            room.apply(
                1,
                DrawAction::Guess {
                    turn: 2,
                    text: "猜错".into(),
                },
            )
            .unwrap();
        }
        assert!(room.phase == DrawPhase::Finished);
        assert!(room.snapshot(1).answer.is_some());
        room.respond(-1, Err("late"));
        assert_eq!(room.events.len(), 3);
    }

    #[test]
    fn timeouts_and_absent_host_do_not_start_more_paid_rounds() {
        let mut room = match_with_ai();
        room.deadline = Instant::now();
        room.tick();
        assert!(room.phase == DrawPhase::Drawing);
        room.deadline = Instant::now();
        room.tick();
        assert!(room.phase == DrawPhase::Break);
        room.host_seen = Instant::now() - Duration::from_secs(40);
        room.deadline = Instant::now();
        assert!(room.tick().is_empty());
        assert_eq!(room.turn, 1);
        room.visit(1);
        assert_eq!(room.tick().len(), 1);
        room.respond(-1, Err("provider unavailable"));
        assert!(room.phase == DrawPhase::Finished);
    }

    #[test]
    fn aliases_and_punctuation_are_checked_without_leaking_hints() {
        let word = Word {
            word: "大熊猫".into(),
            alias: vec!["panda".into(), "熊猫".into()],
        };
        assert!(word.matches("我画的是熊 猫！", false));
        assert!(word.matches("P.A.N.D.A!", true));
        assert!(!word.matches("我的画怎么样", false));
    }

    #[test]
    fn manual_chat_only_allows_host_mentions_and_cannot_reveal_the_word() {
        let mut room = match_with_ai();
        room.players.push(DrawPlayer::new(2, "guest".into()));
        room.chat.join(2, "guest", 1);
        assert!(room.message(2, 1, "你好", Some(-1)).is_err());
        assert!(room.message(2, 1, "普通聊天", None).unwrap().is_none());
        room.apply(1, DrawAction::Choose { turn: 1, index: 0 })
            .unwrap();
        let answer = room.snapshot(1).answer.unwrap();
        assert!(room.message(1, 1, &answer, Some(-1)).is_err());
        assert!(room.message(1, 1, "👏", Some(-1)).unwrap().is_some());
        assert_eq!(room.snapshot(2).replying, Some(-1));
        room.receive_chat(-1, false, Ok(answer.clone()));
        assert!(
            !serde_json::to_string(&room.snapshot(2).chat)
                .unwrap()
                .contains(&answer)
        );
        assert!(room.message(1, 1, "👏", Some(-1)).is_err());
        assert!(!room.players.iter().any(|p| p.guesses != 0));
    }

    #[test]
    fn room_chat_limits_messages_and_hides_pre_join_history() {
        let mut chat = Chat::default();
        chat.join(1, "first", 0);
        chat.send(1, "first", 0, "hi", false).unwrap();
        assert!(matches!(
            chat.send(1, "first", 0, "spam", false),
            Err(AppError::TooManyRequests { .. })
        ));
        chat.join(2, "second", 0);
        assert_eq!(chat.visible(2).len(), 1);
        assert!(chat.send(2, "second", 0, &"好".repeat(121), false).is_err());
        for _ in 0..80 {
            chat.leave(2, "second", 1);
            chat.join(2, "second", 1);
        }
        assert_eq!(chat.visible(1).len(), 60);
    }

    #[test]
    fn full_room_ten_cycles_all_seats_get_one_turn_and_words_do_not_repeat() {
        let rules = DrawRules {
            cycles: 10,
            choose_seconds: 5,
            draw_seconds: 15,
            reveal_seconds: 2,
            ..Default::default()
        };
        let mut room = Room::new(
            "ABCDEF".into(),
            1,
            "host".into(),
            Theme::Mixed,
            vec![],
            rules,
        );
        for id in 2..=SEATS as i32 {
            room.players.push(DrawPlayer::new(id, format!("P{id}")));
        }
        room.apply(1, DrawAction::Start { turn: 0 }).unwrap();
        let mut words = std::collections::HashSet::new();
        for cycle in 1..=rules.cycles {
            for id in 1..=SEATS as i32 {
                assert_eq!((room.cycle, room.drawer), (cycle, id));
                let view = room.snapshot(id);
                assert_eq!(view.total, 120);
                assert!((4800..=5000).contains(&view.remaining_ms));
                assert_eq!(view.choices.len(), 3);
                assert!(view.choices.iter().all(|w| !words.contains(w)));
                room.deadline = Instant::now();
                room.tick();
                assert!((14800..=15000).contains(&room.snapshot(id).remaining_ms));
                let answer = room.word.unwrap().word.clone();
                assert!(words.insert(answer.clone()));
                room.guess(if id == 1 { 2 } else { 1 }, answer).unwrap();
                room.deadline = Instant::now();
                room.tick();
                if room.round == 120 && room.phase == DrawPhase::Finished {
                    continue;
                }
                assert!(room.phase == DrawPhase::Break);
                assert!((1800..=2000).contains(&room.snapshot(1).remaining_ms));
                room.deadline = Instant::now();
                room.tick();
            }
        }
        assert!(room.phase == DrawPhase::Finished);
        assert_eq!(room.players[0].score, 560);
        assert!(room.replay(1, 120).is_some());
    }

    #[test]
    fn leaving_removes_future_turns_in_every_cycle() {
        let mut room = Room::new(
            "ABCDEF".into(),
            1,
            "host".into(),
            Theme::Food,
            vec![],
            DrawRules {
                cycles: 2,
                ..Default::default()
            },
        );
        for id in [2, 3] {
            room.players.push(DrawPlayer::new(id, "guest".into()));
        }
        room.apply(1, DrawAction::Start { turn: 0 }).unwrap();
        room.leave(2);
        assert_eq!(room.snapshot(1).total, 4);
        assert_eq!(room.order, [(1, 3), (2, 1), (2, 3)]);
    }

    #[test]
    fn lively_players_share_personal_history_across_tasks_but_never_private_chat() {
        use super::super::rules::Banter;
        let bots =
            ["A", "B"].map(|model| test_bot(model, "https://example.org/v1/chat/completions"));
        let mut room = Room::new(
            "ABCDEF".into(),
            1,
            "host".into(),
            Theme::Animals,
            bots.into(),
            DrawRules {
                cycles: 2,
                banter: Banter::Lively,
                ..Default::default()
            },
        );
        room.apply(1, DrawAction::Start { turn: 0 }).unwrap();
        assert!(room.auto_chat().is_none());
        room.choose(0);
        let answer = room.word.unwrap().word.clone();
        room.message(1, 1, &format!("秘密{answer}"), None).unwrap();
        assert!(!room.context(-1).scene.contains("秘密"));
        assert!(
            !serde_json::to_string(&room.context(-1).messages)
                .unwrap()
                .contains(&answer)
        );
        room.next_talk = Instant::now();
        assert_eq!(room.auto_chat().unwrap().0, -1);
        assert!(room.auto_chat().is_none());
        room.receive_chat(-1, true, Ok("开场白".into()));
        assert!(room.auto_chat().is_none());
        assert!(room.context(-2).scene.contains("开场白"));
        assert!(
            !serde_json::to_string(&room.context(-2).messages)
                .unwrap()
                .contains("开场白")
        );
        room.next_talk = Instant::now();
        assert_eq!(room.auto_chat().unwrap().0, -2);
        room.receive_chat(-2, true, Ok(answer.clone()));
        assert!(
            !serde_json::to_string(&room.snapshot(1).chat)
                .unwrap()
                .contains("暂时无法回复")
        );
        room.respond(-1, Ok(Reply::Guess("猜词记录".into())));
        room.finish();
        room.start_turn();
        let history = serde_json::to_string(&room.context(-1).messages).unwrap();
        assert!(
            history.contains("开场白") && history.contains("猜词记录") && history.contains(&answer)
        );
        room.respond(-1, Ok(Reply::Sketch(0, vec![])));
        room.finish();
        room.start_turn();
        room.finish();
        room.start_turn();
        assert_eq!(room.cycle, 2);
        assert!(
            serde_json::to_string(&room.context(-1).messages)
                .unwrap()
                .contains("我画了")
        );
        room.choose(0);
        room.next_talk = Instant::now();
        room.host_seen = Instant::now() - Duration::from_secs(35);
        assert!(room.auto_chat().is_none());
        room.visit(1);
        room.order.clear();
        room.finish();
        room.apply(1, DrawAction::Start { turn: room.turn })
            .unwrap();
        assert_eq!(room.context(-1).messages.len(), 1);
        assert!(!room.context(-2).scene.contains("开场白"));
    }

    #[tokio::test]
    async fn one_provider_gets_the_same_players_chat_guesses_and_drawing_across_turns() {
        use super::super::rules::Banter;
        use axum::{Json, Router, routing::post};
        use serde_json::{Value, json};

        async fn provider(Json(body): Json<Value>) -> Json<Value> {
            let messages = body["messages"].as_array().unwrap();
            let prompt = messages.last().unwrap()["content"].as_str().unwrap();
            let transcript = body["messages"].to_string();
            assert!(prompt.contains("画友一号"));
            assert!(!transcript.contains("key-"));
            let output = match messages.len() {
                2 => {
                    assert!(prompt.contains("主动接话") && prompt.contains("看我的"));
                    assert!(!transcript.contains("长颈鹿"));
                    "等你大作"
                }
                4 => {
                    assert!(prompt.contains("根据画面猜") && transcript.contains("等你大作"));
                    assert!(!transcript.contains("长颈鹿"));
                    "雪人"
                }
                6 => {
                    assert!(prompt.contains("彩色线稿") && transcript.contains("雪人"));
                    assert!(transcript.contains("长颈鹿(未中)"));
                    r#"[{"color":0,"size":5,"points":[[10,10],[20,20]]}]"#
                }
                8 => {
                    assert!(prompt.contains("画好了吗") && transcript.contains("我画了1笔"));
                    assert!(transcript.contains("等你大作"));
                    "画好啦"
                }
                _ => panic!("unexpected conversation"),
            };
            Json(json!({"choices":[{"message":{"content":output}}]}))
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
        let mut room = Room::new(
            "ABCDEF".into(),
            1,
            "host".into(),
            Theme::Animals,
            vec![{
                let mut bot = test_bot("text", &url);
                bot.name = "画友一号".into();
                bot
            }],
            DrawRules {
                banter: Banter::Lively,
                ..Default::default()
            },
        );
        room.apply(1, DrawAction::Start { turn: 0 }).unwrap();
        let pos = room.deck.iter().position(|w| w.word == "长颈鹿").unwrap();
        room.deck.swap(0, pos);
        room.choose(0);
        room.message(1, 1, "看我的", None).unwrap();
        room.next_talk = Instant::now();
        let (id, bot) = room.auto_chat().unwrap();
        let answer = bot.chat(room.context(id), None).await.unwrap();
        room.receive_chat(id, true, Ok(answer));
        room.edit(BoardEdit::Stroke {
            stroke: DrawStroke {
                color: 0,
                size: 5,
                points: vec![[10, 10], [20, 20]],
            },
        });
        room.agents.get_mut(&id).unwrap().ready = Instant::now();
        let (_, guess) = room.tick().pop().unwrap();
        let result = guess.execute(room.context(id)).await.unwrap();
        room.respond(id, Ok(result));
        room.finish();
        room.deadline = Instant::now();
        let (_, draw) = room.tick().pop().unwrap();
        let result = draw.execute(room.context(id)).await.unwrap();
        room.respond(id, Ok(result));
        let answer = bot.chat(room.context(id), Some("画好了吗")).await.unwrap();
        assert_eq!(answer, "画好啦");
        server.abort();
    }

    #[test]
    fn ai_selects_from_three_once_and_late_generation_never_accepts_early_guesses() {
        let mut room = match_with_ai();
        room.finish();
        room.deadline = Instant::now();
        let jobs = room.tick();
        let [(-1, Job::Draw(_, options))] = jobs.as_slice() else {
            panic!()
        };
        assert!(room.phase == DrawPhase::Choosing);
        assert!(room.snapshot(1).choices.is_empty());
        assert!(room.tick().is_empty());
        room.deadline = Instant::now();
        assert!(room.tick().is_empty());
        assert!(room.phase == DrawPhase::Drawing);
        assert!(
            room.apply(
                1,
                DrawAction::Guess {
                    turn: room.turn,
                    text: "试试".into()
                }
            )
            .is_err()
        );
        let deadline = room.deadline;
        room.respond(
            -1,
            Ok(Reply::Sketch(
                2,
                vec![DrawStroke {
                    color: 0,
                    size: 3,
                    points: vec![[10, 10]],
                }],
            )),
        );
        assert_eq!(room.word.unwrap().word, options[2]);
        assert_eq!(room.deadline, deadline);
        assert!(room.tick().is_empty());
        assert_eq!(room.snapshot(1).strokes.len(), 1);
        room.guess(1, options[2].clone()).unwrap();
        assert!(room.phase == DrawPhase::Finished);
    }

    #[test]
    fn automatic_chat_does_not_block_mentions_and_provider_errors_reach_only_host() {
        let mut room = match_with_ai();
        room.rules.banter = super::super::rules::Banter::Lively;
        room.players.push(DrawPlayer::new(2, "guest".into()));
        room.chat.join(2, "guest", 1);
        room.choose(0);
        room.next_talk = Instant::now();
        assert!(room.auto_chat().is_some());
        assert!(room.message(1, 1, "👏", Some(-1)).unwrap().is_some());
        room.receive_chat(-1, true, Err("HTTP 429"));
        assert_eq!(room.snapshot(1).replying, Some(-1));
        room.receive_chat(-1, false, Ok("🙌".into()));
        assert_eq!(room.snapshot(1).replying, None);
        let host = serde_json::to_string(&room.snapshot(1).chat).unwrap();
        let guest = serde_json::to_string(&room.snapshot(2).chat).unwrap();
        assert!(host.contains("HTTP 429") && !guest.contains("HTTP 429"));
        assert!(guest.contains("🙌"));
    }
}
