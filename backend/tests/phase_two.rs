use amine_backend::{build_app, config::AppConfig, state::AppState};
use axum::{Router, body::Body, http::Request};
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;

mod common;
use common::{api, token, user};

async fn get(app: &Router, path: &str) -> Value {
    api(app, "GET", path, "", Value::Null, 200).await
}

#[sqlx::test(migrations = "./migrations")]
async fn feed_order_pages_and_full_author_stats(pool: PgPool) {
    let id = user(&pool, "author", "unused").await;
    sqlx::query(
        r#"
        INSERT INTO public.post(id,author_id,title,content,category,created_at,is_published,
                                is_pinned,views,likes_count,favorites_count)
        SELECT i,$1,'Topic','body',CASE WHEN i % 2 = 1 THEN 'a' ELSE 'b' END,
               NOW(), i <= 53, i = 1, 3, 2, 1 FROM generate_series(1,54) AS i"#,
    )
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    let app = build_app(AppState::new(AppConfig::from_env(), Some(pool), None));
    let list = get(&app, "posts?limit=3").await;
    let latest = get(&app, "posts?limit=3&latest=true").await;
    assert_eq!(list["items"][0]["id"], 1);
    assert_eq!(latest["items"][0]["id"], 53);
    assert_eq!(latest["total"], 53);
    let mut ids = Vec::new();
    for skip in [0, 12, 24] {
        let page = get(
            &app,
            &format!("posts?category=a&author_id={id}&skip={skip}&limit=12"),
        )
        .await;
        assert_eq!(page["total"], 27);
        for post in page["items"].as_array().unwrap() {
            ids.push(post["id"].as_i64().unwrap());
        }
    }
    assert_eq!(ids[0], 1);
    assert_eq!(ids[1..], (3..=53).rev().step_by(2).collect::<Vec<_>>());
    let beyond = get(&app, "posts?skip=10001").await;
    assert_eq!(beyond["skip"], 10001);
    assert_eq!(beyond["total"], 53);
    assert!(beyond["items"].as_array().unwrap().is_empty());
    let stats = get(&app, &format!("users/{id}/stats")).await;
    assert_eq!(stats["post_count"], 53);
    assert_eq!(stats["views"], 159);
    assert_eq!(stats["likes"], 106);
    assert_eq!(stats["favorites"], 53);
}

#[sqlx::test(migrations = "./migrations")]
async fn independent_search_pages_and_private_school_fields(pool: PgPool) {
    let state = AppState::new(AppConfig::from_env(), Some(pool.clone()), None);
    let id = user(&pool, "testuser", "unused").await;
    user(&pool, "testuser2", "unused").await;
    let auth = token(&state, id).await;
    sqlx::query(r#"UPDATE public."user" SET "userSchool"='private school', "userClass"='private class' WHERE id=$1"#)
        .bind(id).execute(&pool).await.unwrap();
    sqlx::query(
        r#"INSERT INTO public.post(id,title,content,tags,is_published)
        SELECT i,'Testuser','100%', ARRAY['Testuser'], i <= 3 FROM generate_series(1,4) AS i"#,
    )
    .execute(&pool)
    .await
    .unwrap();
    let app = build_app(state);
    let result = get(
        &app,
        "search/all?q=Testuser&post_skip=2&post_limit=1&user_skip=1&user_limit=1",
    )
    .await;
    assert_eq!(result["post_total"], 3);
    assert_eq!(result["user_total"], 2);
    assert_eq!(result["posts"][0]["id"], 1);
    assert_eq!(result["users"][0]["id"], id);
    let tag = get(&app, "search/all?q=%23Testuser&post_skip=1&post_limit=1").await;
    assert_eq!(tag["post_total"], 3);
    assert_eq!(tag["is_tag_search"], true);
    assert_eq!(tag["posts"][0]["id"], 2);
    assert_eq!(get(&app, "search/all?q=%23").await["post_total"], 0);
    assert_eq!(get(&app, "search/all?q=%5F").await["post_total"], 0);
    let public = get(&app, &format!("users/{id}")).await;
    let by_name = get(&app, "users/username/testuser").await;
    for profile in [&public, &by_name, &result["users"][0]] {
        for key in ["email", "userSchool", "userClass", "hashed_password"] {
            assert!(profile.get(key).is_none());
        }
    }
    let me = api(&app, "GET", "users/me", &auth, Value::Null, 200).await;
    assert_eq!(me["userSchool"], "private school");
    assert_eq!(me["userClass"], "private class");
}

#[sqlx::test(migrations = "./migrations")]
async fn refresh_database_failure_preserves_cookies_and_token(pool: PgPool) {
    let mut state = AppState::new(AppConfig::from_env(), None, None);
    let id = user(&pool, "refresh", "unused").await;
    let session = state.sessions.create(id).await.unwrap();
    let request = || {
        Request::builder()
            .method("POST")
            .uri("/api/v1/auth/refresh")
            .header("origin", state.config.cors_origins[0].clone())
            .header(
                "cookie",
                format!(
                    "aw_refresh_token={}; aw_csrf_token={}",
                    session.refresh_token, session.csrf_token
                ),
            )
            .header("x-csrf-token", &session.csrf_token)
            .body(Body::empty())
            .unwrap()
    };
    let failed = build_app(state.clone()).oneshot(request()).await.unwrap();
    assert!(failed.status().is_server_error());
    assert!(!failed.headers().contains_key("set-cookie"));
    state.db = Some(pool);
    let app = build_app(state.clone());
    let success = app.clone().oneshot(request()).await.unwrap();
    assert_eq!(success.status(), 200);
    assert!(success.headers().contains_key("set-cookie"));
    let replay = app.oneshot(request()).await.unwrap();
    assert_eq!(replay.status(), 401);
    assert!(!state.sessions.validate(&session.sid, id).await.unwrap());
}
