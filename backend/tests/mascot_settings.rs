use amine_backend::{build_app, config::AppConfig, security::create_access_token, state::AppState};
use axum::{
    Json, Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode},
    routing::post,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::net::TcpListener;
use tower::ServiceExt;

async fn call(
    app: &Router,
    method: &str,
    path: &str,
    token: &str,
    payload: Value,
    status: u16,
) -> Value {
    let request = Request::builder()
        .method(method)
        .uri(format!("/api/v1/{path}"))
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(payload.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let code = response.status().as_u16();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let text = std::str::from_utf8(&body).unwrap();
    assert!(!text.contains("mock-key"));
    assert_eq!(code, status, "{method} {path}: {text}");
    serde_json::from_slice(&body).unwrap()
}

async fn mock(headers: HeaderMap, Json(body): Json<Value>) -> Result<Json<Value>, StatusCode> {
    if headers["authorization"] != "Bearer mock-key-new" || body["model"] != "local-model" {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let answer = if body["messages"].as_array().unwrap().len() == 1 {
        assert_eq!(body["max_tokens"], 128);
        "OK"
    } else {
        assert_eq!(body["max_tokens"], 500);
        assert!(
            body["messages"][0]["content"]
                .as_str()
                .unwrap()
                .contains("小星")
        );
        "[mood:happy][motion:Tap]你好"
    };
    Ok(Json(json!({"choices":[{"message":{"content":answer}}]})))
}

#[sqlx::test(migrations = "./migrations")]
async fn mascot_admin_round_trip(pool: PgPool) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let provider = Router::new().route("/v1/chat/completions", post(mock));
    let task = tokio::spawn(async move { axum::serve(listener, provider).await.unwrap() });

    let mut cfg = AppConfig::from_env();
    cfg.environment = "test".into();
    cfg.llm_base_url = "https://api.deepseek.com/v1".into();
    cfg.llm_api_key = "mock-key-default".into();
    cfg.llm_mascot_name = "默认".into();
    cfg.llm_allowed_base_urls = vec![url.clone()];
    cfg.mascot_config_key = Some("ab".repeat(32));
    let state = AppState::new(cfg, Some(pool.clone()), None);
    let mut tokens = Vec::new();
    for admin in [true, false] {
        let id = sqlx::query_scalar::<_, i32>(
            r#"INSERT INTO public."user"(email,username,hashed_password,is_superuser)
               VALUES ($1,$2,'unused',$3) RETURNING id"#,
        )
        .bind(format!("{admin}@example.invalid"))
        .bind(admin.to_string())
        .bind(admin)
        .fetch_one(&pool)
        .await
        .unwrap();
        let session = state.sessions.create(id).await.unwrap();
        tokens.push(create_access_token(&state.config, id, &session.sid).unwrap());
    }
    let (admin, member) = (&tokens[0], &tokens[1]);
    let app = build_app(state.clone());
    let path = "admin/mascot";
    let test = "admin/mascot/test";
    let mut request = json!({"base_url":url, "model":"local-model", "name":"小星",
        "enabled":true, "max_tokens":500, "api_key":"mock-key-new"});

    for (method, route) in [
        ("GET", path),
        ("PUT", path),
        ("DELETE", path),
        ("POST", test),
    ] {
        call(&app, method, route, member, request.clone(), 403).await;
    }
    let defaults = call(&app, "GET", path, admin, Value::Null, 200).await;
    assert_eq!(defaults["name"], "默认");
    assert_eq!(defaults["has_key"], true);
    assert!(defaults.get("api_key").is_none());
    call(&app, "POST", test, admin, request.clone(), 200).await;
    assert_eq!(
        call(&app, "GET", path, admin, Value::Null, 200).await,
        defaults
    );

    let saved = call(&app, "PUT", path, admin, request.clone(), 200).await;
    assert_eq!(saved["overridden"], true);
    assert_eq!(saved["configured"], true);
    let bytes: Vec<u8> = sqlx::query_scalar("SELECT encrypted_key FROM public.mascot_settings")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("mock-key"));
    let app = build_app(state);
    assert_eq!(
        call(&app, "GET", path, admin, Value::Null, 200).await,
        saved
    );
    request["api_key"] = json!("");
    call(&app, "PUT", path, admin, request.clone(), 200).await;
    let info = call(&app, "GET", "ai/mascot/info", member, Value::Null, 200).await;
    assert_eq!(info["name"], "小星");
    assert_eq!(info["llm_enabled"], true);
    assert!(info.get("base_url").is_none());
    let chat = json!({"message":"hi"});
    let reply = call(&app, "POST", "ai/mascot/chat", member, chat.clone(), 200).await;
    assert_eq!(reply["reply"], "你好");
    assert_eq!(reply["name"], "小星");
    assert_eq!(reply["mood"], "happy");
    assert_eq!(reply["motion"], "Tap");
    request["enabled"] = json!(false);
    call(&app, "PUT", path, admin, request.clone(), 200).await;
    let disabled = call(&app, "GET", "ai/mascot/info", member, Value::Null, 200).await;
    assert_eq!(disabled["configured"], false);
    assert_eq!(disabled["llm_enabled"], false);
    call(&app, "POST", "ai/mascot/chat", member, chat, 503).await;
    request["base_url"] = json!("https://api.openai.com/v1");
    call(&app, "PUT", path, admin, request.clone(), 400).await;
    request["base_url"] = json!("https://unknown.example.invalid/v1");
    request["api_key"] = json!("mock-key-new");
    call(&app, "POST", test, admin, request.clone(), 400).await;
    request["base_url"] = json!("https://127.0.0.1/v1");
    call(&app, "PUT", path, admin, request.clone(), 400).await;
    call(&app, "POST", test, admin, request, 400).await;
    assert_eq!(
        call(&app, "GET", path, admin, Value::Null, 200).await["base_url"],
        url
    );
    assert_eq!(
        call(&app, "DELETE", path, admin, Value::Null, 200).await,
        defaults
    );
    task.abort();
}

#[sqlx::test(migrations = "./migrations")]
async fn no_provider_key_keeps_local_chat_available(pool: PgPool) {
    let mut cfg = AppConfig::from_env();
    cfg.llm_api_key.clear();
    let app = build_app(AppState::new(cfg, Some(pool), None));
    let info = call(&app, "GET", "ai/mascot/info", "", Value::Null, 200).await;
    assert_eq!(info["configured"], true);
    assert_eq!(info["llm_enabled"], false);
    let chat = json!({"message": "hi", "character": "marisa"});
    let reply = call(&app, "POST", "ai/mascot/chat", "", chat, 200).await;
    assert_eq!(reply["character"], "marisa");
    assert!(!reply["reply"].as_str().unwrap().is_empty());
}
