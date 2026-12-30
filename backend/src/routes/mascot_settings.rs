pub(crate) mod endpoint;

use axum::{Json, extract::State};
use ring::{aead, hkdf};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utoipa::ToSchema;

use super::{admin::ensure_superuser, mascot::complete};
use crate::{
    auth_extract::AuthUser,
    config::{AppConfig, DEV_JWT_SECRET},
    error::AppError,
    state::AppState,
};

const PROVIDERS: &[&str] = &[
    "https://api.deepseek.com/v1",
    "https://dashscope.aliyuncs.com/compatible-mode/v1",
    "https://api.siliconflow.cn/v1",
    "https://api.openai.com/v1",
];

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MascotSettingsRequest {
    pub base_url: String,
    pub model: String,
    pub name: String,
    pub max_tokens: i32,
    pub enabled: bool,
    /// Empty or omitted keeps the existing key at the same endpoint.
    #[schema(write_only)]
    pub api_key: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct MascotSettingsView {
    pub base_url: String,
    pub model: String,
    pub name: String,
    pub max_tokens: i32,
    pub enabled: bool,
    pub has_key: bool,
    pub configured: bool,
    pub overridden: bool,
    pub allowed_base_urls: Vec<String>,
}

#[derive(Serialize, ToSchema)]
pub struct MascotTestResult {
    pub message: String,
}

// Never serialize this struct. Secrets are only decrypted for outbound requests.
#[derive(sqlx::FromRow)]
pub(super) struct Settings {
    pub base_url: String,
    pub model: String,
    pub name: String,
    pub max_tokens: i32,
    pub enabled: bool,
    encrypted_key: Option<Vec<u8>>,
}

fn pool(state: &AppState) -> Result<&PgPool, AppError> {
    state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database unavailable".into()))
}

fn default_url(cfg: &AppConfig) -> &str {
    cfg.llm_base_url.trim().trim_end_matches('/')
}

fn allowed_urls(cfg: &AppConfig) -> Vec<String> {
    let mut urls = Vec::new();
    for base in PROVIDERS
        .iter()
        .copied()
        .chain([default_url(cfg)])
        .chain(cfg.llm_allowed_base_urls.iter().map(String::as_str))
    {
        let Ok(url) = reqwest::Url::parse(base) else {
            continue;
        };
        if (url.scheme() == "https" || (!cfg.is_production() && url.scheme() == "http"))
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && !base.ends_with("/chat/completions")
            && !urls.iter().any(|u| u == base)
        {
            urls.push(base.to_owned());
        }
    }
    urls
}

fn key_error() -> AppError {
    AppError::ServiceUnavailable("无法保护站娘密钥，请检查服务器的 MASCOT_CONFIG_KEY 配置".into())
}

fn wrapping_key(cfg: &AppConfig) -> Result<aead::LessSafeKey, AppError> {
    let mut bytes = [0u8; 32];
    if let Some(secret) = &cfg.mascot_config_key {
        hex::decode_to_slice(secret, &mut bytes).map_err(|_| key_error())?;
    } else {
        // Allow existing deployments to upgrade without reusing the JWT signing key directly.
        if cfg.jwt_secret == DEV_JWT_SECRET
            || cfg.jwt_secret == "replace-with-at-least-32-random-bytes"
            || cfg.jwt_secret.len() < 32
        {
            return Err(key_error());
        }
        let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, b"amine-web/mascot/v1");
        salt.extract(cfg.jwt_secret.as_bytes())
            .expand(&[b"provider-api-key"], &aead::AES_256_GCM)
            .map_err(|_| key_error())?
            .fill(&mut bytes)
            .map_err(|_| key_error())?;
    }
    let key = aead::UnboundKey::new(&aead::AES_256_GCM, &bytes).map_err(|_| key_error())?;
    Ok(aead::LessSafeKey::new(key))
}

fn seal(cfg: &AppConfig, url: &str, key: &str) -> Result<Vec<u8>, AppError> {
    let nonce: [u8; aead::NONCE_LEN] = rand::random();
    let mut data = key.as_bytes().to_vec();
    wrapping_key(cfg)?
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(url.as_bytes()),
            &mut data,
        )
        .map_err(|_| key_error())?;
    Ok([nonce.as_slice(), &data].concat())
}

impl Settings {
    fn defaults(cfg: &AppConfig) -> Self {
        Self {
            base_url: default_url(cfg).to_owned(),
            model: cfg.llm_model.clone(),
            name: cfg.llm_mascot_name.clone(),
            max_tokens: cfg.llm_mascot_max_tokens.clamp(1, 32768) as i32,
            enabled: true,
            encrypted_key: None,
        }
    }

    pub(super) fn configured(&self, cfg: &AppConfig) -> bool {
        self.enabled && self.has_key(cfg) && endpoint::custom_url(cfg, &self.base_url).is_ok()
    }

    pub(super) async fn client(&self, state: &AppState) -> Result<reqwest::Client, AppError> {
        endpoint::client(state, &self.base_url).await
    }

