//! Private, single-process matches. Credentials are never part of a room response.
mod ai;
mod game;
mod memory;
mod rules;
mod timeline;
mod words;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use rand::Rng;
use serde::Deserialize;
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::sync::Mutex;
use utoipa::{IntoParams, ToSchema};

use crate::{
    auth_extract::{AuthUser, UserRow},
    error::AppError,
    state::AppState,
};
use game::{DrawAction, DrawView, Room};
use timeline::DrawReplay;
use words::Theme;

pub(crate) type Rooms = Arc<Mutex<HashMap<String, Room>>>;
const SEATS: usize = 12;
const ROOM_LIMIT: usize = 128;
const IDLE: Duration = Duration::from_secs(15 * 60);

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DrawCreate {
    theme: Theme,
    bots: Vec<ai::DrawBot>,
    #[serde(default)]
    rules: rules::DrawRules,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Changes {
    since: Option<u32>,
}

fn missing() -> AppError {
    AppError::NotFound("房间已关闭或房间号有误".into())
}

fn available(rooms: &HashMap<String, Room>, user: &UserRow) -> Result<(), AppError> {
    if user.is_muted {
        return Err(AppError::Forbidden("禁言期间暂时不能参加游戏".into()));
    }
    if rooms.values().any(|r| r.contains(user.id)) {
        return Err(AppError::Conflict("请先退出当前房间".into()));
    }
    Ok(())
}

fn new_code(rooms: &HashMap<String, Room>) -> String {
    const LETTERS: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let mut rng = rand::rng();
    loop {
        let code: String = (0..6)
            .map(|_| LETTERS[rng.random_range(0..LETTERS.len())] as char)
            .collect();
        if !rooms.contains_key(&code) {
            return code;
        }
    }
}

#[utoipa::path(post, path = "/api/v1/draw/test", tag = "draw", request_body = ai::DrawBot,
    responses((status = 200, description = "Model returned a visible reply", body = bool)))]
pub async fn test_bot(
    AuthUser(user): AuthUser,
    Json(input): Json<ai::DrawBot>,
) -> Result<Json<bool>, AppError> {
    if user.is_muted {
        return Err(AppError::Forbidden("禁言期间暂时不能测试 AI".into()));
    }
    // One explicit, bounded request. Use the same client and parser as a room.
    // Never return provider output, URLs or credentials to the browser.
    let bot = input.prepare().await?;
    let context = memory::Memory::default().context(&bot.name, "连接测试".into(), vec![]);
    bot.chat(context, Some("请只回复「准备好了」"))
        .await
        .map_err(|reason| AppError::BadRequest(reason.into()))?;
    Ok(Json(true))
}

#[utoipa::path(get, path = "/api/v1/draw/rooms", tag = "draw",
    responses((status = 200, description = "Current room or null", body = Option<DrawView>)))]
pub async fn current(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Json<Option<DrawView>> {
    let mut rooms = state.draw.lock().await;
    Json(
        rooms
            .values_mut()
            .find(|r| r.contains(user.id))
            .map(|r| r.snapshot(user.id)),
    )
}

#[utoipa::path(post, path = "/api/v1/draw/rooms", tag = "draw", request_body = DrawCreate,
    responses((status = 200, description = "Create a private room", body = DrawView)))]
pub async fn create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(input): Json<DrawCreate>,
) -> Result<Json<DrawView>, AppError> {
    input.rules.validate()?;
    if input.bots.len() >= SEATS {
        return Err(AppError::BadRequest(format!(
            "每个房间最多 {} 位 AI",
            SEATS - 1
        )));
    }
    {
        let rooms = state.draw.lock().await;
        available(&rooms, &user)?;
    }
    // Resolve and pin each provider outside the registry lock.
    let mut bots = Vec::new();
    for (index, bot) in input.bots.into_iter().enumerate() {
        bots.push(bot.prepare().await.map_err(|err| match err {
            AppError::BadRequest(msg) => {
                AppError::BadRequest(format!("AI 玩家 {} · {msg}", index + 1))
            }
            other => other,
        })?);
    }
    let mut rooms = state.draw.lock().await;
    available(&rooms, &user)?;
    if rooms.len() >= ROOM_LIMIT {
        return Err(AppError::ServiceUnavailable("房间已满，请稍后再试".into()));
    }
    let code = new_code(&rooms);
    let mut room = Room::new(
        code.clone(),
        user.id,
        user.username,
        input.theme,
        bots,
        input.rules,
    );
    let result = room.snapshot(user.id);
    let id = room.id;
    rooms.insert(code.clone(), room);
    tokio::spawn(run(Arc::downgrade(&state.draw), code, id));
    Ok(Json(result))
}

#[utoipa::path(post, path = "/api/v1/draw/rooms/{code}/join", tag = "draw",
    params(("code" = String, Path)), responses((status = 200, description = "Join by code", body = DrawView)))]
