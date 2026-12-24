use utoipa::OpenApi;

use crate::{
    error::ErrorBody,
    routes::{
        anime::{self, AnimeItem, AnimeWeekday},
        auth::{
            self, BrowserLoginRequest, EmailCodeSendRequest, EmailCodeSendResponse,
            MessageResponse, PasswordResetRequest, RegisterByEmailRequest,
        },
        health::{self, HealthResponse},
        posts::{self, PostAuthorSummary, PostPage, PostPublic},
        users::{self, ProfileUpdateRequest, UserMe, UserPublic},
    },
};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Amine Web API v2",
        version = "2.0.0",
        description = "High-performance Rust/Axum backend for LNSY Anime Club Community"
    ),
    paths(
        health::health,
        auth::browser_login,
        auth::refresh_session,
        auth::logout_session,
        auth::send_email_code,
        auth::register_by_email,
        auth::reset_password,
        users::get_me,
        users::update_me,
        users::get_by_username,
        users::get_by_id,
        posts::list_posts,
        posts::get_post,
        anime::anime_calendar,
    ),
    components(schemas(
        ErrorBody,
        HealthResponse,
        BrowserLoginRequest,
        EmailCodeSendRequest,
        EmailCodeSendResponse,
        RegisterByEmailRequest,
        PasswordResetRequest,
        MessageResponse,
        UserMe,
        UserPublic,
        ProfileUpdateRequest,
        PostAuthorSummary,
        PostPublic,
        PostPage,
        AnimeItem,
        AnimeWeekday,
    )),
    tags(
        (name = "system", description = "Health & operational endpoints"),
        (name = "auth", description = "Browser cookie sessions, email verification & password reset"),
        (name = "users", description = "User profiles"),
        (name = "posts", description = "Community posts"),
        (name = "anime", description = "Bangumi seasonal anime schedule"),
    )
)]
pub struct ApiDoc;
