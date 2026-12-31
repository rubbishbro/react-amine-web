pub mod admin;
pub mod anime;
pub mod auth;
pub mod comments;
pub mod dm;
pub mod draw;
pub mod health;
pub mod interact;
pub mod mascot;
pub mod mascot_settings;
pub mod notifications;
pub mod posts;
pub mod relations;
pub mod search;
pub mod upload;
pub mod users;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{delete, get, patch, post, put},
};

use crate::state::AppState;

pub fn api_v1_router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health::health))
        .route("/draw/test", post(draw::test_bot))
        .route("/draw/rooms", get(draw::current).post(draw::create))
        .route("/draw/rooms/{code}", get(draw::view).post(draw::act))
        .route("/draw/rooms/{code}/join", post(draw::join))
        .route("/draw/rooms/{code}/replay/{round}", get(draw::replay))
        // Auth
        .route("/auth/login", post(auth::browser_login))
        .route("/auth/refresh", post(auth::refresh_session))
        .route("/auth/logout", post(auth::logout_session))
        .route("/auth/email-code/send", post(auth::send_email_code))
        .route("/auth/register-email", post(auth::register_by_email))
        .route("/auth/password-reset", post(auth::reset_password))
        // Users & Relations (static routes before /{id})
        .route("/users/me", get(users::get_me).patch(users::update_me))
        .route("/users/me/email/codes", post(auth::request_email_change))
        .route("/users/me/email", put(auth::confirm_email_change))
        .route("/users/me/blocked", get(relations::get_my_blocked))
        .route("/users/username/{username}", get(users::get_by_username))
        .route("/users/{id}", get(users::get_by_id))
        .route(
            "/users/{user_id}/follow",
            post(relations::follow_user).delete(relations::unfollow_user),
        )
        .route(
            "/users/{user_id}/block",
            post(relations::block_user).delete(relations::unblock_user),
        )
        .route("/users/{user_id}/followers", get(relations::get_followers))
        .route("/users/{user_id}/following", get(relations::get_following))
        .route(
            "/users/{user_id}/relation",
            get(relations::get_relation_status),
        )
        .route("/users/{user_id}/stats", get(relations::get_user_stats))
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
            put(comments::update_comment).delete(comments::delete_comment),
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
        // Notifications & Announcements
        .route("/notifications", get(notifications::list_notifications))
        .route("/notifications/", get(notifications::list_notifications))
        .route(
            "/notifications/unread-count",
            get(notifications::unread_count),
        )
        .route(
            "/notifications/read-all",
            post(notifications::mark_all_read),
        )
        .route(
            "/notifications/clear-read",
            delete(notifications::clear_read),
        )
        .route(
            "/notifications/announcements",
            get(notifications::list_announcements).post(notifications::create_announcement),
        )
        .route(
            "/notifications/announcements/{announcement_id}",
            delete(notifications::delete_announcement),
        )
        .route(
            "/notifications/{notification_id}/read",
            patch(notifications::mark_read),
        )
        // Direct Messages & WebSocket
        .route("/dm/threads", get(dm::list_threads))
        .route("/dm/thread/{other_id}", get(dm::get_thread))
        .route("/dm/thread/{other_id}/read", post(dm::mark_thread_read))
        .route("/dm/send", post(dm::send_message))
        .route("/dm/{message_id}/recall", post(dm::recall_message))
        .route("/dm/{message_id}", delete(dm::delete_message))
        .route("/dm/unread-count", get(dm::unread_count))
        .route("/dm/presence", get(dm::get_presence))
        .route("/dm/ws-ticket", post(dm::issue_ws_ticket))
        .route("/dm/ws/{user_id}", get(dm::ws_handler))
        // Uploads (WebP auto-optimization & private DM attachments)
        .merge(
            Router::new()
                .route("/upload", post(upload::upload_public))
                .route("/upload/", post(upload::upload_public))
                .route("/dm_upload/upload", post(upload::upload_dm_attachment))
                .layer(DefaultBodyLimit::max(upload::MAX_MULTIPART_BYTES)),
        )
        .route("/dm_upload/download", get(upload::download_dm_attachment))
        // Search
        .route("/search/posts", get(search::search_posts))
        .route("/search/users", get(search::search_users))
        .route("/search/all", get(search::search_all))
        // Mascot AI
        .route("/ai/mascot/info", get(mascot::mascot_info))
        .route("/ai/mascot/chat", post(mascot::mascot_chat))
        // Admin
        .route(
            "/admin/mascot",
            get(mascot_settings::get_mascot_settings)
                .put(mascot_settings::save_mascot_settings)
                .delete(mascot_settings::reset_mascot_settings),
        )
        .route(
            "/admin/mascot/test",
            post(mascot_settings::test_mascot_settings),
        )
        .route("/admin/activate", post(admin::activate_admin))
        .route("/admin/users", get(admin::list_users))
        .route(
            "/admin/users/{user_id}",
            get(admin::get_user).delete(admin::delete_user),
        )
        .route("/admin/users/{user_id}/title", put(admin::set_user_title))
        .route("/admin/users/{user_id}/role", put(admin::set_user_role))
        .route(
            "/admin/users/{user_id}/mute",
            post(admin::mute_user).delete(admin::unmute_user),
        )
        .route(
            "/admin/users/{user_id}/ban",
            post(admin::ban_user).delete(admin::unban_user),
        )
        // Anime schedule
        .route("/anime/calendar", get(anime::anime_calendar))
        .route("/anime/covers/{id}", get(anime::anime_cover))
}
