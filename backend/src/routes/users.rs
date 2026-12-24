use axum::{
    Json,
    extract::{Path, State},
};
use chrono::NaiveDateTime;
use serde::{Deserialize, Deserializer, Serialize};
use utoipa::ToSchema;

use crate::{
    auth_extract::{AuthUser, UserRow},
    config::AppConfig,
    error::AppError,
    markdown::render_safe_html,
    state::AppState,
};

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UserMe {
    pub id: i32,
    pub email: String,
    pub username: String,
    #[serde(rename = "userSchool")]
    pub user_school: Option<String>,
    #[serde(rename = "userClass")]
    pub user_class: Option<String>,
    pub is_active: bool,
    pub is_superuser: bool,
    pub title: Option<String>,
    pub is_muted: bool,
    pub is_banned: bool,
    pub mute_count: i32,
    pub ban_count: i32,
    pub avatar_url: Option<String>,
    pub cover_url: Option<String>,
    pub bio: Option<String>,
    pub bio_html: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UserPublic {
    pub id: i32,
    pub username: String,
    #[serde(rename = "userSchool")]
    pub user_school: Option<String>,
    #[serde(rename = "userClass")]
    pub user_class: Option<String>,
    pub is_superuser: bool,
    pub title: Option<String>,
    pub avatar_url: Option<String>,
    pub cover_url: Option<String>,
    pub bio: Option<String>,
    pub bio_html: String,
    pub created_at: NaiveDateTime,
}

impl From<UserRow> for UserMe {
    fn from(u: UserRow) -> Self {
        let bio_html = u
            .bio
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(render_safe_html)
            .unwrap_or_default();
        Self {
            id: u.id,
            email: u.email,
            username: u.username,
            user_school: u.user_school,
            user_class: u.user_class,
            is_active: u.is_active,
            is_superuser: u.is_superuser,
            title: u.title,
            is_muted: u.is_muted,
            is_banned: u.is_banned,
            mute_count: u.mute_count,
            ban_count: u.ban_count,
            avatar_url: u.avatar_url,
            cover_url: u.cover_url,
            bio: u.bio,
            bio_html,
            created_at: u.created_at,
            updated_at: u.updated_at,
        }
    }
}

impl From<UserRow> for UserPublic {
    fn from(u: UserRow) -> Self {
        let bio_html = u
            .bio
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(render_safe_html)
            .unwrap_or_default();
        Self {
            id: u.id,
            username: u.username,
            user_school: u.user_school,
            user_class: u.user_class,
            is_superuser: u.is_superuser,
            title: u.title,
            avatar_url: u.avatar_url,
            cover_url: u.cover_url,
            bio: u.bio,
            bio_html,
            created_at: u.created_at,
        }
    }
}

fn deserialize_nullable<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Some(Option::deserialize(deserializer)?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ProfileUpdateRequest {
    pub username: Option<String>,
    #[serde(
        default,
        rename = "userSchool",
        deserialize_with = "deserialize_nullable"
    )]
    #[schema(value_type = Option<String>)]
    pub user_school: Option<Option<String>>,
    #[serde(
        default,
        rename = "userClass",
        deserialize_with = "deserialize_nullable"
    )]
    #[schema(value_type = Option<String>)]
    pub user_class: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_nullable")]
    #[schema(value_type = Option<String>)]
    pub bio: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_nullable")]
    #[schema(value_type = Option<String>)]
    pub avatar_url: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_nullable")]
    #[schema(value_type = Option<String>)]
    pub cover_url: Option<Option<String>>,
}

fn check_no_control_chars(value: &str, max_len: usize) -> Result<(), AppError> {
    if value.chars().count() > max_len {
        return Err(AppError::Unprocessable(format!(
            "Field exceeds maximum length of {max_len}"
        )));
    }
    if value
        .chars()
        .any(|c| c == '\0' || ((c as u32) < 32 && !matches!(c, '\t' | '\n' | '\r')))
    {
        return Err(AppError::Unprocessable(
            "Control characters are not allowed".into(),
        ));
    }
    Ok(())
}

fn is_valid_local_upload_path(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/static/uploads/") else {
        return false;
    };
    let Some((stem, ext)) = rest.split_once('.') else {
        return false;
    };
    stem.len() == 32
        && stem.bytes().all(|b| b.is_ascii_hexdigit())
        && matches!(
            ext.to_ascii_lowercase().as_str(),
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "mp3" | "wav" | "mp4"
        )
}

fn validate_media_url(config: &AppConfig, raw: &str) -> Result<(), AppError> {
    if raw.is_empty() {
        return Ok(());
    }
    if raw.len() > 500 || raw.contains('\0') {
        return Err(AppError::Unprocessable("Invalid media URL".into()));
    }
    if is_valid_local_upload_path(raw) {
        return Ok(());
    }

    let parsed = reqwest::Url::parse(raw)
        .map_err(|_| AppError::Unprocessable("Invalid media URL".into()))?;
    let scheme = parsed.scheme();
    if scheme != "https" && (config.is_production() || scheme != "http") {
        return Err(AppError::Unprocessable("Media URL must use HTTPS".into()));
    }

    let host = parsed.host_str().unwrap_or_default();
    let mut allowed = vec![
        "api.lnssy-cykj.online".to_string(),
        "www.lnssy-cykj.online".to_string(),
        "lnssy-cykj.online".to_string(),
    ];
    if let Ok(u) = reqwest::Url::parse(&config.qiniu_domain)
        && let Some(h) = u.host_str()
    {
        allowed.push(h.to_string());
    }
    if let Ok(u) = reqwest::Url::parse(&config.r2_public_domain)
        && let Some(h) = u.host_str()
    {
        allowed.push(h.to_string());
    }
    if !config.is_production() {
        allowed.extend(["localhost".into(), "127.0.0.1".into(), "testserver".into()]);
    }

    if !allowed.iter().any(|h| h.eq_ignore_ascii_case(host)) {
        return Err(AppError::Unprocessable(
            "Media URL host is not allowed".into(),
        ));
    }

    if matches!(
        host.to_ascii_lowercase().as_str(),
        "api.lnssy-cykj.online" | "www.lnssy-cykj.online" | "lnssy-cykj.online"
    ) && !is_valid_local_upload_path(parsed.path())
    {
        return Err(AppError::Unprocessable("Invalid local media path".into()));
    }
    Ok(())
}

