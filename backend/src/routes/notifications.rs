use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};

use crate::{
    auth_extract::AuthUser, error::AppError, routes::auth::MessageResponse, state::AppState,
};

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct NotificationOut {
    pub id: i32,
    pub recipient_id: i32,
    pub sender_id: Option<i32>,
    pub sender_name: Option<String>,
    pub sender_avatar: Option<String>,
    #[sqlx(rename = "type_text")]
    #[serde(rename = "type")]
    pub notif_type: String,
    pub post_id: Option<i32>,
    pub post_title: Option<String>,
    pub comment_id: Option<i32>,
    pub content: Option<String>,
    pub is_read: bool,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UnreadCountResponse {
    pub unread_count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MarkedCountResponse {
    pub marked: u64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DeletedCountResponse {
    pub deleted: u64,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct NotificationListQuery {
    #[serde(default)]
    pub skip: i64,
    #[serde(default = "default_notif_limit")]
    pub limit: i64,
    #[serde(default)]
    pub unread_only: bool,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct AnnouncementOut {
    pub id: i32,
    pub title: String,
    pub content: String,
    pub created_at: NaiveDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AnnouncementCreateRequest {
    pub title: String,
    pub content: String,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct AnnouncementListQuery {
    #[serde(default)]
    pub skip: i64,
    #[serde(default = "default_ann_limit")]
    pub limit: i64,
}

fn default_notif_limit() -> i64 {
    50
}

fn default_ann_limit() -> i64 {
    20
}

#[utoipa::path(
    get,
    path = "/api/v1/notifications",
    tag = "notifications",
    params(NotificationListQuery),
    responses((status = 200, description = "User notifications", body = Vec<NotificationOut>))
)]
pub async fn list_notifications(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Query(query): Query<NotificationListQuery>,
) -> Result<Json<Vec<NotificationOut>>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let rows = sqlx::query_as::<_, NotificationOut>(
        r#"
        SELECT n.id, n.recipient_id, n.sender_id,
               u.username AS sender_name,
               u.avatar_url AS sender_avatar,
               n.type::text AS type_text,
               n.post_id,
               p.title AS post_title,
               n.comment_id, n.content, n.is_read, n.created_at
        FROM public.notification n
        LEFT JOIN public."user" u ON u.id = n.sender_id
        LEFT JOIN public.post p ON p.id = n.post_id
        WHERE n.recipient_id = $1
          AND ($2 = FALSE OR n.is_read = FALSE)
        ORDER BY n.created_at DESC, n.id DESC
        OFFSET $3 LIMIT $4
        "#,
    )
    .bind(user.id)
    .bind(query.unread_only)
    .bind(query.skip.clamp(0, 100_000))
    .bind(query.limit.clamp(1, 200))
    .fetch_all(pool)
    .await?;

    Ok(Json(rows))
}

#[utoipa::path(
    get,
    path = "/api/v1/notifications/unread-count",
    tag = "notifications",
    responses((status = 200, description = "Unread notification count", body = UnreadCountResponse))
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
        "SELECT COUNT(*) FROM public.notification WHERE recipient_id = $1 AND is_read = FALSE",
    )
    .bind(user.id)
    .fetch_one(pool)
    .await?;

    Ok(Json(UnreadCountResponse { unread_count }))
}

#[utoipa::path(
    patch,
    path = "/api/v1/notifications/{notification_id}/read",
    tag = "notifications",
    params(("notification_id" = i32, Path, description = "Notification ID")),
    responses((status = 200, description = "Marked notification read", body = NotificationOut))
)]
pub async fn mark_read(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(notification_id): Path<i32>,
) -> Result<Json<NotificationOut>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let row = sqlx::query_as::<_, NotificationOut>(
        r#"
        WITH updated AS (
            UPDATE public.notification
            SET is_read = TRUE
            WHERE id = $1 AND recipient_id = $2
            RETURNING id, recipient_id, sender_id, type::text AS type_text,
                      post_id, comment_id, content, is_read, created_at
        )
        SELECT n.id, n.recipient_id, n.sender_id,
               u.username AS sender_name,
               u.avatar_url AS sender_avatar,
               n.type_text,
               n.post_id,
               p.title AS post_title,
               n.comment_id, n.content, n.is_read, n.created_at
        FROM updated n
        LEFT JOIN public."user" u ON u.id = n.sender_id
        LEFT JOIN public.post p ON p.id = n.post_id
        "#,
    )
    .bind(notification_id)
    .bind(user.id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("通知不存在".into()))?;

    Ok(Json(row))
}

