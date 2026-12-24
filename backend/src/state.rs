use crate::config::AppConfig;
use crate::routes::anime::AnimeWeekday;
use crate::routes::posts::PostPage;
use moka::future::Cache;
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: Option<PgPool>,
    pub http_client: reqwest::Client,
    pub feed_cache: Cache<String, Arc<PostPage>>,
    pub anime_calendar_cache: Cache<String, Arc<Vec<AnimeWeekday>>>,
}

impl AppState {
    pub fn new(config: AppConfig, db: Option<PgPool>) -> Self {
        let anime_ttl = Duration::from_secs(config.bangumi_cache_seconds.max(60));
        let http_client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(config.bangumi_user_agent.clone())
            .build()
            .expect("failed to build reqwest client");

        Self {
            config: Arc::new(config),
            db,
            http_client,
            // Microsecond in-memory cache for hot post feed pages
            feed_cache: Cache::builder()
                .max_capacity(256)
                .time_to_live(Duration::from_secs(15))
                .build(),
            anime_calendar_cache: Cache::builder()
                .max_capacity(4)
                .time_to_live(anime_ttl)
                .build(),
        }
    }
}
