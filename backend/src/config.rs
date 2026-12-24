use std::env;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub environment: String,
    pub bind_addr: String,
    pub database_url: String,
    pub redis_url: Option<String>,
    pub cors_origins: Vec<String>,
    pub bangumi_api_base: String,
    pub bangumi_user_agent: String,
    pub bangumi_cache_seconds: u64,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv();

        let environment = env::var("ENVIRONMENT").unwrap_or_else(|_| "development".to_string());
        let bind_addr = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://anime_user:anime@127.0.0.1:5432/anime_db".to_string());
        let redis_url = env::var("REDIS_URL").ok().filter(|s| !s.trim().is_empty());

        let cors_origins = env::var("CORS_ORIGINS")
            .unwrap_or_else(|_| {
                "http://localhost:5173,http://127.0.0.1:5173,https://www.lnssy-cykj.online,https://lnssy-cykj.online"
                    .to_string()
            })
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let bangumi_api_base =
            env::var("BANGUMI_API_BASE").unwrap_or_else(|_| "https://api.bgm.tv".to_string());
        let bangumi_user_agent = env::var("BANGUMI_USER_AGENT")
            .unwrap_or_else(|_| "AmineWeb/2.0 (https://www.lnssy-cykj.online)".to_string());
        let bangumi_cache_seconds = env::var("BANGUMI_CACHE_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3600);

        Self {
            environment,
            bind_addr,
            database_url,
            redis_url,
            cors_origins,
            bangumi_api_base,
            bangumi_user_agent,
            bangumi_cache_seconds,
        }
    }

    pub fn is_production(&self) -> bool {
        self.environment.eq_ignore_ascii_case("production")
    }
}
