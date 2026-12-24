use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use axum_extra::extract::CookieJar;
use chrono::NaiveDateTime;
use sqlx::FromRow;

use crate::{error::AppError, security::decode_access_token, state::AppState};

#[derive(Debug, Clone, FromRow)]
pub struct UserRow {
    pub id: i32,
    pub email: String,
    pub username: String,
    #[sqlx(rename = "userSchool")]
    pub user_school: Option<String>,
    #[sqlx(rename = "userClass")]
    pub user_class: Option<String>,
    pub is_active: bool,
    pub is_superuser: bool,
    pub hashed_password: String,
    pub title: Option<String>,
    pub is_muted: bool,
    pub is_banned: bool,
    pub mute_count: i32,
    pub ban_count: i32,
    pub avatar_url: Option<String>,
    pub cover_url: Option<String>,
    pub bio: Option<String>,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

pub struct AuthUser(pub UserRow);

pub struct OptionalAuthUser(pub Option<UserRow>);

async fn resolve_user(parts: &Parts, state: &AppState) -> Result<Option<UserRow>, AppError> {
    let bearer = parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let jar = CookieJar::from_headers(&parts.headers);
    let cookie_token = jar
        .get(&state.config.access_cookie_name)
        .map(|c| c.value().trim())
        .filter(|s| !s.is_empty());

    let (token, from_cookie) = match (bearer, cookie_token) {
        (Some(t), _) => (t, false),
        (None, Some(t)) => (t, true),
        (None, None) => return Ok(None),
    };

    let claims = decode_access_token(&state.config, token, from_cookie)
        .map_err(|_| AppError::Unauthorized("Could not validate credentials".into()))?;

    let user_id: i32 = claims
        .sub
        .parse()
        .map_err(|_| AppError::Unauthorized("Could not validate credentials".into()))?;

    if let Some(sid) = claims.sid.as_deref().filter(|s| !s.is_empty()) {
        let valid = state
            .sessions
            .validate(sid, user_id)
            .await
            .map_err(|_| AppError::ServiceUnavailable("Session service unavailable".into()))?;
        if !valid {
            return Err(AppError::Unauthorized("Session expired or revoked".into()));
        }
    }

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let user = sqlx::query_as::<_, UserRow>(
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
    .ok_or_else(|| AppError::Unauthorized("User not found".into()))?;

    if !user.is_active {
        return Err(AppError::Unauthorized("Inactive user".into()));
    }
    if user.is_banned {
        return Err(AppError::Forbidden("Account is banned".into()));
    }

    Ok(Some(user))
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        match resolve_user(parts, state).await? {
            Some(user) => Ok(AuthUser(user)),
            None => Err(AppError::Unauthorized("Not authenticated".into())),
        }
    }
}

impl FromRequestParts<AppState> for OptionalAuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        match resolve_user(parts, state).await {
            Ok(opt) => Ok(OptionalAuthUser(opt)),
            Err(_) => Ok(OptionalAuthUser(None)),
        }
    }
}
