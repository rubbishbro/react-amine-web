use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use axum_extra::extract::{
    CookieJar,
    cookie::{Cookie, SameSite},
};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    transport::smtp::authentication::Credentials,
};
use rand::Rng;
use serde::{Deserialize, Serialize};
use time::Duration as CookieDuration;
use utoipa::ToSchema;

use crate::{
    auth_extract::{AuthUser, UserRow},
    config::AppConfig,
    error::AppError,
    routes::users::UserMe,
    security::{
        DUMMY_PASSWORD_HASH, create_access_token, decode_access_token, hash_password,
        password_hash_needs_upgrade, validate_password_strength, verify_password,
    },
    session_store::{BrowserSession, CodeVerifyStatus, SessionError, SessionStore},
    state::AppState,
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct BrowserLoginRequest {
    pub identifier: String,
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EmailCodeSendRequest {
    pub email: String,
    pub purpose: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EmailCodeSendResponse {
    pub message: String,
    pub expires_in_seconds: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug_code: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterByEmailRequest {
    pub email: String,
    pub username: String,
    pub password: String,
    pub code: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasswordResetRequest {
    pub email: String,
    pub code: String,
    pub new_password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MessageResponse {
    pub message: String,
}

fn normalize_email(email: &str) -> String {
    email.trim().to_ascii_lowercase()
}

fn validate_email(email: &str) -> Result<String, AppError> {
    let norm = normalize_email(email);
    let Some((local, domain)) = norm.split_once('@') else {
        return Err(AppError::BadRequest("邮箱格式不正确".into()));
    };
    if local.is_empty() || domain.len() < 3 || !domain.contains('.') || norm.len() > 254 {
        return Err(AppError::BadRequest("邮箱格式不正确".into()));
    }
    Ok(norm)
}

fn validate_purpose(purpose: &str) -> Result<&'static str, AppError> {
    match purpose.trim() {
        "register" => Ok("register"),
        "reset_password" => Ok("reset_password"),
        _ => Err(AppError::BadRequest(
            "purpose 仅支持 register 或 reset_password".into(),
        )),
    }
}

fn extract_client_ip(headers: &HeaderMap) -> String {
    headers
        .get("cf-connecting-ip")
        .or_else(|| headers.get("x-forwarded-for"))
        .or_else(|| headers.get("x-real-ip"))
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown")
        .to_string()
}

fn map_session_err(err: SessionError) -> AppError {
    match err {
        SessionError::Unavailable(_) => {
            AppError::ServiceUnavailable("Session service unavailable".into())
        }
        SessionError::Invalid(_) | SessionError::ReplayDetected => {
            AppError::Unauthorized("Refresh session is invalid".into())
        }
    }
}

fn attach_session_cookies(
    mut jar: CookieJar,
    config: &AppConfig,
    session: &BrowserSession,
) -> Result<CookieJar, AppError> {
    let access_jwt =
        create_access_token(config, session.user_id, &session.sid).map_err(AppError::Internal)?;
    let secure = config.is_production();
    let access_age = CookieDuration::minutes(config.access_token_expire_minutes);
    let refresh_age = CookieDuration::days(config.refresh_token_expire_days);

    let mut access_cookie = Cookie::build((config.access_cookie_name.clone(), access_jwt))
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Lax)
        .path("/api/v1")
        .max_age(access_age);
    if let Some(domain) = &config.cookie_domain {
        access_cookie = access_cookie.domain(domain.clone());
    }

    let mut refresh_cookie = Cookie::build((
        config.refresh_cookie_name.clone(),
        session.refresh_token.clone(),
    ))
    .http_only(true)
    .secure(secure)
    .same_site(SameSite::Lax)
    .path("/api/v1/auth")
    .max_age(refresh_age);
    if let Some(domain) = &config.cookie_domain {
        refresh_cookie = refresh_cookie.domain(domain.clone());
    }

    let mut csrf_cookie =
        Cookie::build((config.csrf_cookie_name.clone(), session.csrf_token.clone()))
            .http_only(false)
            .secure(secure)
            .same_site(SameSite::Lax)
            .path("/")
            .max_age(refresh_age);
    if let Some(domain) = &config.cookie_domain {
        csrf_cookie = csrf_cookie.domain(domain.clone());
    }

    jar = jar
        .add(access_cookie.build())
        .add(refresh_cookie.build())
        .add(csrf_cookie.build());
    Ok(jar)
}

fn clear_session_cookies(mut jar: CookieJar, config: &AppConfig) -> CookieJar {
    let mut access = Cookie::build((config.access_cookie_name.clone(), "")).path("/api/v1");
    let mut refresh = Cookie::build((config.refresh_cookie_name.clone(), "")).path("/api/v1/auth");
    let mut csrf = Cookie::build((config.csrf_cookie_name.clone(), "")).path("/");
    if let Some(domain) = &config.cookie_domain {
        access = access.domain(domain.clone());
        refresh = refresh.domain(domain.clone());
        csrf = csrf.domain(domain.clone());
    }
    jar = jar
        .remove(access.build())
        .remove(refresh.build())
        .remove(csrf.build());
    jar
}

async fn send_smtp_email(
    config: &AppConfig,
    to_email: &str,
    code: &str,
    purpose: &str,
) -> Result<(), AppError> {
    let (Some(host), Some(username), Some(password), Some(from)) = (
        &config.smtp_host,
        &config.smtp_username,
        &config.smtp_password,
        &config.smtp_from_email,
    ) else {
        if config.email_code_debug {
            return Ok(());
        }
        return Err(AppError::ServiceUnavailable(
            "Email service unavailable".into(),
        ));
    };

    let action = match purpose {
        "register" => "注册",
        "change_old" => "换绑邮箱（验证原邮箱）",
        "change_new" => "换绑邮箱（验证新邮箱）",
        _ => "重置密码",
    };
    let body = format!(
        "您好，您正在进行{action}操作。\n验证码：{code}\n有效期：{} 分钟。\n若非本人操作，请忽略此邮件。",
        config.email_code_expire_minutes
    );

    let email = Message::builder()
        .from(
            from.parse()
                .map_err(|_| AppError::Internal("Invalid SMTP_FROM_EMAIL".into()))?,
        )
        .to(to_email
            .parse()
            .map_err(|_| AppError::BadRequest("邮箱格式不正确".into()))?)
        .subject("Amine Web 验证码")
        .body(body)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let creds = Credentials::new(username.clone(), password.clone());
    let mailer = if config.smtp_use_tls {
        AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(host)
            .map_err(|e| AppError::Internal(e.to_string()))?
            .port(config.smtp_port)
            .credentials(creds)
            .build()
    } else {
        AsyncSmtpTransport::<Tokio1Executor>::relay(host)
            .map_err(|e| AppError::Internal(e.to_string()))?
            .port(config.smtp_port)
            .credentials(creds)
            .build()
    };

    if let Err(err) = mailer.send(email).await {
        tracing::error!(error = %err, to = %to_email, "SMTP email send failed");
        if !config.email_code_debug {
            return Err(AppError::ServiceUnavailable(
                "Email service unavailable".into(),
            ));
        }
    }
    Ok(())
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "auth",
    request_body = BrowserLoginRequest,
    responses(
        (status = 200, description = "Logged in with HttpOnly session cookies", body = UserMe),
        (status = 401, description = "Invalid credentials"),
        (status = 403, description = "Account is banned"),
        (status = 429, description = "Too many login attempts")
    )
)]
pub async fn browser_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(payload): Json<BrowserLoginRequest>,
) -> Result<(CookieJar, Json<UserMe>), AppError> {
    let client_ip = extract_client_ip(&headers);
    let identifier = payload.identifier.trim();

    let retry_after = state
        .sessions
        .login_retry_after(identifier, &client_ip)
        .await
        .map_err(map_session_err)?;
    if retry_after > 0 {
        return Err(AppError::TooManyRequests {
            detail: "Too many login attempts".into(),
            retry_after,
        });
    }

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let email_candidate = normalize_email(identifier);
    let user = sqlx::query_as::<_, UserRow>(
        r#"
        SELECT id, email, username, "userSchool", "userClass",
               is_active, is_superuser, hashed_password, title,
               is_muted, is_banned, mute_count, ban_count,
               avatar_url, cover_url, bio, created_at, updated_at
        FROM public."user"
        WHERE LOWER(email) = $1 OR username = $2
        LIMIT 1
        "#,
    )
    .bind(&email_candidate)
    .bind(identifier)
    .fetch_optional(pool)
    .await?;

    let verified_user = match user {
        Some(u) if verify_password(&payload.password, &u.hashed_password) => Some(u),
        _ => {
            // Timing mitigation for missing users
            let _ = verify_password(&payload.password, &DUMMY_PASSWORD_HASH);
            None
        }
    };

    let Some(user) = verified_user else {
        let delay = state
            .sessions
            .record_login_failure(identifier, &client_ip)
            .await
            .map_err(map_session_err)?;
        if delay > 0 {
            return Err(AppError::TooManyRequests {
                detail: "Too many login attempts".into(),
                retry_after: delay,
            });
        }
        return Err(AppError::Unauthorized(
            "Incorrect identifier or password".into(),
        ));
    };

    if !user.is_active {
        return Err(AppError::Unauthorized(
            "Incorrect identifier or password".into(),
        ));
    }
    if user.is_banned {
        return Err(AppError::Forbidden("Account is banned".into()));
    }

    // Transparently upgrade legacy bcrypt hashes to Argon2id on login
    if password_hash_needs_upgrade(&user.hashed_password)
        && let Ok(new_hash) = hash_password(&payload.password)
    {
        let _ = sqlx::query(
            r#"UPDATE public."user" SET hashed_password = $1, updated_at = NOW() WHERE id = $2"#,
        )
        .bind(new_hash)
        .bind(user.id)
        .execute(pool)
        .await;
    }

    state
        .sessions
        .clear_login_failures(identifier, &client_ip)
        .await
        .map_err(map_session_err)?;

    let session = state
        .sessions
        .create(user.id)
        .await
        .map_err(map_session_err)?;
    let jar = attach_session_cookies(jar, &state.config, &session)?;
    Ok((jar, Json(UserMe::from(user))))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/refresh",
    tag = "auth",
    responses(
        (status = 200, description = "Rotated refresh and access cookies", body = UserMe),
        (status = 401, description = "Refresh session is invalid or replay detected")
    )
)]
pub async fn refresh_session(State(state): State<AppState>, jar: CookieJar) -> Response {
    let refresh_token = jar
        .get(&state.config.refresh_cookie_name)
        .map(|c| c.value().to_string())
        .unwrap_or_default();

    // Complete fallible reads before consuming the browser's single-use token.
    let sid = SessionStore::refresh_sid(&refresh_token);
    let user_id = match state.sessions.session_owner(sid).await {
        Ok(Some(id)) => id,
        Ok(None) => {
            let cleared = clear_session_cookies(jar, &state.config);
            return (
                cleared,
                AppError::Unauthorized("Refresh session is invalid".into()),
            )
                .into_response();
        }
        Err(err) => return map_session_err(err).into_response(),
    };

    let Some(pool) = state.db.as_ref() else {
        return AppError::Internal("Database pool is not initialized".into()).into_response();
    };

    let user = match sqlx::query_as::<_, UserRow>(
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
    .await
    {
        Ok(user) => user,
        Err(err) => return AppError::Database(err).into_response(),
    };
    let session = match state.sessions.rotate(&refresh_token).await {
        Ok(s) => s,
        Err(err @ SessionError::Unavailable(_)) => return map_session_err(err).into_response(),
        Err(err) => {
            return (
                clear_session_cookies(jar, &state.config),
                map_session_err(err),
            )
                .into_response();
        }
    };
    let Some(user) = user.filter(|u| u.id == session.user_id && u.is_active && !u.is_banned) else {
        let _ = state.sessions.revoke(&session.sid).await;
        let cleared = clear_session_cookies(jar, &state.config);
        return (
            cleared,
            AppError::Unauthorized("Refresh session is invalid".into()),
        )
            .into_response();
    };

    match attach_session_cookies(jar, &state.config, &session) {
        Ok(updated_jar) => (updated_jar, Json(UserMe::from(user))).into_response(),
        Err(err) => err.into_response(),
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tag = "auth",
    responses(
        (status = 200, description = "Logged out and session revoked", body = MessageResponse)
    )
)]
pub async fn logout_session(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<(CookieJar, Json<MessageResponse>), AppError> {
    let mut sid = String::new();
    if let Some(access) = jar.get(&state.config.access_cookie_name)
        && let Ok(claims) = decode_access_token(&state.config, access.value(), false)
    {
        sid = claims.sid.unwrap_or_default();
    }
    if sid.is_empty()
        && let Some(refresh) = jar.get(&state.config.refresh_cookie_name)
    {
        sid = SessionStore::refresh_sid(refresh.value()).to_string();
    }

    if !sid.is_empty() {
        state.sessions.revoke(&sid).await.map_err(map_session_err)?;
    }

    let jar = clear_session_cookies(jar, &state.config);
    Ok((
        jar,
        Json(MessageResponse {
            message: "Logged out".into(),
        }),
    ))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EmailChangeRequest {
    pub new_email: String,
    #[schema(write_only)]
    pub current_password: String,
}

#[derive(Serialize, ToSchema)]
pub struct EmailChangeCodes {
    pub cooldown_seconds: u64,
    pub expires_in_seconds: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug_codes: Option<[String; 2]>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EmailChangeConfirmation {
    pub new_email: String,
    pub old_code: String,
    pub new_code: String,
}

// A single challenge binds both mailboxes and the current credentials. Resending
// to any address replaces the previous pair and shares the same attempt limit.
fn change_proof(user: &UserRow, new_email: &str, old: &str, new: &str) -> String {
    format!(
        "{}\0{}\0{}\0{}\0{}",
        user.email, user.hashed_password, new_email, old, new
    )
}

fn change_target(user: &UserRow, email: &str) -> Result<String, AppError> {
    let email = validate_email(email)?;
    if email.parse::<lettre::Address>().is_err() || email.contains(char::is_whitespace) {
        return Err(AppError::BadRequest("新邮箱格式不正确".into()));
    }
    if email == normalize_email(&user.email) {
        return Err(AppError::BadRequest("新邮箱与当前邮箱相同".into()));
    }
    Ok(email)
}

#[utoipa::path(post, path = "/api/v1/users/me/email/codes", tag = "users",
    request_body = EmailChangeRequest,
    responses((status = 200, description = "Codes sent to current and proposed addresses", body = EmailChangeCodes)))]
pub async fn request_email_change(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(payload): Json<EmailChangeRequest>,
) -> Result<Json<EmailChangeCodes>, AppError> {
    let target = change_target(&user, &payload.new_email)?;
    let key = format!("change_email:{}", user.id);
    let cooldown = state
        .sessions
        .email_code_cooldown(&key)
        .await
        .map_err(map_session_err)?;
    if cooldown > 0 {
        return Err(AppError::TooManyRequests {
            detail: format!("请在 {cooldown} 秒后重新发送"),
            retry_after: cooldown,
        });
    }
    let hash = user.hashed_password.clone();
    let valid = tokio::task::spawn_blocking(move || {
        payload.current_password.chars().count() <= 128
            && verify_password(&payload.current_password, &hash)
    })
    .await
    .map_err(|_| AppError::Internal("Password verification failed".into()))?;
    if !valid {
        return Err(AppError::Forbidden("当前密码不正确".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database unavailable".into()))?;
    let taken: bool =
        sqlx::query_scalar(r#"SELECT EXISTS(SELECT 1 FROM public."user" WHERE LOWER(email)=$1)"#)
            .bind(&target)
            .fetch_one(pool)
            .await?;
    if taken {
        return Err(AppError::Conflict("该邮箱已被使用".into()));
    }
    let generate = || format!("{:06}", rand::rng().random_range(0..1_000_000u32));
    let old = generate();
    let mut new = generate();
    while new == old {
        new = generate();
    }
    send_smtp_email(&state.config, &user.email, &old, "change_old").await?;
    send_smtp_email(&state.config, &target, &new, "change_new").await?;
    let expires = state.config.email_code_expire_minutes * 60;
    let cooldown = state.config.email_code_send_cooldown_seconds;
    state
        .sessions
        .save_email_code(
            &key,
            &change_proof(&user, &target, &old, &new),
            expires,
            cooldown,
        )
        .await
        .map_err(map_session_err)?;
    Ok(Json(EmailChangeCodes {
        cooldown_seconds: cooldown,
        expires_in_seconds: expires,
        debug_codes: (state.config.email_code_debug && !state.config.is_production())
            .then_some([old, new]),
    }))
}

#[utoipa::path(put, path = "/api/v1/users/me/email", tag = "users",
    request_body = EmailChangeConfirmation,
    responses((status = 200, description = "Email updated and sessions revoked", body = MessageResponse)))]
pub async fn confirm_email_change(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    jar: CookieJar,
    Json(payload): Json<EmailChangeConfirmation>,
) -> Result<(CookieJar, Json<MessageResponse>), AppError> {
    let target = change_target(&user, &payload.new_email)?;
    let key = format!("change_email:{}", user.id);
    let proof = change_proof(
        &user,
        &target,
        payload.old_code.trim(),
        payload.new_code.trim(),
    );
    match state
        .sessions
        .verify_email_code(&key, &proof, 5)
        .await
        .map_err(map_session_err)?
    {
        CodeVerifyStatus::Ok => {}
        CodeVerifyStatus::Invalid => {
            return Err(AppError::BadRequest("验证码或新邮箱不正确".into()));
        }
        _ => return Err(AppError::BadRequest("验证码已失效，请重新发送".into())),
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database unavailable".into()))?;
    let mut tx = pool.begin().await?;
    let conflict = || AppError::Conflict("邮箱已被占用或账号信息已更改，请重新验证".into());
    let updated = sqlx::query(
        r#"
        UPDATE public."user" SET email = $1, updated_at = NOW()
        WHERE id = $2 AND email = $3 AND hashed_password = $4
          AND NOT EXISTS (SELECT 1 FROM public."user" WHERE LOWER(email) = $1)
    "#,
    )
    .bind(&target)
    .bind(user.id)
    .bind(&user.email)
    .bind(&user.hashed_password)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        if e.as_database_error()
            .is_some_and(|db| db.is_unique_violation())
        {
            conflict()
        } else {
            AppError::Database(e)
        }
    })?;
    if updated.rows_affected() != 1 {
        return Err(conflict());
    }
    state
        .sessions
        .revoke_all(user.id)
        .await
        .map_err(map_session_err)?;
    state
        .sessions
        .consume_email_code(&key)
        .await
        .map_err(map_session_err)?;
    tx.commit().await?;
    state.dm_hub.disconnect_user(user.id).await;
    Ok((
        clear_session_cookies(jar, &state.config),
        Json(MessageResponse {
            message: "邮箱换绑成功，请使用新邮箱重新登录".into(),
        }),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/email-code/send",
    tag = "auth",
    request_body = EmailCodeSendRequest,
    responses(
        (status = 200, description = "Verification code sent", body = EmailCodeSendResponse),
        (status = 400, description = "Validation error"),
        (status = 429, description = "Cooldown active")
    )
)]
pub async fn send_email_code(
    State(state): State<AppState>,
    Json(payload): Json<EmailCodeSendRequest>,
) -> Result<Json<EmailCodeSendResponse>, AppError> {
    let email = validate_email(&payload.email)?;
    let purpose = validate_purpose(&payload.purpose)?;
    let key = format!("{purpose}:{email}");

    let cooldown = state
        .sessions
        .email_code_cooldown(&key)
        .await
        .map_err(map_session_err)?;
    if cooldown > 0 {
        return Err(AppError::TooManyRequests {
            detail: format!("请求过于频繁，请 {cooldown} 秒后再试"),
            retry_after: cooldown,
        });
    }

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let exists: Option<i32> =
        sqlx::query_scalar(r#"SELECT id FROM public."user" WHERE LOWER(email) = $1 LIMIT 1"#)
            .bind(&email)
            .fetch_optional(pool)
            .await?;

    if purpose == "register" && exists.is_some() {
        return Err(AppError::BadRequest("该邮箱已被注册".into()));
    }
    if purpose == "reset_password" && exists.is_none() {
        return Err(AppError::NotFound("该邮箱尚未注册".into()));
    }

    let code = format!("{:06}", rand::rng().random_range(0..1_000_000u32));
    // Send email BEFORE persisting code so failed SMTP never consumes cooldown
    send_smtp_email(&state.config, &email, &code, purpose).await?;

    let expire_secs = state.config.email_code_expire_minutes * 60;
    state
        .sessions
        .save_email_code(
            &key,
            &code,
            expire_secs,
            state.config.email_code_send_cooldown_seconds,
        )
        .await
        .map_err(map_session_err)?;

    Ok(Json(EmailCodeSendResponse {
        message: "验证码已发送".into(),
        expires_in_seconds: expire_secs,
        debug_code: if state.config.email_code_debug {
            Some(code)
        } else {
            None
        },
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/register-email",
    tag = "auth",
    request_body = RegisterByEmailRequest,
    responses(
        (status = 201, description = "User registered and logged in", body = UserMe),
        (status = 400, description = "Invalid code or weak password"),
        (status = 409, description = "Email or username already exists")
    )
)]
pub async fn register_by_email(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(payload): Json<RegisterByEmailRequest>,
) -> Result<(StatusCode, CookieJar, Json<UserMe>), AppError> {
    let email = validate_email(&payload.email)?;
    let username = payload.username.trim();
    if username.is_empty() || username.chars().count() > 50 {
        return Err(AppError::BadRequest(
            "用户名长度须在 1 到 50 字符之间".into(),
        ));
    }
    validate_password_strength(&payload.password).map_err(|m| AppError::BadRequest(m.into()))?;

    let key = format!("register:{email}");
    match state
        .sessions
        .verify_email_code(&key, &payload.code, 5)
        .await
        .map_err(map_session_err)?
    {
        CodeVerifyStatus::Ok => {}
        CodeVerifyStatus::Missing => {
            return Err(AppError::BadRequest("验证码不存在或已失效".into()));
        }
        CodeVerifyStatus::Locked => {
            return Err(AppError::BadRequest("验证码错误次数过多，已失效".into()));
        }
        CodeVerifyStatus::Invalid => return Err(AppError::BadRequest("验证码不正确".into())),
    }

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let hashed = hash_password(&payload.password).map_err(|m| AppError::BadRequest(m.into()))?;

    let user = sqlx::query_as::<_, UserRow>(
        r#"
        INSERT INTO public."user" (
            email, username, hashed_password,
            is_active, is_superuser, is_muted, is_banned,
            mute_count, ban_count, created_at, updated_at
        )
        VALUES ($1, $2, $3, TRUE, FALSE, FALSE, FALSE, 0, 0, NOW(), NOW())
        RETURNING id, email, username, "userSchool", "userClass",
                  is_active, is_superuser, hashed_password, title,
                  is_muted, is_banned, mute_count, ban_count,
                  avatar_url, cover_url, bio, created_at, updated_at
        "#,
    )
    .bind(&email)
    .bind(username)
    .bind(&hashed)
    .fetch_one(pool)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(db_err) = &e
            && db_err.is_unique_violation()
        {
            return AppError::Conflict("邮箱或用户名已被注册".into());
        }
        AppError::Database(e)
    })?;

    // Consume verification code ONLY after DB insert succeeded
    let _ = state.sessions.consume_email_code(&key).await;

    let session = state
        .sessions
        .create(user.id)
        .await
        .map_err(map_session_err)?;
    let jar = attach_session_cookies(jar, &state.config, &session)?;
    Ok((StatusCode::CREATED, jar, Json(UserMe::from(user))))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/password-reset",
    tag = "auth",
    request_body = PasswordResetRequest,
    responses(
        (status = 200, description = "Password reset and all sessions revoked", body = MessageResponse),
        (status = 400, description = "Invalid code or weak password")
    )
)]
pub async fn reset_password(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(payload): Json<PasswordResetRequest>,
) -> Result<(CookieJar, Json<MessageResponse>), AppError> {
    let email = validate_email(&payload.email)?;
    validate_password_strength(&payload.new_password)
        .map_err(|m| AppError::BadRequest(m.into()))?;

    let key = format!("reset_password:{email}");
    match state
        .sessions
        .verify_email_code(&key, &payload.code, 5)
        .await
        .map_err(map_session_err)?
    {
        CodeVerifyStatus::Ok => {}
        CodeVerifyStatus::Missing => {
            return Err(AppError::BadRequest("验证码不存在或已失效".into()));
        }
        CodeVerifyStatus::Locked => {
            return Err(AppError::BadRequest("验证码错误次数过多，已失效".into()));
        }
        CodeVerifyStatus::Invalid => return Err(AppError::BadRequest("验证码不正确".into())),
    }

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let hashed =
        hash_password(&payload.new_password).map_err(|m| AppError::BadRequest(m.into()))?;

    let user_id: Option<i32> = sqlx::query_scalar(
        r#"
        UPDATE public."user"
        SET hashed_password = $1, updated_at = NOW()
        WHERE LOWER(email) = $2
        RETURNING id
        "#,
    )
    .bind(&hashed)
    .bind(&email)
    .fetch_optional(pool)
    .await?;

    let Some(user_id) = user_id else {
        return Err(AppError::NotFound("该邮箱尚未注册".into()));
    };

    // Consume code and revoke ALL active browser sessions across devices
    let _ = state.sessions.consume_email_code(&key).await;
    state
        .sessions
        .revoke_all(user_id)
        .await
        .map_err(map_session_err)?;

    let jar = clear_session_cookies(jar, &state.config);
    Ok((
        jar,
        Json(MessageResponse {
            message: "密码已重置，请重新登录".into(),
        }),
    ))
}
