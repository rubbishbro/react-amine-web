use axum::{
    extract::{Request, State},
    http::{Method, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use axum_extra::extract::CookieJar;

use crate::{
    error::AppError,
    security::{constant_time_eq, decode_access_token},
    session_store::SessionStore,
    state::AppState,
};

/// Enforces exact-Origin + double-submit CSRF token validation on all unsafe
/// browser cookie requests (matching v1 production security boundaries).
pub async fn csrf_guard(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if !matches!(
        *request.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    ) {
        return next.run(request).await;
    }

    let path = request.uri().path();
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let origin_allowed = state.config.cors_origins.iter().any(|o| o == origin);

    // Login starts a brand new session; require exact Origin without requiring stale CSRF
    if path == "/api/v1/auth/login" {
        if !origin_allowed {
            return AppError::Forbidden("Origin not allowed".into()).into_response();
        }
        return next.run(request).await;
    }

    // Explicit Bearer token requests bypass browser cookie CSRF checks
    if let Some(auth) = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        && auth.to_ascii_lowercase().starts_with("bearer ")
    {
        return next.run(request).await;
    }

    let jar = CookieJar::from_headers(request.headers());
    let access_token = jar
        .get(&state.config.access_cookie_name)
        .map(|c| c.value().to_string())
        .unwrap_or_default();
    let refresh_token = jar
        .get(&state.config.refresh_cookie_name)
        .map(|c| c.value().to_string())
        .unwrap_or_default();

    // Unauthenticated cookie-less unsafe routes (register, password-reset, email-code) pass through
    if access_token.is_empty() && refresh_token.is_empty() {
        return next.run(request).await;
    }

    if !origin_allowed {
        return AppError::Forbidden("Origin not allowed".into()).into_response();
    }

    let mut sid = String::new();
    if !access_token.is_empty()
        && let Ok(claims) = decode_access_token(&state.config, &access_token, false)
    {
        sid = claims.sid.unwrap_or_default();
    }
    if sid.is_empty() && !refresh_token.is_empty() {
        sid = SessionStore::refresh_sid(&refresh_token).to_string();
    }

    let csrf_cookie = jar
        .get(&state.config.csrf_cookie_name)
        .map(|c| c.value().to_string())
        .unwrap_or_default();
    let csrf_header = request
        .headers()
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if sid.is_empty() || csrf_cookie.is_empty() || csrf_header.is_empty() {
        return AppError::Forbidden("CSRF token required".into()).into_response();
    }
    if !constant_time_eq(&csrf_cookie, csrf_header) {
        return AppError::Forbidden("CSRF token mismatch".into()).into_response();
    }

    // Allow /auth/refresh through with a matching double-submit pair so the
    // atomic rotation layer can detect stale token replay and revoke the session.
    if path == "/api/v1/auth/refresh" {
        return next.run(request).await;
    }

    match state.sessions.verify_csrf(&sid, csrf_header).await {
        Ok(true) => next.run(request).await,
        Ok(false) => AppError::Forbidden("CSRF token invalid".into()).into_response(),
        Err(_) => {
            AppError::ServiceUnavailable("Session service unavailable".into()).into_response()
        }
    }
}
