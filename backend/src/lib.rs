pub mod auth_extract;
pub mod config;
pub mod error;
pub mod markdown;
pub mod middleware;
pub mod openapi;
pub mod routes;
pub mod security;
pub mod session_store;
pub mod state;
pub mod ws_hub;

use axum::{
    Router,
    http::{HeaderValue, Method, header},
    middleware as axum_mw,
};
use tower_http::{
    compression::CompressionLayer, cors::CorsLayer, limit::RequestBodyLimitLayer, trace::TraceLayer,
};

use crate::state::AppState;

pub fn build_app(state: AppState) -> Router {
    let origins: Vec<HeaderValue> = state
        .config
        .cors_origins
        .iter()
        .filter_map(|origin| HeaderValue::from_str(origin).ok())
        .collect();

    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::ACCEPT,
            header::HeaderName::from_static("x-csrf-token"),
        ])
        .allow_credentials(true);

    Router::new()
        .route(
            "/static/uploads/{filename}",
            axum::routing::get(routes::upload::public_media),
        )
        .nest("/api/v1", routes::api_v1_router())
        .layer(axum_mw::from_fn_with_state(
            state.clone(),
            middleware::csrf::csrf_guard,
        ))
        .layer(CompressionLayer::new())
        .layer(RequestBodyLimitLayer::new(
            routes::upload::MAX_MULTIPART_BYTES,
        ))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::AppConfig, security::create_access_token};
    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_endpoint_returns_ok_without_db() {
        let cfg = AppConfig::from_env();
        let app = build_app(AppState::new(cfg, None, None));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["status"], "ok");
        assert_eq!(body["service"], "amine-backend-v2");
    }

    #[tokio::test]
    async fn csrf_guard_rejects_login_without_allowed_origin() {
        let cfg = AppConfig::from_env();
        let app = build_app(AppState::new(cfg, None, None));

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header(header::ORIGIN, "https://evil.example")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"identifier":"a","password":"b"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn csrf_guard_enforces_double_submit_on_cookie_logout() {
        let cfg = AppConfig::from_env();
        let state = AppState::new(cfg.clone(), None, None);
        let session = state.sessions.create(12).await.unwrap();
        let access = create_access_token(&cfg, 12, &session.sid).unwrap();
        let app = build_app(state);

        // Missing X-CSRF-Token header -> 403
        let rejected = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/logout")
                    .header(header::ORIGIN, "http://localhost:5173")
                    .header(
                        header::COOKIE,
                        format!(
                            "aw_access_token={access}; aw_csrf_token={}",
                            session.csrf_token
                        ),
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rejected.status(), StatusCode::FORBIDDEN);

        // Valid double-submit -> 200 and revokes session
        let allowed = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/logout")
                    .header(header::ORIGIN, "http://localhost:5173")
                    .header("x-csrf-token", &session.csrf_token)
                    .header(
                        header::COOKIE,
                        format!(
                            "aw_access_token={access}; aw_csrf_token={}",
                            session.csrf_token
                        ),
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
    }
}
