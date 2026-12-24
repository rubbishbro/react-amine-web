use std::env;

pub(crate) const DEV_JWT_SECRET: &str = "dev-only-jwt-secret-change-me-in-production-32b";

#[derive(Clone)]
pub struct AppConfig {
    pub environment: String,
    pub bind_addr: String,
    pub database_url: String,
    pub redis_url: Option<String>,
    pub cors_origins: Vec<String>,
    pub jwt_secret: String,
    pub jwt_issuer: String,
    pub jwt_audience: String,
    pub access_token_expire_minutes: i64,
    pub refresh_token_expire_days: i64,
    pub access_cookie_name: String,
    pub refresh_cookie_name: String,
    pub csrf_cookie_name: String,
    pub cookie_domain: Option<String>,
    pub admin_secret_key: String,
    pub smtp_host: Option<String>,
    pub smtp_port: u16,
    pub smtp_username: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_from_email: Option<String>,
    pub smtp_use_tls: bool,
    pub email_code_expire_minutes: u64,
    pub email_code_send_cooldown_seconds: u64,
    pub email_code_debug: bool,
    pub qiniu_domain: String,
    pub r2_public_domain: String,
    pub upload_dir: String,
    pub private_dm_dir: String,
    pub llm_base_url: String,
    pub llm_allowed_base_urls: Vec<String>,
    pub mascot_config_key: Option<String>,
    pub llm_api_key: String,
    pub llm_model: String,
    pub llm_mascot_name: String,
    pub llm_mascot_max_tokens: u32,
    pub bangumi_api_base: String,
    pub animecat_api_base: String,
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
            .or_else(|_| env::var("BACKEND_CORS_ORIGINS"))
            .unwrap_or_else(|_| {
                "http://localhost:5173,http://127.0.0.1:5173,http://localhost:4173,https://www.lnssy-cykj.online,https://lnssy-cykj.online"
                    .to_string()
            })
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let jwt_secret = env::var("JWT_SECRET")
            .or_else(|_| env::var("SECRET_KEY"))
            .unwrap_or_else(|_| DEV_JWT_SECRET.to_string());
        let admin_secret_key =
            env::var("ADMIN_SECRET_KEY").unwrap_or_else(|_| "dev-only-admin-secret".to_string());

        let access_token_expire_minutes = env::var("BROWSER_ACCESS_TOKEN_EXPIRE_MINUTES")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(60);
        let refresh_token_expire_days = env::var("REFRESH_TOKEN_EXPIRE_DAYS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(7);

        let cookie_domain = env::var("COOKIE_DOMAIN")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                if environment.eq_ignore_ascii_case("production") {
                    Some(".lnssy-cykj.online".to_string())
                } else {
                    None
                }
            });

        let smtp_host = env::var("SMTP_HOST").ok().filter(|s| !s.trim().is_empty());
        let smtp_port = env::var("SMTP_PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(587);
        let smtp_username = env::var("SMTP_USERNAME")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let smtp_password = env::var("SMTP_PASSWORD")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let smtp_from_email = env::var("SMTP_FROM_EMAIL")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let smtp_use_tls = env::var("SMTP_USE_TLS")
            .map(|s| !matches!(s.to_ascii_lowercase().as_str(), "false" | "0" | "no"))
            .unwrap_or(true);
        let email_code_expire_minutes = env::var("EMAIL_CODE_EXPIRE_MINUTES")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(10);
        let email_code_send_cooldown_seconds = env::var("EMAIL_CODE_SEND_COOLDOWN_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(60);
        let email_code_debug = !environment.eq_ignore_ascii_case("production")
            && env::var("EMAIL_CODE_DEBUG")
                .map(|s| matches!(s.to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
                .unwrap_or(true);

        let qiniu_domain = env::var("QINIU_DOMAIN").unwrap_or_default();
        let r2_public_domain = env::var("R2_PUBLIC_DOMAIN").unwrap_or_default();
        let upload_dir = env::var("UPLOAD_DIR").unwrap_or_else(|_| "static/uploads".to_string());
        let private_dm_dir =
            env::var("PRIVATE_DM_DIR").unwrap_or_else(|_| "private/dm_upload".to_string());

        let llm_base_url =
            env::var("LLM_BASE_URL").unwrap_or_else(|_| "https://api.deepseek.com/v1".to_string());
        let llm_api_key = env::var("LLM_API_KEY").unwrap_or_default();
        let llm_allowed_base_urls = env::var("LLM_ALLOWED_BASE_URLS")
            .unwrap_or_default()
            .split(',')
            .map(|url| url.trim().trim_end_matches('/').to_owned())
            .filter(|url| !url.is_empty())
            .collect();
        let mascot_config_key = env::var("MASCOT_CONFIG_KEY").ok().filter(|s| !s.is_empty());
        let llm_model = env::var("LLM_MODEL").unwrap_or_else(|_| "deepseek-chat".to_string());
        let llm_mascot_name = env::var("LLM_MASCOT_NAME").unwrap_or_else(|_| "小安".to_string());
        let llm_mascot_max_tokens = env::var("LLM_MASCOT_MAX_TOKENS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1024);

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
            jwt_secret,
            jwt_issuer: "amine-web-api".to_string(),
            jwt_audience: "amine-web-browser".to_string(),
            access_token_expire_minutes,
            refresh_token_expire_days,
            access_cookie_name: "aw_access_token".to_string(),
            refresh_cookie_name: "aw_refresh_token".to_string(),
            csrf_cookie_name: "aw_csrf_token".to_string(),
            cookie_domain,
            admin_secret_key,
            smtp_host,
            smtp_port,
            smtp_username,
            smtp_password,
            smtp_from_email,
            smtp_use_tls,
            email_code_expire_minutes,
            email_code_send_cooldown_seconds,
            email_code_debug,
            qiniu_domain,
            r2_public_domain,
            upload_dir,
            private_dm_dir,
            llm_base_url,
            llm_allowed_base_urls,
            mascot_config_key,
            llm_api_key,
            llm_model,
            llm_mascot_name,
            llm_mascot_max_tokens,
            bangumi_api_base,
            animecat_api_base: env::var("ANIMECAT_API_BASE")
                .unwrap_or_else(|_| "https://daily.animecat.top/api/open/v1".into()),
            bangumi_user_agent,
            bangumi_cache_seconds,
        }
    }

    pub fn is_production(&self) -> bool {
        self.environment.eq_ignore_ascii_case("production")
    }
}
