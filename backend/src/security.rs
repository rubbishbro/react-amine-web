use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration, Utc};
use jsonwebtoken::{
    Algorithm as JwtAlg, DecodingKey, EncodingKey, Header, Validation, decode, encode,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::config::AppConfig;

static ARGON2: LazyLock<Argon2<'static>> = LazyLock::new(|| {
    let params = Params::new(19 * 1024, 2, 1, None).expect("valid argon2 params");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
});

pub static DUMMY_PASSWORD_HASH: LazyLock<String> =
    LazyLock::new(|| hash_password("DummyPassword9A").expect("dummy password hash"));

pub fn is_legacy_password_hash(hashed: &str) -> bool {
    !hashed.starts_with("$argon2")
}

pub fn validate_password_strength(password: &str) -> Result<(), &'static str> {
    let len = password.chars().count();
    if !(8..=128).contains(&len) {
        return Err("密码长度必须在 8 到 128 位之间");
    }
    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    if !has_lower || !has_upper || !has_digit {
        return Err("密码必须至少8位，且包含大写字母、小写字母和数字");
    }
    Ok(())
}

pub fn hash_password(password: &str) -> Result<String, &'static str> {
    let len = password.chars().count();
    if !(8..=128).contains(&len) {
        return Err("password must be between 8 and 128 characters");
    }
    let salt = SaltString::generate(&mut OsRng);
    ARGON2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| "failed to hash password")
}

pub fn verify_password(plain: &str, hashed: &str) -> bool {
    if plain.is_empty() || hashed.is_empty() {
        return false;
    }
    if is_legacy_password_hash(hashed) {
        // Legacy v1 bcrypt hashes truncated passwords to 72 bytes
        let bytes = plain.as_bytes();
        let slice = &bytes[..bytes.len().min(72)];
        return bcrypt::verify(slice, hashed).unwrap_or(false);
    }
    let Ok(parsed) = PasswordHash::new(hashed) else {
        return false;
    };
    ARGON2.verify_password(plain.as_bytes(), &parsed).is_ok()
}

pub fn password_hash_needs_upgrade(hashed: &str) -> bool {
    is_legacy_password_hash(hashed)
}

pub fn sha256_hex(value: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(value.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn random_urlsafe_token(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    rand::rng().fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

pub fn constant_time_eq(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessClaims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
    pub jti: String,
    pub sid: Option<String>,
    pub iss: Option<String>,
    pub aud: Option<String>,
    pub token_kind: Option<String>,
}

pub fn create_access_token(
    config: &AppConfig,
    user_id: i32,
    session_id: &str,
) -> Result<String, String> {
    let now = Utc::now();
    let exp = now + Duration::minutes(config.access_token_expire_minutes);
    let claims = AccessClaims {
        sub: user_id.to_string(),
        exp: exp.timestamp() as usize,
        iat: now.timestamp() as usize,
        jti: Uuid::new_v4().simple().to_string(),
        sid: Some(session_id.to_string()),
        iss: Some(config.jwt_issuer.clone()),
        aud: Some(config.jwt_audience.clone()),
        token_kind: Some("access".to_string()),
    };

    encode(
        &Header::new(JwtAlg::HS256),
        &claims,
        &EncodingKey::from_secret(config.jwt_secret.as_bytes()),
    )
    .map_err(|e| e.to_string())
}

pub fn decode_access_token(
    config: &AppConfig,
    token: &str,
    require_session: bool,
) -> Result<AccessClaims, &'static str> {
    let mut validation = Validation::new(JwtAlg::HS256);
    validation.validate_aud = false;
    let data = decode::<AccessClaims>(
        token,
        &DecodingKey::from_secret(config.jwt_secret.as_bytes()),
        &validation,
    )
    .map_err(|_| "invalid access token")?;

    let claims = data.claims;
    if require_session && claims.sid.as_deref().unwrap_or("").is_empty() {
        return Err("session token required");
    }
    if claims.sid.as_deref().is_some_and(|s| !s.is_empty()) {
        if claims.iss.as_deref() != Some(config.jwt_issuer.as_str()) {
            return Err("invalid token issuer");
        }
        if claims.aud.as_deref() != Some(config.jwt_audience.as_str())
            || claims.token_kind.as_deref() != Some("access")
        {
            return Err("invalid token audience");
        }
    }
    Ok(claims)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2_hash_and_verify_roundtrip() {
        let hash = hash_password("AnimeClub2026").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("AnimeClub2026", &hash));
        assert!(!verify_password("WrongPass123", &hash));
        assert!(!password_hash_needs_upgrade(&hash));
    }

    #[test]
    fn legacy_bcrypt_verifies_and_flags_upgrade() {
        let legacy = bcrypt::hash("LegacyPass1", 4).unwrap();
        assert!(is_legacy_password_hash(&legacy));
        assert!(password_hash_needs_upgrade(&legacy));
        assert!(verify_password("LegacyPass1", &legacy));
        assert!(!verify_password("WrongPass1", &legacy));
    }

    #[test]
    fn jwt_roundtrip_validates_session_claims() {
        let cfg = AppConfig::from_env();
        let token = create_access_token(&cfg, 42, "sid-abc").unwrap();
        let claims = decode_access_token(&cfg, &token, true).unwrap();
        assert_eq!(claims.sub, "42");
        assert_eq!(claims.sid.as_deref(), Some("sid-abc"));
    }
}
