use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use crate::{
    auth_extract::{AuthUser, UserRow},
    error::AppError,
    routes::{auth::MessageResponse, users::UserMe},
    security::{constant_time_eq, verify_password},
    state::AppState,
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct ActivateAdminRequest {
    pub secret_key: String,
    pub current_password: String,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct AdminUserListQuery {
    #[serde(default)]
    pub skip: i64,
    #[serde(default = "default_admin_limit")]
    pub limit: i64,
    pub q: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetTitleRequest {
    pub title: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetRoleRequest {
    pub is_superuser: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ModerationReasonRequest {
    pub reason: Option<String>,
}

fn default_admin_limit() -> i64 {
    50
}

pub(super) fn ensure_superuser(user: &UserRow) -> Result<(), AppError> {
    if !user.is_superuser {
        return Err(AppError::Forbidden("需要管理员权限".into()));
    }
    Ok(())
}

async fn load_user(pool: &sqlx::PgPool, user_id: i32) -> Result<UserRow, AppError> {
    sqlx::query_as::<_, UserRow>(
        r#"
        SELECT id, email, username, "userSchool", "userClass",
               is_active, is_superuser, hashed_password, title,
               is_muted, is_banned, mute_count, ban_count,
               avatar_url, cover_url, bio, created_at, updated_at
        FROM public."user"
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("用户不存在".into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/activate",
    tag = "admin",
    request_body = ActivateAdminRequest,
    responses(
        (status = 200, description = "Admin role activated", body = UserMe),
        (status = 403, description = "Invalid activation credentials")
    )
)]
pub async fn activate_admin(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(payload): Json<ActivateAdminRequest>,
) -> Result<Json<UserMe>, AppError> {
    let valid_pass = payload.current_password.len() <= 128
        && verify_password(&payload.current_password, &user.hashed_password);
    let valid_secret = payload.secret_key.len() <= 256
        && constant_time_eq(&payload.secret_key, &state.config.admin_secret_key);

    if !valid_pass || !valid_secret {
        tracing::warn!(user_id = user.id, "admin activation rejected");
        return Err(AppError::Forbidden("Invalid activation credentials".into()));
    }

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let updated = sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE public."user"
        SET is_superuser = TRUE, updated_at = NOW()
        WHERE id = $1
        RETURNING id, email, username, "userSchool", "userClass",
                  is_active, is_superuser, hashed_password, title,
                  is_muted, is_banned, mute_count, ban_count,
                  avatar_url, cover_url, bio, created_at, updated_at
        "#,
    )
    .bind(user.id)
    .fetch_one(pool)
    .await?;

    Ok(Json(UserMe::from(updated)))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/users",
    tag = "admin",
    params(AdminUserListQuery),
    responses((status = 200, description = "Admin user directory", body = Vec<UserMe>))
)]
pub async fn list_users(
    State(state): State<AppState>,
    AuthUser(admin): AuthUser,
    Query(query): Query<AdminUserListQuery>,
) -> Result<Json<Vec<UserMe>>, AppError> {
    ensure_superuser(&admin)?;
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let pattern = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{s}%"));

    let rows = sqlx::query_as::<_, UserRow>(
        r#"
        SELECT id, email, username, "userSchool", "userClass",
               is_active, is_superuser, hashed_password, title,
               is_muted, is_banned, mute_count, ban_count,
               avatar_url, cover_url, bio, created_at, updated_at
        FROM public."user"
        WHERE ($1::text IS NULL OR username ILIKE $1 OR email ILIKE $1)
        ORDER BY id ASC
        OFFSET $2 LIMIT $3
        "#,
    )
    .bind(pattern.as_deref())
    .bind(query.skip.clamp(0, 100_000))
    .bind(query.limit.clamp(1, 200))
    .fetch_all(pool)
    .await?;

    Ok(Json(rows.into_iter().map(UserMe::from).collect()))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/users/{user_id}",
    tag = "admin",
    params(("user_id" = i32, Path, description = "Target user ID")),
    responses((status = 200, description = "Full user record", body = UserMe))
)]
pub async fn get_user(
    State(state): State<AppState>,
    AuthUser(admin): AuthUser,
    Path(user_id): Path<i32>,
) -> Result<Json<UserMe>, AppError> {
    ensure_superuser(&admin)?;
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;
    Ok(Json(UserMe::from(load_user(pool, user_id).await?)))
}

#[utoipa::path(
    put,
    path = "/api/v1/admin/users/{user_id}/title",
    tag = "admin",
    params(("user_id" = i32, Path, description = "Target user ID")),
    request_body = SetTitleRequest,
    responses((status = 200, description = "Updated user title", body = UserMe))
)]
pub async fn set_user_title(
    State(state): State<AppState>,
    AuthUser(admin): AuthUser,
    Path(user_id): Path<i32>,
    Json(payload): Json<SetTitleRequest>,
) -> Result<Json<UserMe>, AppError> {
    ensure_superuser(&admin)?;
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let target = load_user(pool, user_id).await?;
    if target.is_superuser && target.id != admin.id {
        return Err(AppError::Forbidden("不能修改其他管理员的头衔".into()));
    }

    let title = payload
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(40).collect::<String>());

    let updated = sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE public."user"
        SET title = $1, updated_at = NOW()
        WHERE id = $2
        RETURNING id, email, username, "userSchool", "userClass",
                  is_active, is_superuser, hashed_password, title,
                  is_muted, is_banned, mute_count, ban_count,
                  avatar_url, cover_url, bio, created_at, updated_at
        "#,
    )
    .bind(title.as_deref())
    .bind(user_id)
    .fetch_one(pool)
    .await?;

    Ok(Json(UserMe::from(updated)))
}

