use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::{
    auth_extract::{AuthUser, UserRow},
    error::AppError,
    routes::users::UserPublic,
    state::AppState,
};

#[derive(Debug, Serialize, ToSchema)]
pub struct RelationActionResponse {
    pub success: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RelationStatus {
    pub is_following: bool,
    pub is_blocked: bool,
    pub is_muted: bool,
    pub is_followed_by: bool,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct UserRelationStats {
    pub follower_count: i64,
    pub following_count: i64,
    pub post_count: i64,
    pub views: i64,
    pub likes: i64,
    pub favorites: i64,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct RelationListQuery {
    #[serde(default)]
    pub skip: i64,
    #[serde(default = "default_rel_limit")]
    pub limit: i64,
}

fn default_rel_limit() -> i64 {
    100
}

#[utoipa::path(
    post,
    path = "/api/v1/users/{user_id}/follow",
    tag = "relations",
    params(("user_id" = i32, Path, description = "Target user ID")),
    responses(
        (status = 200, description = "Followed user", body = RelationActionResponse),
        (status = 403, description = "Blocked"),
        (status = 409, description = "Already following")
    )
)]
pub async fn follow_user(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(user_id): Path<i32>,
) -> Result<Json<RelationActionResponse>, AppError> {
    if user.id == user_id {
        return Err(AppError::BadRequest("不能关注自己".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let target_exists: Option<i32> =
        sqlx::query_scalar(r#"SELECT id FROM public."user" WHERE id = $1"#)
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    if target_exists.is_none() {
        return Err(AppError::NotFound("用户不存在".into()));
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
    .bind(user.id)
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    if blocked {
        return Err(AppError::Forbidden("存在拉黑关系，无法关注".into()));
    }

    let inserted = sqlx::query(
        r#"
        INSERT INTO public.user_relation (from_user_id, to_user_id, relation_type, created_at)
        VALUES ($1, $2, 'FOLLOW'::public.relationtype, NOW())
        ON CONFLICT (from_user_id, to_user_id, relation_type) DO NOTHING
        "#,
    )
    .bind(user.id)
    .bind(user_id)
    .execute(pool)
    .await?
    .rows_affected();

    if inserted == 0 {
        return Err(AppError::Conflict("已关注，无需重复操作".into()));
    }

    let notif_text = format!("{} 关注了你", user.username);
    let _ = sqlx::query(
        r#"
        INSERT INTO public.notification (recipient_id, sender_id, type, content, is_read, created_at)
        VALUES ($1, $2, 'FOLLOW'::public.notificationtype, $3, FALSE, NOW())
        "#,
    )
    .bind(user_id)
    .bind(user.id)
    .bind(&notif_text)
    .execute(pool)
    .await;

    Ok(Json(RelationActionResponse { success: true }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/{user_id}/follow",
    tag = "relations",
    params(("user_id" = i32, Path, description = "Target user ID")),
    responses(
        (status = 200, description = "Unfollowed user", body = RelationActionResponse),
        (status = 404, description = "Not following")
    )
)]
pub async fn unfollow_user(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(user_id): Path<i32>,
) -> Result<Json<RelationActionResponse>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let removed = sqlx::query(
        r#"
        DELETE FROM public.user_relation
        WHERE from_user_id = $1 AND to_user_id = $2 AND relation_type = 'FOLLOW'::public.relationtype
        "#,
    )
    .bind(user.id)
    .bind(user_id)
    .execute(pool)
    .await?
    .rows_affected();

    if removed == 0 {
        return Err(AppError::NotFound("关注关系不存在".into()));
    }
    Ok(Json(RelationActionResponse { success: true }))
}

#[utoipa::path(
    post,
    path = "/api/v1/users/{user_id}/block",
    tag = "relations",
    params(("user_id" = i32, Path, description = "Target user ID")),
    responses(
        (status = 200, description = "Blocked user", body = RelationActionResponse),
        (status = 409, description = "Already blocked")
    )
)]
pub async fn block_user(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(user_id): Path<i32>,
) -> Result<Json<RelationActionResponse>, AppError> {
    if user.id == user_id {
        return Err(AppError::BadRequest("不能拉黑自己".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let target_exists: Option<i32> =
        sqlx::query_scalar(r#"SELECT id FROM public."user" WHERE id = $1"#)
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    if target_exists.is_none() {
        return Err(AppError::NotFound("用户不存在".into()));
    }

    let mut tx = pool.begin().await?;
    sqlx::query(
        r#"
        DELETE FROM public.user_relation
        WHERE from_user_id = $1 AND to_user_id = $2 AND relation_type = 'FOLLOW'::public.relationtype
        "#,
    )
    .bind(user.id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    let inserted = sqlx::query(
        r#"
        INSERT INTO public.user_relation (from_user_id, to_user_id, relation_type, created_at)
        VALUES ($1, $2, 'BLOCK'::public.relationtype, NOW())
        ON CONFLICT (from_user_id, to_user_id, relation_type) DO NOTHING
        "#,
    )
    .bind(user.id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();

    if inserted == 0 {
        return Err(AppError::Conflict("已拉黑，无需重复操作".into()));
    }
    tx.commit().await?;

    Ok(Json(RelationActionResponse { success: true }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/{user_id}/block",
    tag = "relations",
    params(("user_id" = i32, Path, description = "Target user ID")),
    responses(
        (status = 200, description = "Unblocked user", body = RelationActionResponse),
        (status = 404, description = "Not blocked")
    )
)]
pub async fn unblock_user(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(user_id): Path<i32>,
) -> Result<Json<RelationActionResponse>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let removed = sqlx::query(
        r#"
        DELETE FROM public.user_relation
        WHERE from_user_id = $1 AND to_user_id = $2 AND relation_type = 'BLOCK'::public.relationtype
        "#,
    )
    .bind(user.id)
    .bind(user_id)
    .execute(pool)
    .await?
    .rows_affected();

    if removed == 0 {
        return Err(AppError::NotFound("拉黑关系不存在".into()));
    }
    Ok(Json(RelationActionResponse { success: true }))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/{user_id}/followers",
    tag = "relations",
    params(("user_id" = i32, Path, description = "User ID"), RelationListQuery),
    responses((status = 200, description = "Followers list", body = Vec<UserPublic>))
)]
pub async fn get_followers(
    State(state): State<AppState>,
    Path(user_id): Path<i32>,
    Query(query): Query<RelationListQuery>,
) -> Result<Json<Vec<UserPublic>>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let rows = sqlx::query_as::<_, UserRow>(
        r#"
        SELECT u.id, u.email, u.username, u."userSchool", u."userClass",
               u.is_active, u.is_superuser, u.hashed_password, u.title,
               u.is_muted, u.is_banned, u.mute_count, u.ban_count,
               u.avatar_url, u.cover_url, u.bio, u.created_at, u.updated_at
        FROM public.user_relation r
        JOIN public."user" u ON u.id = r.from_user_id
        WHERE r.to_user_id = $1 AND r.relation_type = 'FOLLOW'::public.relationtype
        ORDER BY r.created_at DESC
        OFFSET $2 LIMIT $3
        "#,
    )
    .bind(user_id)
    .bind(query.skip.clamp(0, 100_000))
    .bind(query.limit.clamp(1, 200))
    .fetch_all(pool)
    .await?;

    Ok(Json(rows.into_iter().map(UserPublic::from).collect()))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/{user_id}/following",
    tag = "relations",
    params(("user_id" = i32, Path, description = "User ID"), RelationListQuery),
    responses((status = 200, description = "Following list", body = Vec<UserPublic>))
)]
pub async fn get_following(
    State(state): State<AppState>,
    Path(user_id): Path<i32>,
    Query(query): Query<RelationListQuery>,
) -> Result<Json<Vec<UserPublic>>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let rows = sqlx::query_as::<_, UserRow>(
        r#"
        SELECT u.id, u.email, u.username, u."userSchool", u."userClass",
               u.is_active, u.is_superuser, u.hashed_password, u.title,
               u.is_muted, u.is_banned, u.mute_count, u.ban_count,
               u.avatar_url, u.cover_url, u.bio, u.created_at, u.updated_at
        FROM public.user_relation r
        JOIN public."user" u ON u.id = r.to_user_id
        WHERE r.from_user_id = $1 AND r.relation_type = 'FOLLOW'::public.relationtype
        ORDER BY r.created_at DESC
        OFFSET $2 LIMIT $3
        "#,
    )
    .bind(user_id)
    .bind(query.skip.clamp(0, 100_000))
    .bind(query.limit.clamp(1, 200))
    .fetch_all(pool)
    .await?;

    Ok(Json(rows.into_iter().map(UserPublic::from).collect()))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/me/blocked",
    tag = "relations",
    responses((status = 200, description = "Current user's blocked users", body = Vec<UserPublic>))
)]
pub async fn get_my_blocked(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<Vec<UserPublic>>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let rows = sqlx::query_as::<_, UserRow>(
        r#"
        SELECT u.id, u.email, u.username, u."userSchool", u."userClass",
               u.is_active, u.is_superuser, u.hashed_password, u.title,
               u.is_muted, u.is_banned, u.mute_count, u.ban_count,
               u.avatar_url, u.cover_url, u.bio, u.created_at, u.updated_at
        FROM public.user_relation r
        JOIN public."user" u ON u.id = r.to_user_id
        WHERE r.from_user_id = $1 AND r.relation_type = 'BLOCK'::public.relationtype
        ORDER BY r.created_at DESC
        "#,
    )
    .bind(user.id)
    .fetch_all(pool)
    .await?;

    Ok(Json(rows.into_iter().map(UserPublic::from).collect()))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/{user_id}/relation",
    tag = "relations",
    params(("user_id" = i32, Path, description = "Target user ID")),
    responses((status = 200, description = "Relation flags with target user", body = RelationStatus))
)]
pub async fn get_relation_status(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(user_id): Path<i32>,
) -> Result<Json<RelationStatus>, AppError> {
    if user.id == user_id {
        return Err(AppError::BadRequest("不能查询与自己的关系".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let (is_following, is_blocked, is_muted, is_followed_by): (bool, bool, bool, bool) =
        sqlx::query_as(
            r#"
            SELECT
                EXISTS(SELECT 1 FROM public.user_relation WHERE from_user_id = $1 AND to_user_id = $2 AND relation_type = 'FOLLOW'::public.relationtype),
                EXISTS(SELECT 1 FROM public.user_relation WHERE from_user_id = $1 AND to_user_id = $2 AND relation_type = 'BLOCK'::public.relationtype),
                EXISTS(SELECT 1 FROM public.user_relation WHERE from_user_id = $1 AND to_user_id = $2 AND relation_type = 'MUTE'::public.relationtype),
                EXISTS(SELECT 1 FROM public.user_relation WHERE from_user_id = $2 AND to_user_id = $1 AND relation_type = 'FOLLOW'::public.relationtype)
            "#,
        )
        .bind(user.id)
        .bind(user_id)
        .fetch_one(pool)
        .await?;

    Ok(Json(RelationStatus {
        is_following,
        is_blocked,
        is_muted,
        is_followed_by,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/{user_id}/stats",
    tag = "relations",
    params(("user_id" = i32, Path, description = "User ID")),
    responses((status = 200, description = "Follow counts and totals for all published posts", body = UserRelationStats))
)]
pub async fn get_user_stats(
    State(state): State<AppState>,
    Path(user_id): Path<i32>,
) -> Result<Json<UserRelationStats>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let stats = sqlx::query_as::<_, UserRelationStats>(
        r#"
        SELECT
            (SELECT COUNT(*) FROM public.user_relation WHERE to_user_id = $1 AND relation_type = 'FOLLOW'::public.relationtype) AS follower_count,
            (SELECT COUNT(*) FROM public.user_relation WHERE from_user_id = $1 AND relation_type = 'FOLLOW'::public.relationtype) AS following_count,
            COUNT(*) AS post_count, COALESCE(SUM(views), 0) AS views,
            COALESCE(SUM(likes_count), 0) AS likes, COALESCE(SUM(favorites_count), 0) AS favorites
        FROM public.post WHERE author_id = $1 AND is_published = TRUE
        "#,
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;

    Ok(Json(stats))
}
