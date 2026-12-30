use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use crate::{config::AppConfig, error::AppError, state::AppState};
use reqwest::{Client, Url};

/// Server-provided presets (including explicitly approved local gateways) use the
/// existing client. Admin-entered endpoints must be public HTTPS services.
pub(super) fn custom_url(cfg: &AppConfig, base: &str) -> Result<Option<Url>, AppError> {
    if super::allowed_urls(cfg).iter().any(|s| s == base) {
        return Ok(None);
    }
    public_url(base).map(Some)
}

// Player-supplied endpoints never inherit admin-only local gateway exceptions.
pub(crate) fn public_url(base: &str) -> Result<Url, AppError> {
    let invalid = || {
        AppError::BadRequest(
            "请填写公网 HTTPS 域名和 API 基础路径，不含账号、查询参数或片段".into(),
        )
    };
    if base.len() > 2048
        || !base.starts_with("https://")
        || base.contains(['\\', '?', '#'])
        || base.contains(char::is_whitespace)
        || base.contains(char::is_control)
    {
        return Err(invalid());
    }
    let url = Url::parse(base).map_err(|_| invalid())?;
    let host = url.domain().ok_or_else(invalid)?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.port() == Some(0)
        || !host.contains('.')
        || host.ends_with('.')
        || host.contains("..")
        || matches!(
            host.rsplit('.').next(),
            Some("local" | "localhost" | "internal" | "invalid")
        )
    {
        return Err(invalid());
    }
    Ok(url)
}

// Exclude private, shared, link-local, documentation and special-use networks.
// IPv6 is limited to global unicast, excluding transition and reserved prefixes.
fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..=127).contains(&b))
                || (a == 198 && matches!(b, 18 | 19))
                || matches!((a, b, c), (192, 0, 0) | (192, 88, 99)))
        }
        IpAddr::V6(ip) => {
            let [a, b, ..] = ip.segments();
            (0x2000..=0x3fff).contains(&a)
                && a != 0x2002
                && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
                && !(a == 0x3fff && b < 0x1000)
        }
    }
}

pub(super) async fn addresses(url: &Url) -> Result<Vec<SocketAddr>, AppError> {
    let failed = || AppError::BadRequest("无法解析自定义服务商的域名，请检查 API 地址".into());
    let host = url.domain().ok_or_else(failed)?;
    let resolved = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::net::lookup_host((host, url.port().unwrap_or(443))),
    )
    .await
    .map_err(|_| failed())?
    .map_err(|_| failed())?
    .collect::<Vec<_>>();
    if resolved.is_empty() || resolved.iter().any(|addr| !public_ip(addr.ip())) {
        return Err(AppError::BadRequest(
            "自定义服务商必须解析到公网地址".into(),
        ));
    }
    Ok(resolved)
}

pub(super) async fn client(state: &AppState, base: &str) -> Result<Client, AppError> {
    let Some(url) = custom_url(&state.config, base)? else {
        return Ok(state.mascot_client.clone());
    };
    public_client(&url).await
}

pub(crate) async fn public_client(url: &Url) -> Result<Client, AppError> {
    // Pin this request to the exact checked answers, retaining the TLS hostname.
    let resolved = addresses(url).await?;
    AppState::mascot_client_builder()
        .https_only(true)
        .no_proxy()
        .resolve_to_addrs(url.domain().expect("validated provider domain"), &resolved)
        .build()
        .map_err(|_| AppError::ServiceUnavailable("无法初始化自定义服务商".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_endpoints_require_a_public_https_domain() {
        let mut cfg = AppConfig::from_env();
        cfg.llm_base_url = super::super::PROVIDERS[0].into();
        cfg.llm_allowed_base_urls.clear();
        for base in [
            "http://api.example.com/v1",
            "https://user:pwd@api.example.com/v1",
            "https://api.example.com/v1?key=value",
            "https://api.example.com/v1#fragment",
            "https://localhost:8080",
            "https://service.local",
            "https://127.0.0.1",
            "https://[::1]",
            "https://0x7f000001",
            "https://api.example.com:0",
        ] {
            assert!(custom_url(&cfg, base).is_err(), "{base}");
        }
        assert!(
            custom_url(&cfg, "https://api.example.com/gateway/v1")
                .unwrap()
                .is_some()
        );
        assert!(custom_url(&cfg, &cfg.llm_base_url).unwrap().is_none());
    }

    #[test]
    fn only_public_destinations() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "100.64.0.2",
            "169.254.169.254",
            "192.168.1.3",
            "198.18.0.1",
            "224.0.0.1",
            "::1",
            "::ffff:127.0.0.1",
            "fd00::1",
            "fe80::1",
            "2001:db8::1",
            "2002::1",
        ] {
            assert!(!public_ip(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "2606:4700:4700::1111"] {
            assert!(public_ip(ip.parse().unwrap()), "{ip}");
        }
    }
}
