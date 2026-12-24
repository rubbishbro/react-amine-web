pub mod anime;
pub mod health;
pub mod posts;

use axum::{Router, routing::get};

use crate::state::AppState;

pub fn api_v1_router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health::health))
        .route("/posts", get(posts::list_posts))
        .route("/posts/", get(posts::list_posts))
        .route("/posts/{id}", get(posts::get_post))
        .route("/anime/calendar", get(anime::anime_calendar))
}
