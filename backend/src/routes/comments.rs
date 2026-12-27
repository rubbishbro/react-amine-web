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
    auth_extract::{AuthUser, OptionalAuthUser},
    error::AppError,
    routes::auth::MessageResponse,
    state::AppState,
};

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct CommentWithAuthor {
    pub id: i32,
    pub content: String,
    pub post_id: i32,
    pub author_id: i32,
    pub parent_id: Option<i32>,
    pub likes: i32,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub is_deleted: bool,
    pub author_name: String,
    pub author_avatar: Option<String>,
    pub author_title: Option<String>,
    pub author_is_superuser: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CommentCreateRequest {
    pub post_id: i32,
    pub content: String,
    pub parent_id: Option<i32>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CommentUpdateRequest {
    pub content: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CommentLikeResponse {
    pub success: bool,
    pub likes: i32,
    pub liked: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CommentCountResponse {
    pub post_id: i32,
    pub count: i64,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct CommentPageQuery {
    #[serde(default)]
    pub skip: i64,
    #[serde(default = "default_comment_limit")]
    pub limit: i64,
}

fn default_comment_limit() -> i64 {
    100
}

#[utoipa::path(
    post,
    path = "/api/v1/comments",
    tag = "comments",
    request_body = CommentCreateRequest,
    responses(
        (status = 201, description = "Comment created", body = CommentWithAuthor),
        (status = 403, description = "User is muted"),
        (status = 404, description = "Post or parent comment not found")
    )
)]
pub async fn create_comment(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(payload): Json<CommentCreateRequest>,
) -> Result<(StatusCode, Json<CommentWithAuthor>), AppError> {
    if user.is_muted {
        return Err(AppError::Forbidden("您已被禁言，无法发表评论".into()));
    }
    let content = payload.content.trim();
    if content.is_empty() || content.chars().count() > 2000 {
        return Err(AppError::BadRequest(
            "评论长度须在 1 到 2000 字符之间".into(),
        ));
    }

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let post_meta: Option<(bool, Option<i32>)> =
        sqlx::query_as("SELECT is_published, author_id FROM public.post WHERE id = $1")
            .bind(payload.post_id)
            .fetch_optional(pool)
            .await?;

    let Some((is_published, post_author_id)) = post_meta else {
        return Err(AppError::NotFound("帖子不存在".into()));
    };
    if !is_published {
        return Err(AppError::NotFound("帖子不存在".into()));
    }

    let mut recipient_id = post_author_id;
    if let Some(pid) = payload.parent_id {
        let parent_meta: Option<(i32, i32)> =
            sqlx::query_as("SELECT post_id, author_id FROM public.comment WHERE id = $1")
                .bind(pid)
                .fetch_optional(pool)
                .await?;
        let Some((parent_post_id, parent_author_id)) = parent_meta else {
            return Err(AppError::NotFound("父评论不存在".into()));
        };
        if parent_post_id != payload.post_id {
            return Err(AppError::BadRequest("父评论不属于该帖子".into()));
        }
        recipient_id = Some(parent_author_id);
    }

    let mut tx = pool.begin().await?;
    let comment_id: i32 = sqlx::query_scalar(
        r#"
        INSERT INTO public.comment (content, post_id, author_id, parent_id, likes, created_at, updated_at, is_deleted)
        VALUES ($1, $2, $3, $4, 0, NOW(), NOW(), FALSE)
        RETURNING id
        "#,
    )
    .bind(content)
    .bind(payload.post_id)
    .bind(user.id)
    .bind(payload.parent_id)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("UPDATE public.post SET comments_count = comments_count + 1 WHERE id = $1")
        .bind(payload.post_id)
        .execute(&mut *tx)
        .await?;

    if let Some(rec_id) = recipient_id
        && rec_id != user.id
    {
        let snippet: String = content.chars().take(300).collect();
        sqlx::query(
            r#"
            INSERT INTO public.notification (recipient_id, sender_id, type, post_id, comment_id, content, is_read, created_at)
            VALUES ($1, $2, 'REPLY'::public.notificationtype, $3, $4, $5, FALSE, NOW())
            "#,
        )
        .bind(rec_id)
        .bind(user.id)
        .bind(payload.post_id)
        .bind(comment_id)
        .bind(&snippet)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    state.feed_cache.invalidate_all();

    let created = sqlx::query_as::<_, CommentWithAuthor>(
        r#"
        SELECT c.id, c.content, c.post_id, c.author_id, c.parent_id, c.likes,
               c.created_at, c.updated_at, c.is_deleted,
               COALESCE(u.username, '匿名') AS author_name,
               u.avatar_url AS author_avatar,
               u.title AS author_title,
               COALESCE(u.is_superuser, FALSE) AS author_is_superuser
        FROM public.comment c
        LEFT JOIN public."user" u ON u.id = c.author_id
        WHERE c.id = $1
        "#,
    )
    .bind(comment_id)
    .fetch_one(pool)
    .await?;

    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
    get,
    path = "/api/v1/comments/post/{post_id}",
    tag = "comments",
    params(
        ("post_id" = i32, Path, description = "Post ID"),
        CommentPageQuery
    ),
    responses(
        (status = 200, description = "Comments for post with author info", body = Vec<CommentWithAuthor>),
        (status = 404, description = "Post not found")
    )
)]
pub async fn list_post_comments(
    State(state): State<AppState>,
    OptionalAuthUser(viewer): OptionalAuthUser,
    Path(post_id): Path<i32>,
    Query(query): Query<CommentPageQuery>,
) -> Result<Json<Vec<CommentWithAuthor>>, AppError> {
    if post_id <= 0 {
        return Err(AppError::BadRequest("Invalid post id".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let post_meta: Option<(bool, Option<i32>)> =
        sqlx::query_as("SELECT is_published, author_id FROM public.post WHERE id = $1")
            .bind(post_id)
            .fetch_optional(pool)
            .await?;
    let Some((is_published, author_id)) = post_meta else {
        return Err(AppError::NotFound("帖子不存在".into()));
    };
    if !is_published {
        let can_view = viewer
            .as_ref()
            .is_some_and(|u| u.is_superuser || author_id == Some(u.id));
        if !can_view {
            return Err(AppError::NotFound("帖子不存在".into()));
        }
    }

    let skip = query.skip.clamp(0, 100_000);
    let limit = query.limit.clamp(1, 200);

    let comments = sqlx::query_as::<_, CommentWithAuthor>(
        r#"
        SELECT c.id, c.content, c.post_id, c.author_id, c.parent_id, c.likes,
               c.created_at, c.updated_at, c.is_deleted,
               COALESCE(u.username, '匿名') AS author_name,
               u.avatar_url AS author_avatar,
               u.title AS author_title,
               COALESCE(u.is_superuser, FALSE) AS author_is_superuser
        FROM public.comment c
        LEFT JOIN public."user" u ON u.id = c.author_id
        WHERE c.post_id = $1 AND c.is_deleted = FALSE
        ORDER BY c.created_at ASC
        OFFSET $2 LIMIT $3
        "#,
    )
    .bind(post_id)
    .bind(skip)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(Json(comments))
}

#[utoipa::path(
    get,
    path = "/api/v1/comments/{comment_id}/replies",
    tag = "comments",
    params(
        ("comment_id" = i32, Path, description = "Parent comment ID"),
        CommentPageQuery
    ),
    responses(
        (status = 200, description = "Replies to a comment", body = Vec<CommentWithAuthor>)
    )
)]
pub async fn list_comment_replies(
    State(state): State<AppState>,
    Path(comment_id): Path<i32>,
    Query(query): Query<CommentPageQuery>,
) -> Result<Json<Vec<CommentWithAuthor>>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let skip = query.skip.clamp(0, 100_000);
    let limit = query.limit.clamp(1, 200);

    let replies = sqlx::query_as::<_, CommentWithAuthor>(
        r#"
        SELECT c.id, c.content, c.post_id, c.author_id, c.parent_id, c.likes,
               c.created_at, c.updated_at, c.is_deleted,
               COALESCE(u.username, '匿名') AS author_name,
               u.avatar_url AS author_avatar,
               u.title AS author_title,
               COALESCE(u.is_superuser, FALSE) AS author_is_superuser
        FROM public.comment c
        LEFT JOIN public."user" u ON u.id = c.author_id
        WHERE c.parent_id = $1 AND c.is_deleted = FALSE
        ORDER BY c.created_at ASC
        OFFSET $2 LIMIT $3
        "#,
    )
    .bind(comment_id)
    .bind(skip)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(Json(replies))
}

#[utoipa::path(
    put,
    path = "/api/v1/comments/{comment_id}",
    tag = "comments",
    params(("comment_id" = i32, Path, description = "Comment ID")),
    request_body = CommentUpdateRequest,
    responses(
        (status = 200, description = "Comment updated", body = CommentWithAuthor),
        (status = 403, description = "Forbidden")
    )
)]
pub async fn update_comment(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(comment_id): Path<i32>,
    Json(payload): Json<CommentUpdateRequest>,
) -> Result<Json<CommentWithAuthor>, AppError> {
    let content = payload.content.trim();
    if content.is_empty() || content.chars().count() > 2000 {
        return Err(AppError::BadRequest(
            "评论长度须在 1 到 2000 字符之间".into(),
        ));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let existing: Option<(i32, bool)> =
        sqlx::query_as("SELECT author_id, is_deleted FROM public.comment WHERE id = $1")
            .bind(comment_id)
            .fetch_optional(pool)
            .await?;
    let Some((author_id, is_deleted)) = existing else {
        return Err(AppError::NotFound("评论不存在".into()));
    };
    if author_id != user.id {
        return Err(AppError::Forbidden("无权修改他人的评论".into()));
    }
    if is_deleted {
        return Err(AppError::BadRequest("评论已删除，无法修改".into()));
    }

    sqlx::query("UPDATE public.comment SET content = $1, updated_at = NOW() WHERE id = $2")
        .bind(content)
        .bind(comment_id)
        .execute(pool)
        .await?;

    let updated = sqlx::query_as::<_, CommentWithAuthor>(
        r#"
        SELECT c.id, c.content, c.post_id, c.author_id, c.parent_id, c.likes,
               c.created_at, c.updated_at, c.is_deleted,
               COALESCE(u.username, '匿名') AS author_name,
               u.avatar_url AS author_avatar,
               u.title AS author_title,
               COALESCE(u.is_superuser, FALSE) AS author_is_superuser
        FROM public.comment c
        LEFT JOIN public."user" u ON u.id = c.author_id
        WHERE c.id = $1
        "#,
    )
    .bind(comment_id)
    .fetch_one(pool)
    .await?;

    Ok(Json(updated))
}

#[utoipa::path(
    delete,
    path = "/api/v1/comments/{comment_id}",
    tag = "comments",
    params(("comment_id" = i32, Path, description = "Comment ID")),
    responses(
        (status = 200, description = "Comment soft-deleted", body = MessageResponse),
        (status = 403, description = "Forbidden")
    )
)]
pub async fn delete_comment(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(comment_id): Path<i32>,
) -> Result<Json<MessageResponse>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let existing: Option<(i32, i32, bool)> =
        sqlx::query_as("SELECT author_id, post_id, is_deleted FROM public.comment WHERE id = $1")
            .bind(comment_id)
            .fetch_optional(pool)
            .await?;
    let Some((author_id, post_id, is_deleted)) = existing else {
        return Err(AppError::NotFound("评论不存在".into()));
    };
    if author_id != user.id && !user.is_superuser {
        return Err(AppError::Forbidden("无权删除他人的评论".into()));
    }

    if !is_deleted {
        let mut tx = pool.begin().await?;
        sqlx::query(
            "UPDATE public.comment SET is_deleted = TRUE, updated_at = NOW() WHERE id = $1",
        )
        .bind(comment_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE public.post SET comments_count = GREATEST(comments_count - 1, 0) WHERE id = $1",
        )
        .bind(post_id)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        state.feed_cache.invalidate_all();
    }

    Ok(Json(MessageResponse {
        message: "评论已删除".into(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/comments/{comment_id}/like",
    tag = "comments",
    params(("comment_id" = i32, Path, description = "Comment ID")),
    responses(
        (status = 200, description = "Toggled comment like", body = CommentLikeResponse)
    )
)]
pub async fn toggle_comment_like(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(comment_id): Path<i32>,
) -> Result<Json<CommentLikeResponse>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let meta: Option<(i32, i32, String, bool)> = sqlx::query_as(
        "SELECT author_id, post_id, content, is_deleted FROM public.comment WHERE id = $1",
    )
    .bind(comment_id)
    .fetch_optional(pool)
    .await?;

    let Some((author_id, post_id, content, is_deleted)) = meta else {
        return Err(AppError::NotFound("评论不存在".into()));
    };
    if is_deleted {
        return Err(AppError::NotFound("评论不存在".into()));
    }

    let mut tx = pool.begin().await?;
    let removed =
        sqlx::query("DELETE FROM public.comment_like WHERE comment_id = $1 AND user_id = $2")
            .bind(comment_id)
            .bind(user.id)
            .execute(&mut *tx)
            .await?
            .rows_affected();

    let (liked, likes): (bool, i32) = if removed > 0 {
        let count: i32 = sqlx::query_scalar(
            "UPDATE public.comment SET likes = GREATEST(likes - 1, 0) WHERE id = $1 RETURNING likes",
        )
        .bind(comment_id)
        .fetch_one(&mut *tx)
        .await?;
        (false, count)
    } else {
        sqlx::query(
            "INSERT INTO public.comment_like (comment_id, user_id, created_at) VALUES ($1, $2, NOW()) ON CONFLICT DO NOTHING",
        )
        .bind(comment_id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
        let count: i32 = sqlx::query_scalar(
            "UPDATE public.comment SET likes = likes + 1 WHERE id = $1 RETURNING likes",
        )
        .bind(comment_id)
        .fetch_one(&mut *tx)
        .await?;

        if author_id != user.id {
            let snippet: String = content.chars().take(300).collect();
            sqlx::query(
                r#"
                INSERT INTO public.notification (recipient_id, sender_id, type, post_id, comment_id, content, is_read, created_at)
                VALUES ($1, $2, 'LIKE'::public.notificationtype, $3, $4, $5, FALSE, NOW())
                "#,
            )
            .bind(author_id)
            .bind(user.id)
            .bind(post_id)
            .bind(comment_id)
            .bind(&snippet)
            .execute(&mut *tx)
            .await?;
        }
        (true, count)
    };

    tx.commit().await?;
    Ok(Json(CommentLikeResponse {
        success: true,
        likes,
        liked,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/comments/post/{post_id}/count",
    tag = "comments",
    params(("post_id" = i32, Path, description = "Post ID")),
    responses(
        (status = 200, description = "Total non-deleted comments on post", body = CommentCountResponse)
    )
)]
pub async fn get_comment_count(
    State(state): State<AppState>,
    Path(post_id): Path<i32>,
) -> Result<Json<CommentCountResponse>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM public.comment WHERE post_id = $1 AND is_deleted = FALSE",
    )
    .bind(post_id)
    .fetch_one(pool)
    .await?;

    Ok(Json(CommentCountResponse { post_id, count }))
}
