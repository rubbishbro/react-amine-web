mod common;

use amine_backend::{build_app, config::AppConfig, state::AppState};
use common::{api, token, user};
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrations = "./migrations")]
async fn multiplayer_private_rounds(pool: PgPool) {
    let state = AppState::new(AppConfig::from_env(), Some(pool.clone()), None);
    let app = build_app(state.clone());
    let host = token(&state, user(&pool, "painter", "unused").await).await;
    let guest = token(&state, user(&pool, "guesser", "unused").await).await;
    let third = token(&state, user(&pool, "outsider", "unused").await).await;
    let lobby = json!({"theme":"animals","bots":[]});
    api(&app, "POST", "draw/rooms", "", lobby.clone(), 401).await;
    let bot = json!({"name":"test","model":"model","api_key":"do-not-leak","base_url":"https://127.0.0.1/v1","vision":false});
    api(&app, "POST", "draw/test", "", bot.clone(), 401).await;
    let failed_test = api(&app, "POST", "draw/test", &host, bot.clone(), 400).await;
    assert!(!failed_test.to_string().contains("do-not-leak"));
    let invalid = api(
        &app,
        "POST",
        "draw/rooms",
        &host,
        json!({"theme":"school","bots":[bot]}),
        400,
    )
    .await;
    assert!(!invalid.to_string().contains("do-not-leak"));
    let view = api(&app, "POST", "draw/rooms", &host, lobby.clone(), 200).await;
    api(&app, "POST", "draw/rooms", &host, lobby, 409).await;
    let path = format!("draw/rooms/{}", view["code"].as_str().unwrap());
    let join = format!("{path}/join");
    let start = json!({"type":"start","turn":0});
    api(&app, "POST", &path, &host, start.clone(), 409).await;
    api(&app, "GET", &path, &guest, Value::Null, 404).await;
    api(&app, "POST", &join, &guest, Value::Null, 200).await;
    let chat = json!({"type":"chat","turn":0,"text":"准备好啦！"});
    api(&app, "POST", &path, &third, chat.clone(), 404).await;
    api(&app, "POST", &path, &guest, chat, 200).await;
    api(
        &app,
        "POST",
        &path,
        &guest,
        json!({"type":"chat","turn":0,"text":"   "}),
        400,
    )
    .await;
    api(&app, "POST", &path, &guest, start.clone(), 403).await;
    let choices = api(&app, "POST", &path, &host, start, 200).await;
    assert_eq!(
        choices["chat"].as_array().unwrap().last().unwrap()["text"],
        "准备好啦！"
    );
    assert_eq!(choices["players"][1]["guesses"], 0);
    assert_eq!(choices["choices"].as_array().unwrap().len(), 3);
    let word = &choices["choices"][1];
    api(&app, "POST", &join, &third, Value::Null, 409).await;
    let private = api(&app, "GET", "draw/rooms", &guest, Value::Null, 200).await;
    assert_eq!(private["choices"], json!([]));
    let choose = json!({"type":"choose","turn":1,"index":1});
    api(&app, "POST", &path, &guest, choose.clone(), 403).await;
    let turn = api(&app, "POST", &path, &host, choose, 200).await;
    assert_eq!(&turn["answer"], word);
    let spoiler =
        json!({"type":"chat","turn":1,"text":format!("答案是{}！",word.as_str().unwrap())});
    let sent = api(&app, "POST", &path, &host, spoiler.clone(), 200).await;
    assert_eq!(
        sent["chat"].as_array().unwrap().last().unwrap()["text"],
        spoiler["text"]
    );
    let replay = format!("{path}/replay/1");
    api(&app, "GET", &replay, &host, Value::Null, 404).await;
    let stroke =
        json!({"type":"stroke","turn":1,"stroke":{"size":4,"color":2,"points":[[30,56],[190,87]]}});
    api(&app, "POST", &path, &guest, stroke.clone(), 403).await;
    let mut invalid = stroke.clone();
    invalid["stroke"]["points"][0][0] = json!(641);
    api(&app, "POST", &path, &host, invalid, 400).await;
    api(&app, "POST", &path, &host, stroke, 200).await;
    let drawing = api(&app, "GET", &path, &guest, Value::Null, 200).await;
    assert!(drawing["answer"].is_null());
    assert!(
        !drawing["chat"]
            .to_string()
            .contains(spoiler["text"].as_str().unwrap())
    );
    assert_eq!(drawing["strokes"].as_array().unwrap().len(), 1);
    let unchanged = format!("{}?since={}", path, drawing["revision"]);
    assert!(
        api(&app, "GET", &unchanged, &guest, Value::Null, 200)
            .await
            .is_null()
    );
    let guess = json!({"type":"guess","turn":1,"text":word});
    api(&app, "POST", &path, &host, guess.clone(), 403).await;
    let result = api(&app, "POST", &path, &guest, guess, 200).await;
    assert_eq!(result["phase"], "break");
    assert_eq!(result["players"][0]["score"], 1);
    assert_eq!(result["players"][1]["score"], 5);
    assert_eq!(&result["answer"], word);
    api(&app, "GET", &replay, &guest, Value::Null, 404).await;
    api(&app, "POST", &path, &guest, json!({"type":"leave"}), 200).await;
    let video = api(&app, "GET", &replay, &host, Value::Null, 200).await;
    assert_eq!(&video["answer"], word);
    assert_eq!(video["frames"][0]["edit"]["type"], "stroke");
    assert_eq!(video["events"][0]["correct"], true);
    api(&app, "GET", &replay, &guest, Value::Null, 404).await;
    api(&app, "POST", &join, &third, Value::Null, 200).await;
    api(&app, "GET", &replay, &third, Value::Null, 404).await;
    api(&app, "POST", &path, &host, json!({"type":"leave"}), 200).await;
    api(&app, "GET", &path, &guest, Value::Null, 404).await;
    assert!(
        api(&app, "GET", "draw/rooms", &guest, Value::Null, 200)
            .await
            .is_null()
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn custom_rules_and_twelve_seats(pool: PgPool) {
    let state = AppState::new(AppConfig::from_env(), Some(pool.clone()), None);
    let app = build_app(state.clone());
    let host = token(&state, user(&pool, "leader", "unused").await).await;
    let rules =
        json!({"cycles":2,"choose_seconds":7,"draw_seconds":45,"reveal_seconds":3,"banter":"off"});
    let lobby = json!({"theme":"mixed","bots":[],"rules":rules});
    for (field, value) in [
        ("cycles", 0),
        ("cycles", 11),
        ("choose_seconds", 91),
        ("draw_seconds", 14),
        ("reveal_seconds", 1),
    ] {
        let mut bad = lobby.clone();
        bad["rules"][field] = json!(value);
        api(&app, "POST", "draw/rooms", &host, bad, 400).await;
    }
    let room = api(&app, "POST", "draw/rooms", &host, lobby, 200).await;
    assert_eq!(room["rules"], rules);
    let path = format!("draw/rooms/{}", room["code"].as_str().unwrap());
    for i in 2..=13 {
        let guest = token(&state, user(&pool, &format!("seat{i}"), "unused").await).await;
        api(
            &app,
            "POST",
            &format!("{path}/join"),
            &guest,
            Value::Null,
            if i == 13 { 409 } else { 200 },
        )
        .await;
    }
    let start = api(
        &app,
        "POST",
        &path,
        &host,
        json!({"type":"start","turn":0}),
        200,
    )
    .await;
    assert_eq!(start["total"], 24);
    assert_eq!(start["cycle"], 1);
    assert_eq!(start["players"].as_array().unwrap().len(), 12);
}