    pub(super) fn has_key(&self, cfg: &AppConfig) -> bool {
        self.encrypted_key.is_some()
            || (self.base_url == default_url(cfg) && !cfg.llm_api_key.trim().is_empty())
    }

    pub(super) fn key(&self, cfg: &AppConfig) -> Result<String, AppError> {
        if !self.has_key(cfg) || endpoint::custom_url(cfg, &self.base_url).is_err() {
            return Err(AppError::ServiceUnavailable(
                "请检查站娘服务地址和密钥".into(),
            ));
        }
        let Some(data) = &self.encrypted_key else {
            return Ok(cfg.llm_api_key.trim().to_owned());
        };
        let (nonce, ciphertext) = data
            .split_at_checked(aead::NONCE_LEN)
            .ok_or_else(key_error)?;
        let mut buf = ciphertext.to_vec();
        let plain = wrapping_key(cfg)?
            .open_in_place(
                aead::Nonce::try_assume_unique_for_key(nonce).map_err(|_| key_error())?,
                aead::Aad::from(self.base_url.as_bytes()),
                &mut buf,
            )
            .map_err(|_| key_error())?;
        String::from_utf8(plain.to_vec()).map_err(|_| key_error())
    }

    fn view(self, cfg: &AppConfig, overridden: bool) -> MascotSettingsView {
        MascotSettingsView {
            has_key: self.has_key(cfg),
            configured: self.configured(cfg),
            base_url: self.base_url,
            model: self.model,
            name: self.name,
            max_tokens: self.max_tokens,
            enabled: self.enabled,
            overridden,
            allowed_base_urls: allowed_urls(cfg),
        }
    }

    fn update(self, cfg: &AppConfig, req: MascotSettingsRequest) -> Result<Self, AppError> {
        let raw = req.base_url.trim().trim_end_matches('/');
        let base_url = raw
            .strip_suffix("/chat/completions")
            .unwrap_or(raw)
            .trim_end_matches('/')
            .to_owned();
        endpoint::custom_url(cfg, &base_url)?;
        let name = req.name.trim().to_owned();
        let model = req.model.trim().to_owned();
        if !(1..=32).contains(&name.chars().count())
            || name.contains(char::is_control)
            || !(1..=128).contains(&model.len())
            || !model.bytes().all(|b| b.is_ascii_graphic())
            || !(1..=32768).contains(&req.max_tokens)
        {
            return Err(AppError::BadRequest(
                "请检查站娘名称、模型 ID 和回复长度".into(),
            ));
        }
        let key = req.api_key.as_deref().unwrap_or_default().trim();
        let encrypted_key = if !key.is_empty() {
            if key.len() > 2048 || !key.bytes().all(|b| b.is_ascii_graphic()) {
                return Err(AppError::BadRequest("API Key 格式不正确".into()));
            }
            Some(seal(cfg, &base_url, key)?)
        } else if self.base_url == base_url {
            self.encrypted_key
        } else {
            return Err(AppError::BadRequest(
                "切换服务地址时必须填写对应的新密钥".into(),
            ));
        };
        let next = Self {
            base_url,
            model,
            name,
            max_tokens: req.max_tokens,
            enabled: req.enabled,
            encrypted_key,
        };
        if next.enabled && !next.has_key(cfg) {
            return Err(AppError::BadRequest("启用站娘前请先填写 API Key".into()));
        }
        Ok(next)
    }
}

pub(super) async fn load(state: &AppState) -> Result<(Settings, bool), AppError> {
    let saved = sqlx::query_as::<_, Settings>(
        "SELECT base_url, model, name, max_tokens, enabled, encrypted_key FROM public.mascot_settings WHERE singleton"
    ).fetch_optional(pool(state)?).await?;
    Ok(match saved {
        Some(settings) => (settings, true),
        None => (Settings::defaults(&state.config), false),
    })
}

#[utoipa::path(get, path = "/api/v1/admin/mascot", tag = "admin",
    responses((status = 200, description = "Effective mascot settings without credentials", body = MascotSettingsView)))]
pub async fn get_mascot_settings(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<MascotSettingsView>, AppError> {
    ensure_superuser(&user)?;
    let (settings, overridden) = load(&state).await?;
    Ok(Json(settings.view(&state.config, overridden)))
}

#[utoipa::path(put, path = "/api/v1/admin/mascot", tag = "admin", request_body = MascotSettingsRequest,
    responses((status = 200, description = "Updated mascot settings", body = MascotSettingsView)))]
