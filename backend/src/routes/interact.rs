use axum::{
    Json,
    extract::{Path, State},
};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{auth_extract::AuthUser, error::AppError, state::AppState};

#[derive(Debug, Serialize, ToSchema)]
pub struct LikeToggleResponse {
    pub liked: bool,
    pub likes: i32,
    pub post_id: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FavoriteToggleResponse {
    pub favorited: bool,
    pub favorites: i32,
    pub post_id: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PostInteractionStatus {
    pub liked: bool,
    pub favorited: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MyInteractionStatus {
    pub liked_ids: Vec<i32>,
    pub favorited_ids: Vec<i32>,
}

#[utoipa::path(
    post,
    path = "/api/v1/interact/posts/{post_id}/like",
    tag = "interact",
    params(("post_id" = i32, Path, description = "Post ID")),
    responses(
        (status = 200, description = "Toggled post like", body = LikeToggleResponse),
        (status = 404, description = "Post not found")
    )
)]
pub async fn toggle_like(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(post_id): Path<i32>,
) -> Result<Json<LikeToggleResponse>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let post_meta: Option<(bool, Option<i32>, String, Option<String>)> = sqlx::query_as(
        "SELECT is_published, author_id, title, summary FROM public.post WHERE id = $1",
    )
    .bind(post_id)
    .fetch_optional(pool)
    .await?;

    let Some((is_published, author_id, title, summary)) = post_meta else {
        return Err(AppError::NotFound("Post not found".into()));
    };
    if !is_published {
        return Err(AppError::NotFound("Post not found".into()));
    }

    let mut tx = pool.begin().await?;
    let removed = sqlx::query(
        "DELETE FROM public.interaction WHERE post_id = $1 AND user_id = $2 AND type = 'LIKE'::public.interactiontype",
    )
    .bind(post_id)
    .bind(user.id)
    .execute(&mut *tx)
    .await?
    .rows_affected();