#[utoipa::path(
    put,
    path = "/api/v1/admin/users/{user_id}/role",
    tag = "admin",
    params(("user_id" = i32, Path, description = "Target user ID")),
    request_body = SetRoleRequest,
    responses((status = 200, description = "Updated user role", body = UserMe))
)]
pub async fn set_user_role(
    State(state): State<AppState>,
    AuthUser(admin): AuthUser,
    Path(user_id): Path<i32>,
    Json(payload): Json<SetRoleRequest>,
) -> Result<Json<UserMe>, AppError> {
    ensure_superuser(&admin)?;
    if user_id == admin.id {
        return Err(AppError::BadRequest("不能修改自己的权限".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let target = load_user(pool, user_id).await?;
    if target.is_superuser {
        return Err(AppError::Forbidden("不能修改其他管理员的权限".into()));
    }

    let updated = sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE public."user"
        SET is_superuser = $1, updated_at = NOW()
        WHERE id = $2
        RETURNING id, email, username, "userSchool", "userClass",
                  is_active, is_superuser, hashed_password, title,
                  is_muted, is_banned, mute_count, ban_count,
                  avatar_url, cover_url, bio, created_at, updated_at
        "#,
    )
    .bind(payload.is_superuser)
    .bind(user_id)
    .fetch_one(pool)
    .await?;

    Ok(Json(UserMe::from(updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/users/{user_id}/mute",
    tag = "admin",
    params(("user_id" = i32, Path, description = "Target user ID")),
    request_body = ModerationReasonRequest,
    responses((status = 200, description = "User muted", body = UserMe))
)]
pub async fn mute_user(
    State(state): State<AppState>,
    AuthUser(admin): AuthUser,
    Path(user_id): Path<i32>,
    Json(_payload): Json<ModerationReasonRequest>,
) -> Result<Json<UserMe>, AppError> {
    ensure_superuser(&admin)?;
    if user_id == admin.id {
        return Err(AppError::BadRequest("不能禁言自己".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let target = load_user(pool, user_id).await?;
    if target.is_superuser {
        return Err(AppError::Forbidden("无法禁言管理员".into()));
    }

    let updated = sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE public."user"
        SET is_muted = TRUE, mute_count = mute_count + 1, updated_at = NOW()
        WHERE id = $1
        RETURNING id, email, username, "userSchool", "userClass",
                  is_active, is_superuser, hashed_password, title,
                  is_muted, is_banned, mute_count, ban_count,
                  avatar_url, cover_url, bio, created_at, updated_at
        "#,
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;

    Ok(Json(UserMe::from(updated)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/users/{user_id}/mute",
    tag = "admin",
    params(("user_id" = i32, Path, description = "Target user ID")),
    responses((status = 200, description = "User unmuted", body = UserMe))
)]
pub async fn unmute_user(
    State(state): State<AppState>,
    AuthUser(admin): AuthUser,
    Path(user_id): Path<i32>,
) -> Result<Json<UserMe>, AppError> {
    ensure_superuser(&admin)?;
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let updated = sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE public."user"
        SET is_muted = FALSE, updated_at = NOW()
        WHERE id = $1
        RETURNING id, email, username, "userSchool", "userClass",
                  is_active, is_superuser, hashed_password, title,
                  is_muted, is_banned, mute_count, ban_count,
                  avatar_url, cover_url, bio, created_at, updated_at
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("用户不存在".into()))?;

    Ok(Json(UserMe::from(updated)))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/users/{user_id}/ban",
    tag = "admin",
    params(("user_id" = i32, Path, description = "Target user ID")),
    request_body = ModerationReasonRequest,
    responses((status = 200, description = "User banned & all sessions revoked", body = UserMe))
)]
pub async fn ban_user(
    State(state): State<AppState>,
    AuthUser(admin): AuthUser,
    Path(user_id): Path<i32>,
    Json(_payload): Json<ModerationReasonRequest>,
) -> Result<Json<UserMe>, AppError> {
    ensure_superuser(&admin)?;
    if user_id == admin.id {
        return Err(AppError::BadRequest("不能封禁自己".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let target = load_user(pool, user_id).await?;
    if target.is_superuser {
        return Err(AppError::Forbidden("无法封禁管理员".into()));
    }

    let updated = sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE public."user"
        SET is_banned = TRUE, ban_count = ban_count + 1, updated_at = NOW()
        WHERE id = $1
        RETURNING id, email, username, "userSchool", "userClass",
                  is_active, is_superuser, hashed_password, title,
                  is_muted, is_banned, mute_count, ban_count,
                  avatar_url, cover_url, bio, created_at, updated_at
        "#,
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;

    let _ = state.sessions.revoke_all(user_id).await;
    Ok(Json(UserMe::from(updated)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/users/{user_id}/ban",
    tag = "admin",
    params(("user_id" = i32, Path, description = "Target user ID")),
    responses((status = 200, description = "User unbanned", body = UserMe))
)]
pub async fn unban_user(
    State(state): State<AppState>,
    AuthUser(admin): AuthUser,
    Path(user_id): Path<i32>,
) -> Result<Json<UserMe>, AppError> {
    ensure_superuser(&admin)?;
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let updated = sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE public."user"
        SET is_banned = FALSE, updated_at = NOW()
        WHERE id = $1
        RETURNING id, email, username, "userSchool", "userClass",
                  is_active, is_superuser, hashed_password, title,
                  is_muted, is_banned, mute_count, ban_count,
                  avatar_url, cover_url, bio, created_at, updated_at
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("用户不存在".into()))?;

    Ok(Json(UserMe::from(updated)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/users/{user_id}",
    tag = "admin",
    params(("user_id" = i32, Path, description = "Target user ID")),
    responses((status = 200, description = "User deleted & sessions revoked", body = MessageResponse))
)]
pub async fn delete_user(
    State(state): State<AppState>,
    AuthUser(admin): AuthUser,
    Path(user_id): Path<i32>,
) -> Result<Json<MessageResponse>, AppError> {
    ensure_superuser(&admin)?;
    if user_id == admin.id {
        return Err(AppError::BadRequest("不能删除自己".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let target = load_user(pool, user_id).await?;
    if target.is_superuser {
        return Err(AppError::Forbidden("无法删除管理员".into()));
    }

    sqlx::query(r#"DELETE FROM public."user" WHERE id = $1"#)
        .bind(user_id)
        .execute(pool)
        .await?;

    let _ = state.sessions.revoke_all(user_id).await;
    Ok(Json(MessageResponse {
        message: "用户已删除".into(),
    }))
}
