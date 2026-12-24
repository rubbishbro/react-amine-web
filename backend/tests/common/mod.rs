use amine_backend::{security::create_access_token, state::AppState};
use axum::{Router, body::Body, http::Request};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;

pub async fn user(pool: &PgPool, name: &str, hash: &str) -> i32 {
    sqlx::query_scalar(
        r#"INSERT INTO public."user" (email, username, hashed_password)
        VALUES ($1,$2,$3) RETURNING id"#,
    )
    .bind(format!("{name}@example.org"))
    .bind(name)
    .bind(hash)
    .fetch_one(pool)
    .await
    .unwrap()
}

pub async fn token(state: &AppState, id: i32) -> String {
    let session = state.sessions.create(id).await.unwrap();
    create_access_token(&state.config, id, &session.sid).unwrap()
}

pub async fn api(
    app: &Router,
    method: &str,
    path: &str,
    token: &str,
    body: Value,
    expected: u16,
) -> Value {
    let mut builder = Request::builder()
        .method(method)
        .uri(format!("/api/v1/{path}"))
        .header("content-type", "application/json");
    if !token.is_empty() {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let response = app
        .clone()
        .oneshot(builder.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status().as_u16();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        status,
        expected,
        "{method} {path}: {}",
        String::from_utf8_lossy(&bytes)
    );
    serde_json::from_slice(&bytes).unwrap()
}