    let (liked, likes): (bool, i32) = if removed > 0 {
        let cnt: i32 = sqlx::query_scalar(
            "UPDATE public.post SET likes_count = GREATEST(likes_count - 1, 0) WHERE id = $1 RETURNING likes_count",
        )
        .bind(post_id)
        .fetch_one(&mut *tx)
        .await?;
        (false, cnt)
    } else {
        sqlx::query(
            "INSERT INTO public.interaction (type, user_id, post_id, created_at) VALUES ('LIKE'::public.interactiontype, $1, $2, NOW())",
        )
        .bind(user.id)
        .bind(post_id)
        .execute(&mut *tx)
        .await?;
        let cnt: i32 = sqlx::query_scalar(
            "UPDATE public.post SET likes_count = likes_count + 1 WHERE id = $1 RETURNING likes_count",
        )
        .bind(post_id)
        .fetch_one(&mut *tx)
        .await?;

        if let Some(rec_id) = author_id
            && rec_id != user.id
        {
            let snippet: String = summary
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&title)
                .chars()
                .take(300)
                .collect();
            sqlx::query(
                r#"
                INSERT INTO public.notification (recipient_id, sender_id, type, post_id, content, is_read, created_at)
                VALUES ($1, $2, 'LIKE'::public.notificationtype, $3, $4, FALSE, NOW())
                "#,
            )
            .bind(rec_id)
            .bind(user.id)
            .bind(post_id)
            .bind(&snippet)
            .execute(&mut *tx)
            .await?;
        }
        (true, cnt)
    };

    tx.commit().await?;
    state.feed_cache.invalidate_all();

    Ok(Json(LikeToggleResponse {
        liked,
        likes,
        post_id,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/interact/posts/{post_id}/favorite",
    tag = "interact",
    params(("post_id" = i32, Path, description = "Post ID")),
    responses(
        (status = 200, description = "Toggled post favorite", body = FavoriteToggleResponse),
        (status = 404, description = "Post not found")
    )
)]
pub async fn toggle_favorite(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(post_id): Path<i32>,
) -> Result<Json<FavoriteToggleResponse>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let is_published: Option<bool> =
        sqlx::query_scalar("SELECT is_published FROM public.post WHERE id = $1")
            .bind(post_id)
            .fetch_optional(pool)
            .await?;
    if is_published != Some(true) {
        return Err(AppError::NotFound("Post not found".into()));
    }

    let mut tx = pool.begin().await?;
    let removed = sqlx::query(
        "DELETE FROM public.interaction WHERE post_id = $1 AND user_id = $2 AND type = 'FAVORITE'::public.interactiontype",
    )
    .bind(post_id)
    .bind(user.id)
    .execute(&mut *tx)
    .await?
    .rows_affected();

    let (favorited, favorites): (bool, i32) = if removed > 0 {
        let cnt: i32 = sqlx::query_scalar(
            "UPDATE public.post SET favorites_count = GREATEST(favorites_count - 1, 0) WHERE id = $1 RETURNING favorites_count",
        )
        .bind(post_id)
        .fetch_one(&mut *tx)
        .await?;
        (false, cnt)
    } else {
        sqlx::query(
            "INSERT INTO public.interaction (type, user_id, post_id, created_at) VALUES ('FAVORITE'::public.interactiontype, $1, $2, NOW())",
        )
        .bind(user.id)
        .bind(post_id)
        .execute(&mut *tx)
        .await?;
        let cnt: i32 = sqlx::query_scalar(
            "UPDATE public.post SET favorites_count = favorites_count + 1 WHERE id = $1 RETURNING favorites_count",
        )
        .bind(post_id)
        .fetch_one(&mut *tx)
        .await?;
        (true, cnt)
    };

    tx.commit().await?;
    state.feed_cache.invalidate_all();

    Ok(Json(FavoriteToggleResponse {
        favorited,
        favorites,
        post_id,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/interact/posts/{post_id}/me",
    tag = "interact",
    params(("post_id" = i32, Path, description = "Post ID")),
    responses(
        (status = 200, description = "Current user interaction state on post", body = PostInteractionStatus)
    )
)]
pub async fn get_my_post_status(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(post_id): Path<i32>,
) -> Result<Json<PostInteractionStatus>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let (liked, favorited): (bool, bool) = sqlx::query_as(
        r#"
        SELECT
            EXISTS(
                SELECT 1 FROM public.interaction
                WHERE post_id = $1 AND user_id = $2 AND type = 'LIKE'::public.interactiontype
            ),
            EXISTS(
                SELECT 1 FROM public.interaction
                WHERE post_id = $1 AND user_id = $2 AND type = 'FAVORITE'::public.interactiontype
            )
        "#,
    )
    .bind(post_id)
    .bind(user.id)
    .fetch_one(pool)
    .await?;

    Ok(Json(PostInteractionStatus { liked, favorited }))
}

#[utoipa::path(
    get,
    path = "/api/v1/interact/me/status",
    tag = "interact",
    responses(
        (status = 200, description = "All liked and favorited post IDs for current user", body = MyInteractionStatus)
    )
)]
pub async fn get_my_status(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<MyInteractionStatus>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let (liked_ids, favorited_ids) = tokio::try_join!(
        sqlx::query_scalar::<_, i32>(
            "SELECT DISTINCT post_id FROM public.interaction WHERE user_id = $1 AND type = 'LIKE'::public.interactiontype AND post_id IS NOT NULL",
        )
        .bind(user.id)
        .fetch_all(pool),
        sqlx::query_scalar::<_, i32>(
            "SELECT DISTINCT post_id FROM public.interaction WHERE user_id = $1 AND type = 'FAVORITE'::public.interactiontype AND post_id IS NOT NULL",
        )
        .bind(user.id)
        .fetch_all(pool),
    )?;

    Ok(Json(MyInteractionStatus {
        liked_ids,
        favorited_ids,
    }))
}
