pub mod anime;
pub mod auth;
pub mod health;
pub mod posts;
pub mod users;

use axum::{
    Router,
    routing::{get, post},
};

use crate::state::AppState;

pub fn api_v1_router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health::health))
        // Auth
        .route("/auth/login", post(auth::browser_login))
        .route("/auth/refresh", post(auth::refresh_session))
        .route("/auth/logout", post(auth::logout_session))
        .route("/auth/email-code/send", post(auth::send_email_code))
        .route("/auth/register-email", post(auth::register_by_email))
        .route("/auth/password-reset", post(auth::reset_password))
        // Users
        .route("/users/me", get(users::get_me).patch(users::update_me))
        .route("/users/username/{username}", get(users::get_by_username))
        .route("/users/{id}", get(users::get_by_id))
        // Posts
        .route("/posts", get(posts::list_posts))
        .route("/posts/", get(posts::list_posts))
        .route("/posts/{id}", get(posts::get_post))
        // Anime schedule
        .route("/anime/calendar", get(anime::anime_calendar))
}