pub async fn join(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(code): Path<String>,
) -> Result<Json<DrawView>, AppError> {
    let mut rooms = state.draw.lock().await;
    available(&rooms, &user)?;
    let room = rooms
        .get_mut(&code.to_ascii_uppercase())
        .ok_or_else(missing)?;
    room.join(&user)?;
    Ok(Json(room.snapshot(user.id)))
}

#[utoipa::path(get, path = "/api/v1/draw/rooms/{code}", tag = "draw",
    params(("code" = String, Path), Changes), responses((status = 200, description = "Private snapshot, null if unchanged", body = Option<DrawView>)))]
pub async fn view(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(code): Path<String>,
    Query(q): Query<Changes>,
) -> Result<Json<Option<DrawView>>, AppError> {
    let mut rooms = state.draw.lock().await;
    let room = rooms
        .get_mut(&code)
        .filter(|r| r.contains(user.id))
        .ok_or_else(missing)?;
    room.visit(user.id);
    Ok(Json(
        (q.since != Some(room.revision)).then(|| room.snapshot(user.id)),
    ))
}

#[utoipa::path(post, path = "/api/v1/draw/rooms/{code}", tag = "draw", request_body = DrawAction,
    params(("code" = String, Path)), responses((status = 200, description = "Updated snapshot, null on leave", body = Option<DrawView>)))]
pub async fn act(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(code): Path<String>,
    Json(action): Json<DrawAction>,
) -> Result<Json<Option<DrawView>>, AppError> {
    let mut rooms = state.draw.lock().await;
    let room = rooms
        .get_mut(&code)
        .filter(|r| r.contains(user.id))
        .ok_or_else(missing)?;
    if matches!(action, DrawAction::Leave) {
        if room.host == user.id {
            rooms.remove(&code);
        } else {
            room.leave(user.id);
        }
        return Ok(Json(None));
    }
    if user.is_muted {
        return Err(AppError::Forbidden("禁言期间暂时不能参加游戏".into()));
    }
    if let DrawAction::Chat { turn, text, ask } = action {
        if let (Some(bot), Some(target)) = (room.message(user.id, turn, &text, ask)?, ask) {
            spawn_chat(state.draw.clone(), code, room, target, bot, Some(text));
        }
    } else {
        room.apply(user.id, action)?;
    }
    Ok(Json(Some(room.snapshot(user.id))))
}

#[utoipa::path(get, path = "/api/v1/draw/rooms/{code}/replay/{round}", tag = "draw",
    params(("code" = String, Path), ("round" = usize, Path)),
    responses((status = 200, description = "Completed match round, participants only", body = DrawReplay)))]
pub async fn replay(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((code, round)): Path<(String, usize)>,
) -> Result<Json<DrawReplay>, AppError> {
    state
        .draw
        .lock()
        .await
        .get(&code)
        .and_then(|r| r.replay(user.id, round))
        .map(Json)
        .ok_or_else(|| AppError::NotFound("本轮回放不可用，请在全场结束后查看".into()))
}

fn spawn_chat(
    registry: Rooms,
    code: String,
    room: &Room,
    target: i32,
    bot: Arc<ai::Bot>,
    text: Option<String>,
) {
    let (id, turn) = (room.id, room.turn);
    let context = room.context(target);
    tokio::spawn(async move {
        let reply = bot.chat(context, text.as_deref()).await;
        let mut all = registry.lock().await;
        if let Some(room) = all.get_mut(&code).filter(|r| r.id == id && r.turn == turn) {
            room.receive_chat(target, text.is_none(), reply);
        }
    });
}

// Only state transitions run under the lock. Timers do not depend on a browser
// staying visible, and a late provider response cannot affect another turn.
async fn run(weak: std::sync::Weak<Mutex<HashMap<String, Room>>>, code: String, id: uuid::Uuid) {
    loop {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let Some(rooms) = weak.upgrade() else { break };
        let mut all = rooms.lock().await;
        let Some(room) = all.get_mut(&code).filter(|r| r.id == id) else {
            break;
        };
        if room.host_seen.elapsed() >= IDLE {
            all.remove(&code);
            break;
        }
        let jobs = room.tick();
        let turn = room.turn;
        if let Some((target, bot)) = room.auto_chat() {
            spawn_chat(rooms.clone(), code.clone(), room, target, bot, None);
        }
        for (player, job) in jobs {
            let context = room.context(player);
            let code = code.clone();
            let rooms = rooms.clone();
            tokio::spawn(async move {
                let answer = job.execute(context).await;
                let mut all = rooms.lock().await;
                if let Some(room) = all.get_mut(&code).filter(|r| r.id == id && r.turn == turn) {
                    room.respond(player, answer);
                }
            });
        }
    }
}
