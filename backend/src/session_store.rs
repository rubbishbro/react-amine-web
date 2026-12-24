use redis::{AsyncCommands, Script, aio::ConnectionManager};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;

use crate::security::{constant_time_eq, random_urlsafe_token, sha256_hex};

#[derive(Debug, Clone)]
pub struct BrowserSession {
    pub sid: String,
    pub user_id: i32,
    pub refresh_token: String,
    pub csrf_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredSession {
    user_id: i32,
    refresh_hash: String,
    csrf_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredEmailCode {
    code_hash: String,
    attempts: u32,
}

#[derive(Debug, Clone)]
struct LoginFailureEntry {
    count: u32,
    blocked_until: u64,
    expires_at: u64,
}

#[derive(Debug)]
pub enum SessionError {
    Unavailable(String),
    Invalid(&'static str),
    ReplayDetected,
}

#[derive(Debug, PartialEq, Eq)]
pub enum CodeVerifyStatus {
    Ok,
    Missing,
    Invalid,
    Locked,
}

#[derive(Clone)]
pub struct SessionStore {
    redis: Option<ConnectionManager>,
    ttl_seconds: u64,
    memory_sessions: Arc<RwLock<HashMap<String, (StoredSession, u64)>>>,
    memory_login_failures: Arc<RwLock<HashMap<String, LoginFailureEntry>>>,
    memory_email_codes: Arc<RwLock<HashMap<String, (StoredEmailCode, u64)>>>,
    memory_cooldowns: Arc<RwLock<HashMap<String, u64>>>,
    memory_ws_tickets: Arc<RwLock<HashMap<String, (i32, u64)>>>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl SessionStore {
    pub fn new(redis: Option<ConnectionManager>, refresh_expire_days: i64) -> Self {
        let ttl_seconds = (refresh_expire_days.max(1) as u64) * 24 * 60 * 60;
        Self {
            redis,
            ttl_seconds,
            memory_sessions: Arc::new(RwLock::new(HashMap::new())),
            memory_login_failures: Arc::new(RwLock::new(HashMap::new())),
            memory_email_codes: Arc::new(RwLock::new(HashMap::new())),
            memory_cooldowns: Arc::new(RwLock::new(HashMap::new())),
            memory_ws_tickets: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn refresh_sid(refresh_token: &str) -> &str {
        refresh_token
            .split_once('.')
            .map(|(sid, _)| sid)
            .unwrap_or("")
    }

    fn session_key(sid: &str) -> String {
        format!("auth:session:{sid}")
    }

    fn user_sessions_key(user_id: i32) -> String {
        format!("auth:user:{user_id}:sessions")
    }

    pub async fn create(&self, user_id: i32) -> Result<BrowserSession, SessionError> {
        let sid = random_urlsafe_token(24);
        let refresh_secret = random_urlsafe_token(48);
        let csrf_token = random_urlsafe_token(32);

        let payload = StoredSession {
            user_id,
            refresh_hash: sha256_hex(&refresh_secret),
            csrf_hash: sha256_hex(&csrf_token),
        };

        if let Some(mut conn) = self.redis.clone() {
            let raw = serde_json::to_string(&payload)
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
            let mut pipe = redis::pipe();
            pipe.atomic()
                .set_ex(Self::session_key(&sid), raw, self.ttl_seconds)
                .sadd(Self::user_sessions_key(user_id), &sid)
                .expire(Self::user_sessions_key(user_id), self.ttl_seconds as i64);
            pipe.query_async::<()>(&mut conn)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
        } else {
            let mut map = self.memory_sessions.write().await;
            let now = now_secs();
            map.retain(|_, (_, exp)| *exp > now);
            map.insert(sid.clone(), (payload, now + self.ttl_seconds));
        }

        Ok(BrowserSession {
            refresh_token: format!("{sid}.{refresh_secret}"),
            sid,
            user_id,
            csrf_token,
        })
    }

    async fn get_session(&self, sid: &str) -> Result<Option<StoredSession>, SessionError> {
        if sid.is_empty() {
            return Ok(None);
        }
        if let Some(mut conn) = self.redis.clone() {
            let raw: Option<String> = conn
                .get(Self::session_key(sid))
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
            match raw {
                Some(s) => serde_json::from_str(&s)
                    .map(Some)
                    .map_err(|e| SessionError::Unavailable(e.to_string())),
                None => Ok(None),
            }
        } else {
            let now = now_secs();
            let map = self.memory_sessions.read().await;
            Ok(map
                .get(sid)
                .and_then(|(s, exp)| if *exp > now { Some(s.clone()) } else { None }))
        }
    }

    pub async fn validate(&self, sid: &str, user_id: i32) -> Result<bool, SessionError> {
        Ok(self
            .get_session(sid)
            .await?
            .is_some_and(|s| s.user_id == user_id))
    }

    // Read-only lookup for the account check. Only rotate() can authorize a refresh.
    pub(crate) async fn session_owner(&self, sid: &str) -> Result<Option<i32>, SessionError> {
        Ok(self.get_session(sid).await?.map(|s| s.user_id))
    }

    pub async fn verify_csrf(&self, sid: &str, csrf_token: &str) -> Result<bool, SessionError> {
        if csrf_token.is_empty() {
            return Ok(false);
        }
        let Some(session) = self.get_session(sid).await? else {
            return Ok(false);
        };
        Ok(constant_time_eq(
            &session.csrf_hash,
            &sha256_hex(csrf_token),
        ))
    }

    /// Atomically rotates refresh token & CSRF token.
    /// If an older/replayed refresh token is presented, the entire session is revoked immediately.
    pub async fn rotate(&self, refresh_token: &str) -> Result<BrowserSession, SessionError> {
        let Some((sid, secret)) = refresh_token.split_once('.') else {
            return Err(SessionError::Invalid("invalid refresh token"));
        };
        if sid.is_empty() || secret.is_empty() {
            return Err(SessionError::Invalid("invalid refresh token"));
        }

        let new_refresh_secret = random_urlsafe_token(48);
        let new_csrf_token = random_urlsafe_token(32);
        let old_hash = sha256_hex(secret);
        let new_refresh_hash = sha256_hex(&new_refresh_secret);
        let new_csrf_hash = sha256_hex(&new_csrf_token);

        let user_id = if let Some(mut conn) = self.redis.clone() {
            let script = Script::new(
                r#"
                local raw = redis.call('GET', KEYS[1])
                if not raw then return 0 end
                local payload = cjson.decode(raw)
                if payload['refresh_hash'] ~= ARGV[1] then
                    redis.call('DEL', KEYS[1])
                    redis.call('SREM', 'auth:user:' .. payload['user_id'] .. ':sessions', ARGV[5])
                    return -1
                end
                payload['refresh_hash'] = ARGV[2]
                payload['csrf_hash'] = ARGV[3]
                redis.call('SETEX', KEYS[1], tonumber(ARGV[4]), cjson.encode(payload))
                redis.call('EXPIRE', 'auth:user:' .. payload['user_id'] .. ':sessions', tonumber(ARGV[4]))
                return tonumber(payload['user_id'])
                "#,
            );
            let res: i64 = script
                .key(Self::session_key(sid))
                .arg(&old_hash)
                .arg(&new_refresh_hash)
                .arg(&new_csrf_hash)
                .arg(self.ttl_seconds)
                .arg(sid)
                .invoke_async(&mut conn)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;

            match res {
                0 => return Err(SessionError::Invalid("invalid refresh token")),
                -1 => return Err(SessionError::ReplayDetected),
                uid => uid as i32,
            }
        } else {
            let mut map = self.memory_sessions.write().await;
            let now = now_secs();
            map.retain(|_, (_, exp)| *exp > now);
            let Some((existing, _)) = map.get(sid).cloned() else {
                return Err(SessionError::Invalid("invalid refresh token"));
            };
            if !constant_time_eq(&existing.refresh_hash, &old_hash) {
                map.remove(sid);
                return Err(SessionError::ReplayDetected);
            }
            let uid = existing.user_id;
            map.insert(
                sid.to_string(),
                (
                    StoredSession {
                        user_id: uid,
                        refresh_hash: new_refresh_hash,
                        csrf_hash: new_csrf_hash,
                    },
                    now + self.ttl_seconds,
                ),
            );
            uid
        };

        Ok(BrowserSession {
            sid: sid.to_string(),
            user_id,
            refresh_token: format!("{sid}.{new_refresh_secret}"),
            csrf_token: new_csrf_token,
        })
    }

    pub async fn revoke(&self, sid: &str) -> Result<(), SessionError> {
        if sid.is_empty() {
            return Ok(());
        }
        let existing = self.get_session(sid).await?;
        if let Some(mut conn) = self.redis.clone() {
            let mut pipe = redis::pipe();
            pipe.atomic().del(Self::session_key(sid));
            if let Some(s) = existing {
                pipe.srem(Self::user_sessions_key(s.user_id), sid);
            }
            pipe.query_async::<()>(&mut conn)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
        } else {
            self.memory_sessions.write().await.remove(sid);
        }
        Ok(())
    }

    pub async fn revoke_all(&self, user_id: i32) -> Result<(), SessionError> {
        if let Some(mut conn) = self.redis.clone() {
            let user_key = Self::user_sessions_key(user_id);
            let sids: Vec<String> = conn
                .smembers(&user_key)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
            let mut pipe = redis::pipe();
            pipe.atomic();
            for sid in sids {
                pipe.del(Self::session_key(&sid));
            }
            pipe.del(&user_key);
            pipe.query_async::<()>(&mut conn)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
        } else {
            self.memory_sessions
                .write()
                .await
                .retain(|_, (s, _)| s.user_id != user_id);
        }
        Ok(())
    }

    fn login_keys(identifier: &str, client_ip: &str) -> [String; 2] {
        let norm = identifier.trim().to_ascii_lowercase();
        let ip = if client_ip.is_empty() {
            "unknown"
        } else {
            client_ip
        };
        [
            format!("auth:login-fail:account:{}", sha256_hex(&norm)),
            format!("auth:login-fail:ip:{}", sha256_hex(ip)),
        ]
    }

    pub async fn login_retry_after(
        &self,
        identifier: &str,
        client_ip: &str,
    ) -> Result<u64, SessionError> {
        let now = now_secs();
        let keys = Self::login_keys(identifier, client_ip);
        if let Some(mut conn) = self.redis.clone() {
            let mut max_wait = 0u64;
            for key in keys {
                let blocked_until: Option<u64> = conn
                    .hget(&key, "blocked_until")
                    .await
                    .map_err(|e| SessionError::Unavailable(e.to_string()))?;
                if let Some(until) = blocked_until {
                    max_wait = max_wait.max(until.saturating_sub(now));
                }
            }
            Ok(max_wait)
        } else {
            let map = self.memory_login_failures.read().await;
            let mut max_wait = 0u64;
            for key in keys {
                if let Some(entry) = map.get(&key)
                    && entry.expires_at > now
                {
                    max_wait = max_wait.max(entry.blocked_until.saturating_sub(now));
                }
            }
            Ok(max_wait)
        }
    }

    pub async fn record_login_failure(
        &self,
        identifier: &str,
        client_ip: &str,
    ) -> Result<u64, SessionError> {
        let now = now_secs();
        let [account_key, ip_key] = Self::login_keys(identifier, client_ip);
        let mut max_delay = 0u64;

        // Relaxed account backoff (15 free attempts) and campus-NAT-friendly IP ceiling (60 free attempts)
        let calc_account_delay = |count: u32| -> u64 {
            match count {
                0..=14 => 0,
                15..=20 => 15,
                21..=30 => 60,
                _ => 180,
            }
        };
        let calc_ip_delay = |count: u32| -> u64 {
            match count {
                0..=59 => 0,
                60..=99 => 15,
                _ => 60,
            }
        };
        type DelayFn = fn(u32) -> u64;
        let items: [(String, DelayFn); 2] =
            [(account_key, calc_account_delay), (ip_key, calc_ip_delay)];

        if let Some(mut conn) = self.redis.clone() {
            for (key, delay_fn) in items {
                let count: u32 = conn
                    .hincr(&key, "count", 1)
                    .await
                    .map_err(|e| SessionError::Unavailable(e.to_string()))?;
                let delay = delay_fn(count);
                if delay > 0 {
                    let _: () = conn
                        .hset(&key, "blocked_until", now + delay)
                        .await
                        .map_err(|e| SessionError::Unavailable(e.to_string()))?;
                    max_delay = max_delay.max(delay);
                }
                let _: () = conn
                    .expire(&key, 900)
                    .await
                    .map_err(|e| SessionError::Unavailable(e.to_string()))?;
            }
        } else {
            let mut map = self.memory_login_failures.write().await;
            map.retain(|_, v| v.expires_at > now);
            for (key, delay_fn) in items {
                let entry = map.entry(key).or_insert(LoginFailureEntry {
                    count: 0,
                    blocked_until: 0,
                    expires_at: now + 900,
                });
                entry.count += 1;
                entry.expires_at = now + 900;
                let delay = delay_fn(entry.count);
                if delay > 0 {
                    entry.blocked_until = now + delay;
                    max_delay = max_delay.max(delay);
                }
            }
        }
        Ok(max_delay)
    }

    pub async fn clear_login_failures(
        &self,
        identifier: &str,
        client_ip: &str,
    ) -> Result<(), SessionError> {
        let keys = Self::login_keys(identifier, client_ip);
        if let Some(mut conn) = self.redis.clone() {
            for key in keys {
                let _: () = conn
                    .del(&key)
                    .await
                    .map_err(|e| SessionError::Unavailable(e.to_string()))?;
            }
        } else {
            let mut map = self.memory_login_failures.write().await;
            for key in keys {
                map.remove(&key);
            }
        }
        Ok(())
    }

    pub async fn email_code_cooldown(&self, key: &str) -> Result<u64, SessionError> {
        let cd_key = format!("email_code:cd:{key}");
        if let Some(mut conn) = self.redis.clone() {
            let ttl: i64 = conn
                .ttl(&cd_key)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
            Ok(ttl.max(0) as u64)
        } else {
            let now = now_secs();
            let map = self.memory_cooldowns.read().await;
            Ok(map.get(&cd_key).copied().unwrap_or(0).saturating_sub(now))
        }
    }

    pub async fn save_email_code(
        &self,
        key: &str,
        code: &str,
        expire_secs: u64,
        cooldown_secs: u64,
    ) -> Result<(), SessionError> {
        let code_key = format!("email_code:val:{key}");
        let cd_key = format!("email_code:cd:{key}");
        let stored = StoredEmailCode {
            code_hash: sha256_hex(code),
            attempts: 0,
        };

        if let Some(mut conn) = self.redis.clone() {
            let raw = serde_json::to_string(&stored)
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
            let mut pipe = redis::pipe();
            pipe.atomic()
                .set_ex(&code_key, raw, expire_secs)
                .set_ex(&cd_key, "1", cooldown_secs);
            pipe.query_async::<()>(&mut conn)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
        } else {
            let now = now_secs();
            self.memory_email_codes
                .write()
                .await
                .insert(code_key, (stored, now + expire_secs));
            self.memory_cooldowns
                .write()
                .await
                .insert(cd_key, now + cooldown_secs);
        }
        Ok(())
    }

    pub async fn verify_email_code(
        &self,
        key: &str,
        code: &str,
        max_attempts: u32,
    ) -> Result<CodeVerifyStatus, SessionError> {
        let code_key = format!("email_code:val:{key}");
        let candidate_hash = sha256_hex(code.trim());

        if let Some(mut conn) = self.redis.clone() {
            let raw: Option<String> = conn
                .get(&code_key)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
            let Some(raw) = raw else {
                return Ok(CodeVerifyStatus::Missing);
            };
            let mut stored: StoredEmailCode =
                serde_json::from_str(&raw).map_err(|e| SessionError::Unavailable(e.to_string()))?;
            if constant_time_eq(&stored.code_hash, &candidate_hash) {
                return Ok(CodeVerifyStatus::Ok);
            }
            stored.attempts += 1;
            if stored.attempts >= max_attempts {
                let _: () = conn
                    .del(&code_key)
                    .await
                    .map_err(|e| SessionError::Unavailable(e.to_string()))?;
                return Ok(CodeVerifyStatus::Locked);
            }
            let ttl: i64 = conn.ttl(&code_key).await.unwrap_or(60);
            let updated = serde_json::to_string(&stored)
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
            let _: () = conn
                .set_ex(&code_key, updated, ttl.max(1) as u64)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
            Ok(CodeVerifyStatus::Invalid)
        } else {
            let mut map = self.memory_email_codes.write().await;
            let now = now_secs();
            let Some((stored, exp)) = map.get_mut(&code_key) else {
                return Ok(CodeVerifyStatus::Missing);
            };
            if *exp <= now {
                map.remove(&code_key);
                return Ok(CodeVerifyStatus::Missing);
            }
            if constant_time_eq(&stored.code_hash, &candidate_hash) {
                return Ok(CodeVerifyStatus::Ok);
            }
            stored.attempts += 1;
            if stored.attempts >= max_attempts {
                map.remove(&code_key);
                return Ok(CodeVerifyStatus::Locked);
            }
            Ok(CodeVerifyStatus::Invalid)
        }
    }

    pub async fn consume_email_code(&self, key: &str) -> Result<(), SessionError> {
        let code_key = format!("email_code:val:{key}");
        if let Some(mut conn) = self.redis.clone() {
            let _: () = conn
                .del(&code_key)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
        } else {
            self.memory_email_codes.write().await.remove(&code_key);
        }
        Ok(())
    }

    pub async fn create_ws_ticket(&self, user_id: i32) -> Result<String, SessionError> {
        let ticket = random_urlsafe_token(32);
        let key = format!("auth:ws-ticket:{}", sha256_hex(&ticket));
        if let Some(mut conn) = self.redis.clone() {
            let _: () = conn
                .set_ex(&key, user_id, 60)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
        } else {
            self.memory_ws_tickets
                .write()
                .await
                .insert(key, (user_id, now_secs() + 60));
        }
        Ok(ticket)
    }

    pub async fn consume_ws_ticket(&self, ticket: &str) -> Result<Option<i32>, SessionError> {
        if ticket.is_empty() {
            return Ok(None);
        }
        let key = format!("auth:ws-ticket:{}", sha256_hex(ticket));
        if let Some(mut conn) = self.redis.clone() {
            let script = Script::new(
                r#"
                local v = redis.call('GET', KEYS[1])
                if not v then return nil end
                redis.call('DEL', KEYS[1])
                return v
                "#,
            );
            let uid: Option<i32> = script
                .key(&key)
                .invoke_async(&mut conn)
                .await
                .map_err(|e| SessionError::Unavailable(e.to_string()))?;
            Ok(uid)
        } else {
            let now = now_secs();
            let mut map = self.memory_ws_tickets.write().await;
            Ok(map
                .remove(&key)
                .and_then(|(uid, exp)| if exp > now { Some(uid) } else { None }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn refresh_rotation_detects_replay_and_revokes_session() {
        let store = SessionStore::new(None, 7);
        let s1 = store.create(101).await.unwrap();
        assert!(store.validate(&s1.sid, 101).await.unwrap());
        assert!(store.verify_csrf(&s1.sid, &s1.csrf_token).await.unwrap());

        // Legitimate rotation succeeds
        let s2 = store.rotate(&s1.refresh_token).await.unwrap();
        assert_eq!(s2.sid, s1.sid);
        assert_ne!(s2.refresh_token, s1.refresh_token);

        // Replaying old refresh token triggers replay detection & revokes session
        let replay = store.rotate(&s1.refresh_token).await;
        assert!(matches!(replay, Err(SessionError::ReplayDetected)));
        assert!(!store.validate(&s2.sid, 101).await.unwrap());
    }

    #[tokio::test]
    async fn email_code_locks_after_five_wrong_attempts() {
        let store = SessionStore::new(None, 7);
        store
            .save_email_code("register:a@b.com", "123456", 600, 60)
            .await
            .unwrap();

        for _ in 0..4 {
            let res = store
                .verify_email_code("register:a@b.com", "000000", 5)
                .await
                .unwrap();
            assert_eq!(res, CodeVerifyStatus::Invalid);
        }
        let locked = store
            .verify_email_code("register:a@b.com", "000000", 5)
            .await
            .unwrap();
        assert_eq!(locked, CodeVerifyStatus::Locked);

        // Even the real code now returns Missing because it was wiped
        let after = store
            .verify_email_code("register:a@b.com", "123456", 5)
            .await
            .unwrap();
        assert_eq!(after, CodeVerifyStatus::Missing);
    }

    #[tokio::test]
    async fn ws_ticket_is_single_use() {
        let store = SessionStore::new(None, 7);
        let ticket = store.create_ws_ticket(7).await.unwrap();
        assert_eq!(store.consume_ws_ticket(&ticket).await.unwrap(), Some(7));
        assert_eq!(store.consume_ws_ticket(&ticket).await.unwrap(), None);
    }
}