#[utoipa::path(
    post,
    path = "/api/v1/notifications/read-all",
    tag = "notifications",
    responses((status = 200, description = "Marked all read", body = MarkedCountResponse))
)]
pub async fn mark_all_read(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<MarkedCountResponse>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let marked = sqlx::query(
        "UPDATE public.notification SET is_read = TRUE WHERE recipient_id = $1 AND is_read = FALSE",
    )
    .bind(user.id)
    .execute(pool)
    .await?
    .rows_affected();

    Ok(Json(MarkedCountResponse { marked }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/notifications/clear-read",
    tag = "notifications",
    responses((status = 200, description = "Deleted read notifications", body = DeletedCountResponse))
)]
pub async fn clear_read(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<DeletedCountResponse>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let deleted =
        sqlx::query("DELETE FROM public.notification WHERE recipient_id = $1 AND is_read = TRUE")
            .bind(user.id)
            .execute(pool)
            .await?
            .rows_affected();

    Ok(Json(DeletedCountResponse { deleted }))
}

#[utoipa::path(
    get,
    path = "/api/v1/notifications/announcements",
    tag = "announcements",
    params(AnnouncementListQuery),
    responses((status = 200, description = "System announcements", body = Vec<AnnouncementOut>))
)]
pub async fn list_announcements(
    State(state): State<AppState>,
    Query(query): Query<AnnouncementListQuery>,
) -> Result<Json<Vec<AnnouncementOut>>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let rows = sqlx::query_as::<_, AnnouncementOut>(
        r#"
        SELECT id, title, content, created_at
        FROM public.announcement
        ORDER BY created_at DESC, id DESC
        OFFSET $1 LIMIT $2
        "#,
    )
    .bind(query.skip.clamp(0, 10_000))
    .bind(query.limit.clamp(1, 50))
    .fetch_all(pool)
    .await?;

    Ok(Json(rows))
}

#[utoipa::path(
    post,
    path = "/api/v1/notifications/announcements",
    tag = "announcements",
    request_body = AnnouncementCreateRequest,
    responses(
        (status = 201, description = "Announcement published", body = AnnouncementOut),
        (status = 403, description = "Admin required")
    )
)]
pub async fn create_announcement(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(payload): Json<AnnouncementCreateRequest>,
) -> Result<(StatusCode, Json<AnnouncementOut>), AppError> {
    if !user.is_superuser {
        return Err(AppError::Forbidden("需要管理员权限".into()));
    }
    let title = payload.title.trim();
    let content = payload.content.trim();
    if title.is_empty() || title.chars().count() > 120 {
        return Err(AppError::BadRequest(
            "公告标题长度须在 1 到 120 字符之间".into(),
        ));
    }
    if content.is_empty() || content.chars().count() > 5000 {
        return Err(AppError::BadRequest(
            "公告内容长度须在 1 到 5000 字符之间".into(),
        ));
    }

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let row = sqlx::query_as::<_, AnnouncementOut>(
        r#"
        INSERT INTO public.announcement (title, content, author_id, created_at, updated_at)
        VALUES ($1, $2, $3, NOW(), NOW())
        RETURNING id, title, content, created_at
        "#,
    )
    .bind(title)
    .bind(content)
    .bind(user.id)
    .fetch_one(pool)
    .await?;

    Ok((StatusCode::CREATED, Json(row)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/notifications/announcements/{announcement_id}",
    tag = "announcements",
    params(("announcement_id" = i32, Path, description = "Announcement ID")),
    responses((status = 200, description = "Announcement deleted", body = MessageResponse))
)]
pub async fn delete_announcement(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(announcement_id): Path<i32>,
) -> Result<Json<MessageResponse>, AppError> {
    if !user.is_superuser {
        return Err(AppError::Forbidden("需要管理员权限".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let removed = sqlx::query("DELETE FROM public.announcement WHERE id = $1")
        .bind(announcement_id)
        .execute(pool)
        .await?
        .rows_affected();

    if removed == 0 {
        return Err(AppError::NotFound("公告不存在".into()));
    }
    Ok(Json(MessageResponse {
        message: "公告已删除".into(),
    }))
}