pub async fn save_mascot_settings(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<MascotSettingsRequest>,
) -> Result<Json<MascotSettingsView>, AppError> {
    ensure_superuser(&user)?;
    let next = load(&state).await?.0.update(&state.config, req)?;
    if next.enabled {
        next.key(&state.config)?;
    }
    if let Some(url) = endpoint::custom_url(&state.config, &next.base_url)? {
        endpoint::addresses(&url).await?;
    }
    sqlx::query(
        "INSERT INTO public.mascot_settings (base_url,model,name,max_tokens,enabled,encrypted_key,updated_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7)
         ON CONFLICT (singleton) DO UPDATE SET base_url = EXCLUDED.base_url, model = EXCLUDED.model,
         name = EXCLUDED.name, max_tokens = EXCLUDED.max_tokens, enabled = EXCLUDED.enabled,
         encrypted_key = EXCLUDED.encrypted_key, updated_by = EXCLUDED.updated_by, updated_at = NOW()"
    ).bind(&next.base_url).bind(&next.model).bind(&next.name).bind(next.max_tokens)
        .bind(next.enabled).bind(&next.encrypted_key).bind(user.id).execute(pool(&state)?).await?;
    tracing::info!(actor = user.id, "Mascot settings updated");
    Ok(Json(next.view(&state.config, true)))
}

#[utoipa::path(delete, path = "/api/v1/admin/mascot", tag = "admin",
    responses((status = 200, description = "Restored server settings", body = MascotSettingsView)))]
pub async fn reset_mascot_settings(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<MascotSettingsView>, AppError> {
    ensure_superuser(&user)?;
    sqlx::query("DELETE FROM public.mascot_settings WHERE singleton")
        .execute(pool(&state)?)
        .await?;
    tracing::info!(actor = user.id, "Mascot settings reset");
    Ok(Json(
        Settings::defaults(&state.config).view(&state.config, false),
    ))
}

#[utoipa::path(post, path = "/api/v1/admin/mascot/test", tag = "admin", request_body = MascotSettingsRequest,
    responses((status = 200, description = "Provider returned a reply", body = MascotTestResult)))]
pub async fn test_mascot_settings(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<MascotSettingsRequest>,
) -> Result<Json<MascotTestResult>, AppError> {
    ensure_superuser(&user)?;
    let mut candidate = load(&state).await?.0.update(&state.config, req)?;
    candidate.max_tokens = candidate.max_tokens.min(128);
    complete(
        &state,
        &candidate,
        vec![serde_json::json!({"role":"user", "content":"请只回复 OK"})],
    )
    .await?;
    Ok(Json(MascotTestResult {
        message: "连接成功，模型已返回回复。测试不会保存配置。".into(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_settings_normalize_full_urls_and_bind_keys_to_one_endpoint() {
        let mut cfg = AppConfig::from_env();
        cfg.mascot_config_key = Some("ab".repeat(32));
        cfg.llm_base_url = PROVIDERS[0].into();
        cfg.llm_api_key = "default-only".into();
        let request = |base: &str, key: Option<&str>| MascotSettingsRequest {
            base_url: base.into(),
            model: "custom/model".into(),
            name: "小星".into(),
            enabled: true,
            max_tokens: 128,
            api_key: key.map(str::to_owned),
        };
        let base = "https://api.example.com/compatible/v1";
        assert!(
            Settings::defaults(&cfg)
                .update(&cfg, request(base, None))
                .is_err()
        );
        let full = format!("{base}/chat/completions/");
        let saved = Settings::defaults(&cfg)
            .update(&cfg, request(&full, Some("custom-only")))
            .unwrap();
        assert_eq!(saved.base_url, base);
        assert!(saved.configured(&cfg));
        let edited = saved.update(&cfg, request(base, None)).unwrap();
        assert_eq!(edited.key(&cfg).unwrap(), "custom-only");
        assert!(
            edited
                .update(&cfg, request("https://api.example.com/v2", None))
                .is_err()
        );
    }

    #[test]
    fn saved_key_requires_server_secret_and_original_provider() {
        let mut cfg = AppConfig::from_env();
        cfg.mascot_config_key = None;
        cfg.jwt_secret = DEV_JWT_SECRET.to_owned();
        assert!(wrapping_key(&cfg).is_err());
        cfg.jwt_secret = "a".repeat(48);
        cfg.llm_base_url = PROVIDERS[0].to_owned();
        let mut settings = Settings::defaults(&cfg);
        settings.encrypted_key = Some(seal(&cfg, PROVIDERS[0], "test-only").unwrap());
        assert_eq!(settings.key(&cfg).unwrap(), "test-only");
        settings.base_url = PROVIDERS[1].to_owned();
        assert!(settings.key(&cfg).is_err());
        settings.base_url = PROVIDERS[0].to_owned();
        cfg.jwt_secret = "b".repeat(48);
        assert!(settings.key(&cfg).is_err());
    }

    #[test]
    fn production_only_offers_trusted_https_endpoints_without_credentials() {
        let mut cfg = AppConfig::from_env();
        cfg.environment = "production".into();
        cfg.llm_base_url = PROVIDERS[0].to_owned();
        cfg.llm_allowed_base_urls = vec![
            "http://example.invalid/v1".into(),
            "https://user:password@example.invalid".into(),
            "https://example.invalid/v1?key=test".into(),
            "https://example.invalid/v1/chat/completions".into(),
            "https://example.invalid/v1".into(),
        ];
        let urls = allowed_urls(&cfg);
        assert_eq!(urls.len(), PROVIDERS.len() + 1);
        assert!(urls.contains(&"https://example.invalid/v1".to_string()));
    }
}