#[utoipa::path(
    get,
    path = "/api/v1/users/me",
    tag = "users",
    responses(
        (status = 200, description = "Current authenticated user", body = UserMe),
        (status = 401, description = "Not authenticated")
    )
)]
pub async fn get_me(AuthUser(user): AuthUser) -> Json<UserMe> {
    Json(UserMe::from(user))
}

#[utoipa::path(
    patch,
    path = "/api/v1/users/me",
    tag = "users",
    request_body = ProfileUpdateRequest,
    responses(
        (status = 200, description = "Updated current user profile", body = UserMe),
        (status = 409, description = "Username already exists"),
        (status = 422, description = "Validation error")
    )
)]
pub async fn update_me(
    State(state): State<AppState>,
    AuthUser(mut user): AuthUser,
    Json(payload): Json<ProfileUpdateRequest>,
) -> Result<Json<UserMe>, AppError> {
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    if let Some(raw_username) = payload.username {
        let trimmed = raw_username.trim().to_string();
        if trimmed.is_empty() {
            return Err(AppError::Unprocessable("Username cannot be empty".into()));
        }
        check_no_control_chars(&trimmed, 50)?;
        let dup: Option<i32> =
            sqlx::query_scalar(r#"SELECT id FROM public."user" WHERE username = $1 AND id <> $2"#)
                .bind(&trimmed)
                .bind(user.id)
                .fetch_optional(pool)
                .await?;
        if dup.is_some() {
            return Err(AppError::Conflict("Username already exists".into()));
        }
        user.username = trimmed;
    }

    if let Some(opt) = payload.user_school {
        user.user_school = match opt {
            Some(v) if !v.is_empty() => {
                check_no_control_chars(&v, 200)?;
                Some(v)
            }
            _ => None,
        };
    }

    if let Some(opt) = payload.user_class {
        user.user_class = match opt {
            Some(v) if !v.is_empty() => {
                check_no_control_chars(&v, 100)?;
                Some(v)
            }
            _ => None,
        };
    }

    if let Some(opt) = payload.bio {
        user.bio = match opt {
            Some(v) if !v.is_empty() => {
                check_no_control_chars(&v, 500)?;
                Some(v)
            }
            _ => None,
        };
    }

    if let Some(opt) = payload.avatar_url {
        user.avatar_url = match opt {
            Some(v) if !v.is_empty() => {
                validate_media_url(&state.config, &v)?;
                Some(v)
            }
            _ => None,
        };
    }

    if let Some(opt) = payload.cover_url {
        user.cover_url = match opt {
            Some(v) if !v.is_empty() => {
                validate_media_url(&state.config, &v)?;
                Some(v)
            }
            _ => None,
        };
    }

    let updated = sqlx::query_as::<_, UserRow>(
        r#"
        UPDATE public."user"
        SET username = $1,
            "userSchool" = $2,
            "userClass" = $3,
            bio = $4,
            avatar_url = $5,
            cover_url = $6,
            updated_at = NOW()
        WHERE id = $7
        RETURNING id, email, username, "userSchool", "userClass",
                  is_active, is_superuser, hashed_password, title,
                  is_muted, is_banned, mute_count, ban_count,
                  avatar_url, cover_url, bio, created_at, updated_at
        "#,
    )
    .bind(&user.username)
    .bind(&user.user_school)
    .bind(&user.user_class)
    .bind(&user.bio)
    .bind(&user.avatar_url)
    .bind(&user.cover_url)
    .bind(user.id)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(db_err) = &e
            && db_err.is_unique_violation()
        {
            return AppError::Conflict("Username already exists".into());
        }
        AppError::Database(e)
    })?;

    Ok(Json(UserMe::from(updated)))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/username/{username}",
    tag = "users",
    params(
        ("username" = String, Path, description = "Username")
    ),
    responses(
        (status = 200, description = "Public user profile", body = UserPublic),
        (status = 404, description = "User not found")
    )
)]
pub async fn get_by_username(
    State(state): State<AppState>,
    Path(username): Path<String>,
) -> Result<Json<UserPublic>, AppError> {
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
        WHERE username = $1
        "#,
    )
    .bind(username.trim())
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("该用户名不存在".into()))?;

    Ok(Json(UserPublic::from(user)))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/{id}",
    tag = "users",
    params(
        ("id" = i32, Path, description = "User ID")
    ),
    responses(
        (status = 200, description = "Public user profile by ID", body = UserPublic),
        (status = 404, description = "User not found")
    )
)]
pub async fn get_by_id(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<UserPublic>, AppError> {
    if id <= 0 {
        return Err(AppError::BadRequest("Invalid user id".into()));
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
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("用户不存在".into()))?;

    Ok(Json(UserPublic::from(user)))
}
