use amine_backend::{
    build_app,
    config::AppConfig,
    security::{create_access_token, hash_password},
    state::AppState,
};
use axum::{Json, Router, body::Body, http::Request, routing::get};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const PASSWORD: &str = "LocalTestOnly123";

async fn user(pool: &PgPool, name: &str, hash: &str) -> i32 {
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

async fn token(state: &AppState, id: i32) -> String {
    let session = state.sessions.create(id).await.unwrap();
    create_access_token(&state.config, id, &session.sid).unwrap()
}

async fn api(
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

#[sqlx::test(migrations = "./migrations")]
async fn change_email_checks_both_codes_and_revokes_sessions(pool: PgPool) {
    let mut cfg = AppConfig::from_env();
    cfg.environment = "test".into();
    cfg.email_code_debug = true;
    cfg.email_code_send_cooldown_seconds = 60;
    cfg.smtp_host = None;
    let state = AppState::new(cfg, Some(pool.clone()), None);
    let id = user(&pool, "before", &hash_password(PASSWORD).unwrap()).await;
    user(&pool, "taken", "unused").await;
    let first = token(&state, id).await;
    let second = token(&state, id).await;
    let (_, socket) = state.dm_hub.register(id).await.unwrap();
    let app = build_app(state);
    let send = "users/me/email/codes";
    let confirm = "users/me/email";
    let request = json!({"new_email":"After@example.org","current_password":PASSWORD});
    api(&app, "POST", send, "", request.clone(), 401).await;
    api(
        &app,
        "POST",
        send,
        &first,
        json!({"new_email":"after@example.org","current_password":"wrong"}),
        403,
    )
    .await;
    api(
        &app,
        "POST",
        send,
        &first,
        json!({"new_email":"Taken@example.org","current_password":PASSWORD}),
        409,
    )
    .await;
    let sent = api(&app, "POST", send, &first, request.clone(), 200).await;
    api(&app, "POST", send, &first, request, 429).await;
    let codes = &sent["debug_codes"];
    assert_ne!(codes[0], codes[1]);
    let mut body =
        json!({"new_email":"elsewhere@example.org","old_code":codes[0],"new_code":codes[1]});
    api(&app, "PUT", confirm, &first, body.clone(), 400).await;
    body["new_email"] = json!("after@example.org");
    body["new_code"] = codes[0].clone();
    api(&app, "PUT", confirm, &first, body.clone(), 400).await;
    body["new_code"] = codes[1].clone();
    api(&app, "PUT", confirm, &first, body.clone(), 200).await;
    assert!(socket.is_closed());
    api(&app, "PUT", confirm, &first, body, 401).await;
    api(&app, "GET", "users/me", &second, Value::Null, 401).await;
    let email: String = sqlx::query_scalar(r#"SELECT email FROM public."user" WHERE id=$1"#)
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(email, "after@example.org");
}

#[sqlx::test(migrations = "./migrations")]
async fn dm_cursor_and_explicit_receipts(pool: PgPool) {
    let state = AppState::new(AppConfig::from_env(), Some(pool.clone()), None);
    let me = user(&pool, "me", "unused").await;
    let peer = user(&pool, "friend", "unused").await;
    let other = user(&pool, "other", "unused").await;
    let auth = token(&state, me).await;
    let app = build_app(state);
    sqlx::query(
        "INSERT INTO public.directmessage(sender_id, receiver_id, content)
        SELECT $1, $2, i::text FROM generate_series(1,60) i",
    )
    .bind(peer)
    .bind(me)
    .execute(&pool)
    .await
    .unwrap();
    let path = format!("dm/thread/{peer}");
    let recent = api(&app, "GET", &path, &auth, Value::Null, 200).await;
    assert_eq!(recent.as_array().unwrap().len(), 50);
    assert_eq!(recent[0]["content"], "11");
    assert_eq!(recent[49]["content"], "60");
    let foreign: i32 = sqlx::query_scalar("INSERT INTO public.directmessage(sender_id,receiver_id,content) VALUES ($1,$2,'other') RETURNING id")
        .bind(other).bind(me).fetch_one(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO public.directmessage(sender_id,receiver_id,content) VALUES ($1,$2,'61')",
    )
    .bind(peer)
    .bind(me)
    .execute(&pool)
    .await
    .unwrap();
    let older = api(
        &app,
        "GET",
        &format!("{path}?before_id={}", recent[0]["id"]),
        &auth,
        Value::Null,
        200,
    )
    .await;
    assert_eq!(older.as_array().unwrap().len(), 10);
    assert_eq!(older[9]["content"], "10");
    let receipt = json!({"message_ids":[recent[49]["id"],recent[45]["id"],foreign]});
    let marked = api(&app, "POST", &format!("{path}/read"), &auth, receipt, 200).await;
    assert_eq!(marked["marked_read"], 2);
    let unread: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM public.directmessage WHERE NOT is_read")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(unread, 60);
}

async fn upload(app: &Router, auth: &str, path: &str, size: usize, status: u16) -> Value {
    let mut data = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(2, 2)
        .write_to(&mut data, image::ImageFormat::Png)
        .unwrap();
    let mut body = b"--boundary\r\nContent-Disposition: form-data; name=\"file\"; filename=\"test.png\"\r\nContent-Type: image/png\r\n\r\n".to_vec();
    let mut file = data.into_inner();
    file.resize(size, 0);
    body.extend(file);
    body.extend_from_slice(b"\r\n--boundary--\r\n");
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(path)
                .header("authorization", format!("Bearer {auth}"))
                .header("content-type", "multipart/form-data; boundary=boundary")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), status);
    serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn multipart_limit_and_public_readback(pool: PgPool) {
    let mut cfg = AppConfig::from_env();
    let root = std::env::temp_dir().join(Uuid::new_v4().simple().to_string());
    cfg.upload_dir = root.join("public").to_string_lossy().into_owned();
    cfg.private_dm_dir = root.join("private").to_string_lossy().into_owned();
    let state = AppState::new(cfg, Some(pool.clone()), None);
    let auth = token(&state, user(&pool, "upload", "unused").await).await;
    let app = build_app(state);
    let max = 10 * 1024 * 1024;
    let media = upload(&app, &auth, "/api/v1/upload", max, 200).await;
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(media["url"].as_str().unwrap())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    assert_eq!(
        res.headers()["content-type"],
        media["mime_type"].as_str().unwrap()
    );
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    assert!(image::load_from_memory(&bytes).is_ok());
    upload(&app, &auth, "/api/v1/upload", max + 1, 400).await;
    let dm = upload(&app, &auth, "/api/v1/dm_upload/upload", max, 200).await;
    let file = dm["key"].as_str().unwrap().split('/').next_back().unwrap();
    let res = app
        .oneshot(
            Request::builder()
                .uri(format!("/static/uploads/{file}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), 404);
    std::fs::remove_dir_all(root).unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn counts_match_legacy_detail_even_on_rerun(pool: PgPool) {
    let id = user(&pool, "owner", "unused").await;
    let mut tx = pool.begin().await.unwrap();
    sqlx::raw_sql(&format!(r#"
        INSERT INTO public.post(id,title,content,likes_count) VALUES(1,'test','body',0),(2,'empty','body',10);
        INSERT INTO public.interaction(post_id,user_id,type) VALUES(1,{id},'LIKE'),(1,{id},'FAVORITE');
        INSERT INTO public.comment(post_id,author_id,content,is_deleted)
            VALUES(1,{id},'ok',false),(1,{id},'hidden',true),(1,{id},'reply',false);
    "#)).execute(&mut *tx).await.unwrap();
    for _ in 0..2 {
        sqlx::raw_sql(include_str!(
            "../migrations/20261224000003_backfill_post_counters.sql"
        ))
        .execute(&mut *tx)
        .await
        .unwrap();
        let rows: Vec<(i32, i32, i32)> = sqlx::query_as(
            "SELECT likes_count,favorites_count,comments_count FROM public.post ORDER BY id",
        )
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        assert_eq!(rows, vec![(1, 1, 2), (0, 0, 0)]);
    }
}

#[tokio::test]
async fn cached_posters_and_bangumi_fallback() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let hits = Arc::new(AtomicUsize::new(0));
    let counter = hits.clone();
    let provider =
        Router::new()
            .route(
                "/weekly",
                get(|| async { Json(json!({"ok":false,"data":[]})) }),
            )
            .route(
                "/calendar",
                get(|| async {
                    Json((1..=7).map(|n| json!({
                "weekday":{"id":n},"items":[{"id":n,"name":"test","name_cn":"测试",
                "images":{"large":"https://lain.bgm.tv/pic/cover/l/test.jpg"}}]
            })).collect::<Vec<_>>())
                }),
            )
            .route(
                "/image",
                get(move || async move {
                    counter.fetch_add(1, Ordering::SeqCst);
                    let mut bytes = std::io::Cursor::new(Vec::new());
                    image::DynamicImage::new_rgb8(2, 2)
                        .write_to(&mut bytes, image::ImageFormat::Png)
                        .unwrap();
                    bytes.into_inner()
                }),
            );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut cfg = AppConfig::from_env();
    cfg.animecat_api_base = format!("http://{}", listener.local_addr().unwrap());
    cfg.bangumi_api_base = cfg.animecat_api_base.clone();
    let task = tokio::spawn(async move { axum::serve(listener, provider).await.unwrap() });
    let app = build_app(AppState::new(cfg, None, None));
    let week = api(&app, "GET", "anime/calendar", "", Value::Null, 200).await;
    assert_eq!(week[0]["items"][0]["image"], "/api/v1/anime/covers/1");
    for _ in 0..2 {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/anime/covers/1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.headers()["content-type"], "image/png");
    }
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    api(&app, "GET", "anime/covers/999", "", Value::Null, 404).await;
    task.abort();
}
