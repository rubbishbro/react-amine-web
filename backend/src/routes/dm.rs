use axum::{
    Json,
    extract::{
        Path, Query, State,
        ws::{Message as WsMessage, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, header},
    response::Response,
};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    auth_extract::AuthUser, error::AppError, routes::notifications::UnreadCountResponse,
    state::AppState,
};

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DmMessageOut {
    pub id: i32,
    pub sender_id: i32,
    pub receiver_id: i32,
    pub content: String,
    pub attachment_id: Option<Uuid>,
    pub is_read: bool,
    pub recalled: bool,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DmThreadSummary {
    pub other_id: i32,
    pub other_name: String,
    pub other_avatar: Option<String>,
    pub other_title: Option<String>,
    pub other_is_superuser: bool,
    pub other_online: bool,
    pub other_last_seen: Option<NaiveDateTime>,
    pub unread_count: i64,
    pub last_message: DmMessageOut,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PresenceResponse {
    pub online_count: i64,
    pub online_user_ids: Vec<i32>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SendMessageRequest {
    pub receiver_id: i32,
    pub content: String,
    pub attachment_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MarkedReadResponse {
    pub marked_read: u64,
}

#[derive(Deserialize, ToSchema)]
pub struct ReadMessagesRequest {
    pub message_ids: Vec<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DeletedMessageResponse {
    pub deleted: bool,
    pub message_id: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct WsTicketResponse {
    pub ticket: String,
    pub expires_in: u64,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct DmThreadQuery {
    /// Fetch the page immediately before this message in the same conversation.
    pub before_id: Option<i32>,
    #[serde(default)]
    pub skip: i64,
    #[serde(default = "default_dm_limit")]
    pub limit: i64,
}

#[derive(Debug, Deserialize)]
pub struct WsConnectQuery {
    pub ticket: String,
}

#[derive(Debug, FromRow)]
struct DmRow {
    id: i32,
    sender_id: i32,
    receiver_id: i32,
    content: String,
    attachment_id: Option<Uuid>,
    is_read: bool,
    recalled: bool,
    created_at: NaiveDateTime,
}

#[derive(Debug, FromRow)]
struct DmThreadRow {
    other_id: i32,
    other_name: String,
    other_avatar: Option<String>,
    other_title: Option<String>,
    other_is_superuser: bool,
    unread_count: i64,
    id: i32,
    sender_id: i32,
    receiver_id: i32,
    content: String,
    attachment_id: Option<Uuid>,
    is_read: bool,
    recalled: bool,
    created_at: NaiveDateTime,
}

impl From<DmRow> for DmMessageOut {
    fn from(r: DmRow) -> Self {
        Self {
            id: r.id,
            sender_id: r.sender_id,
            receiver_id: r.receiver_id,
            content: if r.recalled {
                "该消息已撤回".to_string()
            } else {
                r.content
            },
            attachment_id: r.attachment_id,
            is_read: r.is_read,
            recalled: r.recalled,
            created_at: r.created_at,
        }
    }
}

fn default_dm_limit() -> i64 {
    50
}

async fn ensure_can_message(
    pool: &sqlx::PgPool,
    sender_id: i32,
    receiver_id: i32,
) -> Result<(), AppError> {
    if sender_id == receiver_id {
        return Err(AppError::BadRequest("不能给自己发私信".into()));
    }
    let target: Option<(bool, bool)> =
        sqlx::query_as(r#"SELECT is_active, is_banned FROM public."user" WHERE id = $1"#)
            .bind(receiver_id)
            .fetch_optional(pool)
            .await?;
    match target {
        Some((true, false)) => {}
        _ => return Err(AppError::NotFound("User not found".into())),
    }

    let blocked: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM public.user_relation
            WHERE relation_type = 'BLOCK'::public.relationtype
              AND ((from_user_id = $1 AND to_user_id = $2) OR (from_user_id = $2 AND to_user_id = $1))
        )
        "#,
    )
    .bind(sender_id)
    .bind(receiver_id)
    .fetch_one(pool)
    .await?;
    if blocked {
        return Err(AppError::Forbidden("Messaging is blocked".into()));
    }
    Ok(())
}

async fn persist_and_push_dm(
    state: &AppState,
    sender_id: i32,
    receiver_id: i32,
    content: &str,
    attachment_id: Option<Uuid>,
) -> Result<DmMessageOut, AppError> {
    let trimmed = content.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 2000 {
        return Err(AppError::BadRequest(
            "消息长度须在 1 到 2000 字符之间".into(),
        ));
    }

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;
    ensure_can_message(pool, sender_id, receiver_id).await?;

    let mut tx = pool.begin().await?;
    if let Some(att_id) = attachment_id {
        let att: Option<(i32, Option<i32>)> =
            sqlx::query_as("SELECT owner_id, receiver_id FROM public.dmattachment WHERE id = $1")
                .bind(att_id)
                .fetch_optional(&mut *tx)
                .await?;
        let Some((owner_id, bound_receiver)) = att else {
            return Err(AppError::NotFound("Attachment not found".into()));
        };
        if owner_id != sender_id {
            return Err(AppError::NotFound("Attachment not found".into()));
        }
        if bound_receiver.is_some() {
            return Err(AppError::Conflict("Attachment is already bound".into()));
        }
        sqlx::query("UPDATE public.dmattachment SET receiver_id = $1 WHERE id = $2")
            .bind(receiver_id)
            .bind(att_id)
            .execute(&mut *tx)
            .await?;
    }

    let row = sqlx::query_as::<_, DmRow>(
        r#"
        INSERT INTO public.directmessage (sender_id, receiver_id, content, attachment_id, is_read, recalled, created_at)
        VALUES ($1, $2, $3, $4, FALSE, FALSE, NOW())
        RETURNING id, sender_id, receiver_id, content, attachment_id, is_read, recalled, created_at
        "#,
    )
    .bind(sender_id)
    .bind(receiver_id)
    .bind(trimmed)
    .bind(attachment_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    let out = DmMessageOut::from(row);

    let event = serde_json::json!({
        "event": "new_message",
        "data": &out,
    });
    state.dm_hub.send_json(receiver_id, &event).await;
    state.dm_hub.send_json(sender_id, &event).await;

    Ok(out)
}

#[utoipa::path(
    get,
    path = "/api/v1/dm/threads",
    tag = "dm",
    responses((status = 200, description = "Direct message conversation threads", body = Vec<DmThreadSummary>))
)]
pub async fn list_threads(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<Vec<DmThreadSummary>>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let rows = sqlx::query_as::<_, DmThreadRow>(
        r#"
        WITH latest AS (
            SELECT DISTINCT ON (
                CASE WHEN sender_id = $1 THEN receiver_id ELSE sender_id END
            )
                CASE WHEN sender_id = $1 THEN receiver_id ELSE sender_id END AS other_id,
                id, sender_id, receiver_id, content, attachment_id, is_read, recalled, created_at
            FROM public.directmessage
            WHERE sender_id = $1 OR receiver_id = $1
            ORDER BY
                CASE WHEN sender_id = $1 THEN receiver_id ELSE sender_id END,
                created_at DESC,
                id DESC
        ),
        unreads AS (
            SELECT sender_id AS other_id, COUNT(*) AS unread_count
            FROM public.directmessage
            WHERE receiver_id = $1 AND is_read = FALSE
            GROUP BY sender_id
        )
        SELECT
            l.other_id,
            COALESCE(u.username, l.other_id::text) AS other_name,
            u.avatar_url AS other_avatar,
            u.title AS other_title,
            COALESCE(u.is_superuser, FALSE) AS other_is_superuser,
            COALESCE(un.unread_count, 0) AS unread_count,
            l.id, l.sender_id, l.receiver_id, l.content, l.attachment_id,
            l.is_read, l.recalled, l.created_at
        FROM latest l
        LEFT JOIN public."user" u ON u.id = l.other_id
        LEFT JOIN unreads un ON un.other_id = l.other_id
        ORDER BY l.created_at DESC
        "#,
    )
    .bind(user.id)
    .fetch_all(pool)
    .await?;

    let mut threads = Vec::with_capacity(rows.len());
    for r in rows {
        let other_online = state.dm_hub.is_online(r.other_id).await;
        let other_last_seen = if other_online {
            None
        } else {
            state.dm_hub.last_seen(r.other_id).await
        };
        threads.push(DmThreadSummary {
            other_id: r.other_id,
            other_name: r.other_name,
            other_avatar: r.other_avatar,
            other_title: r.other_title,
            other_is_superuser: r.other_is_superuser,
            other_online,
            other_last_seen,
            unread_count: r.unread_count,
            last_message: DmMessageOut {
                id: r.id,
                sender_id: r.sender_id,
                receiver_id: r.receiver_id,
                content: if r.recalled {
                    "该消息已撤回".to_string()
                } else {
                    r.content
                },
                attachment_id: r.attachment_id,
                is_read: r.is_read,
                recalled: r.recalled,
                created_at: r.created_at,
            },
        });
    }

    Ok(Json(threads))
}

#[utoipa::path(
    get,
    path = "/api/v1/dm/presence",
    tag = "dm",
    responses((status = 200, description = "Currently online user IDs and count", body = PresenceResponse))
)]
pub async fn get_presence(State(state): State<AppState>) -> Json<PresenceResponse> {
    let online_user_ids = state.dm_hub.online_user_ids().await;
    let online_count = online_user_ids.len() as i64;
    Json(PresenceResponse {
        online_count,
        online_user_ids,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/dm/thread/{other_id}",
    tag = "dm",
    params(("other_id" = i32, Path, description = "Peer user ID"), DmThreadQuery),
    responses((status = 200, description = "Latest page in chronological order, without changing read status", body = Vec<DmMessageOut>))
)]
pub async fn get_thread(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(other_id): Path<i32>,
    Query(query): Query<DmThreadQuery>,
) -> Result<Json<Vec<DmMessageOut>>, AppError> {
    if other_id <= 0 {
        return Err(AppError::BadRequest("Invalid user id".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let rows = sqlx::query_as::<_, DmRow>(
        r#"
        SELECT id, sender_id, receiver_id, content, attachment_id, is_read, recalled, created_at
        FROM public.directmessage
        WHERE ((sender_id = $1 AND receiver_id = $2) OR (sender_id = $2 AND receiver_id = $1))
          AND ($5::int IS NULL OR (created_at, id) < (
              SELECT created_at, id FROM public.directmessage
              WHERE id = $5 AND ((sender_id = $1 AND receiver_id = $2) OR (sender_id = $2 AND receiver_id = $1))
          ))
        ORDER BY created_at DESC, id DESC
        OFFSET $3 LIMIT $4
        "#,
    )
    .bind(user.id)
    .bind(other_id)
    .bind(query.skip.clamp(0, 10_000))
    .bind(query.limit.clamp(1, 100))
    .bind(query.before_id)
    .fetch_all(pool)
    .await?;

    Ok(Json(
        rows.into_iter().rev().map(DmMessageOut::from).collect(),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/dm/thread/{other_id}/read",
    tag = "dm",
    request_body = ReadMessagesRequest,
    params(("other_id" = i32, Path, description = "Peer user ID")),
    responses((status = 200, description = "Marked incoming messages read", body = MarkedReadResponse))
)]
pub async fn mark_thread_read(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(other_id): Path<i32>,
    Json(payload): Json<ReadMessagesRequest>,
) -> Result<Json<MarkedReadResponse>, AppError> {
    if !(1..=100).contains(&payload.message_ids.len()) {
        return Err(AppError::BadRequest("每次可确认 1 到 100 条私信".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let marked_read = sqlx::query(
        "UPDATE public.directmessage SET is_read = TRUE WHERE sender_id = $1 AND receiver_id = $2 AND is_read = FALSE AND id = ANY($3)",
    )
    .bind(other_id)
    .bind(user.id)
    .bind(&payload.message_ids)
    .execute(pool)
    .await?
    .rows_affected();

    if marked_read > 0 {
        let ev = serde_json::json!({
            "event": "messages_read",
            "data": {
                "reader_id": user.id,
                "message_ids": payload.message_ids,
            }
        });
        state.dm_hub.send_json(other_id, &ev).await;
    }

    Ok(Json(MarkedReadResponse { marked_read }))
}

#[utoipa::path(
    post,
    path = "/api/v1/dm/send",
    tag = "dm",
    request_body = SendMessageRequest,
    responses((status = 200, description = "Message sent and pushed via WebSocket", body = DmMessageOut))
)]
pub async fn send_message(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(payload): Json<SendMessageRequest>,
) -> Result<Json<DmMessageOut>, AppError> {
    let out = persist_and_push_dm(
        &state,
        user.id,
        payload.receiver_id,
        &payload.content,
        payload.attachment_id,
    )
    .await?;
    Ok(Json(out))
}

#[utoipa::path(
    post,
    path = "/api/v1/dm/{message_id}/recall",
    tag = "dm",
    params(("message_id" = i32, Path, description = "Message ID")),
    responses((status = 200, description = "Message recalled", body = DmMessageOut))
)]
pub async fn recall_message(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(message_id): Path<i32>,
) -> Result<Json<DmMessageOut>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let row = sqlx::query_as::<_, DmRow>(
        r#"
        UPDATE public.directmessage
        SET recalled = TRUE
        WHERE id = $1 AND sender_id = $2
        RETURNING id, sender_id, receiver_id, content, attachment_id, is_read, recalled, created_at
        "#,
    )
    .bind(message_id)
    .bind(user.id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("消息不存在或无权撤回".into()))?;

    let out = DmMessageOut::from(row);
    let event = serde_json::json!({
        "event": "message_recalled",
        "data": &out,
    });
    state.dm_hub.send_json(out.receiver_id, &event).await;
    state.dm_hub.send_json(out.sender_id, &event).await;

    Ok(Json(out))
}

#[utoipa::path(
    delete,
    path = "/api/v1/dm/{message_id}",
    tag = "dm",
    params(("message_id" = i32, Path, description = "Message ID")),
    responses((status = 200, description = "Message deleted", body = DeletedMessageResponse))
)]
pub async fn delete_message(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(message_id): Path<i32>,
) -> Result<Json<DeletedMessageResponse>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let removed = sqlx::query(
        "DELETE FROM public.directmessage WHERE id = $1 AND (sender_id = $2 OR receiver_id = $2)",
    )
    .bind(message_id)
    .bind(user.id)
    .execute(pool)
    .await?
    .rows_affected();

    if removed == 0 {
        return Err(AppError::NotFound("消息不存在或无权删除".into()));
    }
    Ok(Json(DeletedMessageResponse {
        deleted: true,
        message_id,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/dm/unread-count",
    tag = "dm",
    responses((status = 200, description = "Unread DM count", body = UnreadCountResponse))
)]
pub async fn unread_count(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<UnreadCountResponse>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let unread_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM public.directmessage WHERE receiver_id = $1 AND is_read = FALSE",
    )
    .bind(user.id)
    .fetch_one(pool)
    .await?;

    Ok(Json(UnreadCountResponse { unread_count }))
}

#[utoipa::path(
    post,
    path = "/api/v1/dm/ws-ticket",
    tag = "dm",
    responses((status = 200, description = "60s single-use WebSocket ticket", body = WsTicketResponse))
)]
pub async fn issue_ws_ticket(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<WsTicketResponse>, AppError> {
    let ticket = state
        .sessions
        .create_ws_ticket(user.id)
        .await
        .map_err(|_| AppError::ServiceUnavailable("Session service unavailable".into()))?;
    Ok(Json(WsTicketResponse {
        ticket,
        expires_in: 60,
    }))
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<i32>,
    Query(query): Query<WsConnectQuery>,
) -> Result<Response, AppError> {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !origin.is_empty() && !state.config.cors_origins.iter().any(|o| o == origin) {
        return Err(AppError::Forbidden("Origin not allowed".into()));
    }

    let authed_id = state
        .sessions
        .consume_ws_ticket(&query.ticket)
        .await
        .map_err(|_| AppError::ServiceUnavailable("Session service unavailable".into()))?;
    if authed_id != Some(user_id) {
        return Err(AppError::Unauthorized(
            "Invalid or expired WS ticket".into(),
        ));
    }

    if let Some(pool) = state.db.as_ref() {
        let ok: Option<(bool, bool)> =
            sqlx::query_as(r#"SELECT is_active, is_banned FROM public."user" WHERE id = $1"#)
                .bind(user_id)
                .fetch_optional(pool)
                .await?;
        if ok != Some((true, false)) {
            return Err(AppError::Unauthorized("Account inactive or banned".into()));
        }
    }

    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state, user_id)))
}

#[derive(Debug, Deserialize)]
struct ClientWsFrame {
    event: String,
    receiver_id: Option<i32>,
    content: Option<String>,
    attachment_id: Option<Uuid>,
    message_id: Option<i32>,
}

async fn handle_socket(mut socket: WebSocket, state: AppState, user_id: i32) {
    let Some((conn_id, mut rx, became_online)) = state.dm_hub.register_with_presence(user_id).await
    else {
        let _ = socket
            .send(WsMessage::Text(
                r#"{"event":"error","detail":"Too many connections"}"#.into(),
            ))
            .await;
        let _ = socket.send(WsMessage::Close(None)).await;
        return;
    };

    let snapshot = serde_json::json!({
        "event": "presence_snapshot",
        "data": {
            "online_user_ids": state.dm_hub.online_user_ids().await,
        }
    });
    let _ = socket
        .send(WsMessage::Text(snapshot.to_string().into()))
        .await;

    if became_online {
        state
            .dm_hub
            .broadcast_json(&serde_json::json!({
                "event": "presence_change",
                "data": {
                    "user_id": user_id,
                    "online": true,
                }
            }))
            .await;
    }

    loop {
        tokio::select! {
            outbound = rx.recv() => {
                let Some(outbound) = outbound else {
                    let _ = socket.send(WsMessage::Close(None)).await;
                    break;
                };
                if socket.send(WsMessage::Text(outbound.into())).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(WsMessage::Text(text))) => {
                        let Ok(frame) = serde_json::from_str::<ClientWsFrame>(&text) else {
                            let _ = socket.send(WsMessage::Text(r#"{"event":"error","detail":"Invalid JSON"}"#.into())).await;
                            continue;
                        };
                        match frame.event.as_str() {
                            "ping" => {
                                let _ = socket.send(WsMessage::Text(r#"{"event":"pong"}"#.into())).await;
                            }
                            "typing" => {
                                if let Some(rid) = frame.receiver_id
                                    && rid > 0
                                    && rid != user_id
                                {
                                    state
                                        .dm_hub
                                        .send_json(
                                            rid,
                                            &serde_json::json!({
                                                "event": "typing",
                                                "data": { "sender_id": user_id }
                                            }),
                                        )
                                        .await;
                                }
                            }
                            "send" => {
                                if let (Some(rid), Some(content)) = (frame.receiver_id, frame.content)
                                    && let Err(err) = persist_and_push_dm(&state, user_id, rid, &content, frame.attachment_id).await
                                {
                                    let payload = serde_json::json!({"event": "error", "detail": err.to_string()});
                                    let _ = socket.send(WsMessage::Text(payload.to_string().into())).await;
                                }
                            }
                            "recall" => {
                                if let (Some(mid), Some(pool)) = (frame.message_id, state.db.as_ref())
                                    && let Ok(Some(row)) = sqlx::query_as::<_, DmRow>(
                                        r#"
                                        UPDATE public.directmessage
                                        SET recalled = TRUE
                                        WHERE id = $1 AND sender_id = $2
                                        RETURNING id, sender_id, receiver_id, content, attachment_id, is_read, recalled, created_at
                                        "#,
                                    )
                                    .bind(mid)
                                    .bind(user_id)
                                    .fetch_optional(pool)
                                    .await
                                {
                                    let out = DmMessageOut::from(row);
                                    let ev = serde_json::json!({"event": "message_recalled", "data": &out});
                                    state.dm_hub.send_json(out.receiver_id, &ev).await;
                                    state.dm_hub.send_json(out.sender_id, &ev).await;
                                }
                            }
                            _ => {}
                        }
                    }
                    Some(Ok(WsMessage::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }

    let went_offline = state.dm_hub.unregister(user_id, conn_id).await;
    if went_offline {
        state
            .dm_hub
            .broadcast_json(&serde_json::json!({
                "event": "presence_change",
                "data": {
                    "user_id": user_id,
                    "online": false,
                    "last_seen": state.dm_hub.last_seen(user_id).await,
                }
            }))
            .await;
    }
}
