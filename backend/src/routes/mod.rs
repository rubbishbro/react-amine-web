pub mod anime;
pub mod auth;
pub mod comments;
pub mod health;
pub mod interact;
pub mod posts;
pub mod search;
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
        .route("/posts", get(posts::list_posts).post(posts::create_post))
        .route("/posts/", get(posts::list_posts).post(posts::create_post))
        .route("/posts/preview", post(posts::preview_markdown))
        .route(
            "/posts/{id}",
            get(posts::get_post)
                .put(posts::update_post)
                .delete(posts::delete_post),
        )
        .route(
            "/posts/{id}/pin",
            post(posts::pin_post).delete(posts::unpin_post),
        )
        // Comments
        .route("/comments", post(comments::create_comment))
        .route("/comments/", post(comments::create_comment))
        .route(
            "/comments/post/{post_id}",
            get(comments::list_post_comments),
        )
        .route(
            "/comments/post/{post_id}/count",
            get(comments::get_comment_count),
        )
        .route(
            "/comments/{comment_id}",
            axum::routing::put(comments::update_comment).delete(comments::delete_comment),
        )
        .route(
            "/comments/{comment_id}/replies",
            get(comments::list_comment_replies),
        )
        .route(
            "/comments/{comment_id}/like",
            post(comments::toggle_comment_like),
        )
        // Interactions
        .route(
            "/interact/posts/{post_id}/like",
            post(interact::toggle_like),
        )
        .route(
            "/interact/posts/{post_id}/favorite",
            post(interact::toggle_favorite),
        )
        .route(
            "/interact/posts/{post_id}/me",
            get(interact::get_my_post_status),
        )
        .route("/interact/me/status", get(interact::get_my_status))
        // Search
        .route("/search/posts", get(search::search_posts))
        .route("/search/users", get(search::search_users))
        .route("/search/all", get(search::search_all))
        // Anime schedule
        .route("/anime/calendar", get(anime::anime_calendar))
}
