use crate::config::AppConfig;
use crate::routes::anime::AnimeCache;
use crate::routes::posts::PostPage;
use crate::session_store::SessionStore;
use crate::ws_hub::DmHub;
use moka::future::Cache;
use redis::aio::ConnectionManager;
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: Option<PgPool>,
    pub sessions: SessionStore,
    pub dm_hub: DmHub,
    pub http_client: reqwest::Client,
    pub mascot_client: reqwest::Client,
    pub feed_cache: Cache<String, Arc<PostPage>>,
    pub(crate) anime: Arc<AnimeCache>,
    pub(crate) draw: crate::routes::draw::Rooms,
}

impl AppState {
    pub(crate) fn mascot_client_builder() -> reqwest::ClientBuilder {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(45))
            .redirect(reqwest::redirect::Policy::none())
    }

    pub fn new(
        config: AppConfig,
        db: Option<PgPool>,
        redis_conn: Option<ConnectionManager>,
    ) -> Self {
        let sessions = SessionStore::new(redis_conn, config.refresh_token_expire_days);
        let http_client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(10))
            .user_agent(config.bangumi_user_agent.clone())
            .build()
            .expect("failed to build reqwest client");

        Self {
            config: Arc::new(config),
            db,
            sessions,
            dm_hub: DmHub::new(),
            http_client,
            mascot_client: Self::mascot_client_builder()
                .build()
                .expect("failed to build mascot client"),
            feed_cache: Cache::builder()
                .max_capacity(256)
                .time_to_live(Duration::from_secs(15))
                .build(),
            anime: Arc::new(AnimeCache::default()),
            draw: Default::default(),
        }
    }
}
