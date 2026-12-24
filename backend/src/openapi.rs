use utoipa::OpenApi;

use crate::{
    error::ErrorBody,
    routes::{
        anime::{self, AnimeItem, AnimeWeekday},
        health::{self, HealthResponse},
        posts::{self, PostAuthorSummary, PostPage, PostPublic},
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
        posts::list_posts,
        posts::get_post,
        anime::anime_calendar,
    ),
    components(schemas(
        ErrorBody,
        HealthResponse,
        PostAuthorSummary,
        PostPublic,
        PostPage,
        AnimeItem,
        AnimeWeekday,
    )),
    tags(
        (name = "system", description = "Health & operational endpoints"),
        (name = "posts", description = "Community posts"),
        (name = "anime", description = "Bangumi seasonal anime schedule"),
    )
)]
pub struct ApiDoc;
