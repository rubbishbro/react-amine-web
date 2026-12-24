use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::header,
    response::IntoResponse,
};
use moka::future::Cache;
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, Semaphore};
use utoipa::ToSchema;

use crate::{error::AppError, state::AppState};

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AnimeItem {
    pub id: Option<i64>,
    pub name: String,
    pub name_cn: String,
    pub image: String,
    pub url: String,
    pub air_date: String,
    pub score: Option<f64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AnimeWeekday {
    pub weekday_id: Option<i32>,
    pub weekday_cn: String,
    pub items: Vec<AnimeItem>,
}

#[derive(Debug, Deserialize)]
struct BangumiCalendarDay {
    weekday: Option<BangumiWeekday>,
    items: Option<Vec<BangumiSubject>>,
}

#[derive(Debug, Deserialize)]
struct BangumiWeekday {
    id: Option<i32>,
    cn: Option<String>,
    en: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BangumiSubject {
    id: Option<i64>,
    name: Option<String>,
    #[serde(alias = "nameCn")]
    name_cn: Option<String>,
    #[serde(alias = "airDate")]
    air_date: Option<String>,
    images: Option<BangumiImages>,
    rating: Option<BangumiRating>,
}

#[derive(Debug, Deserialize)]
struct BangumiImages {
    common: Option<String>,
    medium: Option<String>,
    large: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BangumiRating {
    score: Option<f64>,
}

#[derive(Deserialize)]
struct AnimecatResponse {
    ok: bool,
    data: Vec<BangumiCalendarDay>,
}

struct Schedule {
    days: Vec<AnimeWeekday>,
    covers: HashMap<i64, String>,
    loaded: Instant,
}

#[derive(Default)]
struct Snapshot {
    current: Option<Arc<Schedule>>,
    refresh_after: Option<Instant>,
}

type Cover = (&'static str, Bytes);

pub(crate) struct AnimeCache {
    snapshot: Mutex<Snapshot>,
    images: Cache<String, Cover>,
    downloads: Semaphore,
}

impl Default for AnimeCache {
    fn default() -> Self {
        Self {
            snapshot: Mutex::default(),
            images: Cache::builder()
                .max_capacity(48 * 1024 * 1024)
                .weigher(|_: &String, cover: &Cover| cover.1.len() as u32)
                .time_to_live(Duration::from_secs(12 * 3600))
                .build(),
            downloads: Semaphore::new(6),
        }
    }
}

// Accept only the cover paths issued by Bangumi. Never forward arbitrary URLs
// from calendar entries or query strings supplied by a browser.
fn original_cover(raw: &str) -> Option<String> {
    let url = Url::parse(raw).ok()?;
    let origin =
        if url.host_str() == Some("daily.animecat.top") && url.path() == "/api/open/v1/image" {
            let (_, source) = url.query_pairs().find(|(key, _)| key == "url")?;
            Url::parse(&source).ok()?
        } else {
            url
        };
    if origin.host_str() != Some("lain.bgm.tv")
        || !origin.path().starts_with("/pic/cover/")
        || !matches!(origin.scheme(), "http" | "https")
    {
        return None;
    }
    Some(format!("https://lain.bgm.tv{}", origin.path()))
}

fn schedule(mut raw: Vec<BangumiCalendarDay>) -> Option<Schedule> {
    raw.sort_by_key(|d| d.weekday.as_ref().and_then(|w| w.id));
    if raw.len() != 7
        || raw
            .iter()
            .enumerate()
            .any(|(i, d)| d.weekday.as_ref().and_then(|w| w.id) != Some((i + 1) as i32))
    {
        return None;
    }
    let mut covers = HashMap::new();
    let mut days = Vec::new();
    for day in raw {
        let weekday = day.weekday?;
        let mut items = Vec::new();
        for subject in day.items.unwrap_or_default() {
            let Some(id) = subject.id.filter(|id| *id > 0) else {
                continue;
            };
            let name = subject.name.unwrap_or_default();
            let name_cn = subject
                .name_cn
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| name.clone());
            if name_cn.is_empty() {
                continue;
            }
            let cover = subject.images.and_then(|im| {
                [im.large, im.common, im.medium]
                    .into_iter()
                    .flatten()
                    .find_map(|s| original_cover(&s))
            });
            let image = if let Some(cover) = cover {
                covers.insert(id, cover);
                format!("/api/v1/anime/covers/{id}")
            } else {
                String::new()
            };
            items.push(AnimeItem {
                id: Some(id),
                name,
                name_cn,
                image,
                url: format!("https://bgm.tv/subject/{id}"),
                air_date: subject.air_date.unwrap_or_default(),
                score: subject.rating.and_then(|r| r.score),
            });
        }
        days.push(AnimeWeekday {
            weekday_id: weekday.id,
            weekday_cn: weekday.cn.or(weekday.en).unwrap_or_default(),
            items,
        });
    }
    if days.iter().all(|day| day.items.is_empty()) {
        return None;
    }
    Some(Schedule {
        days,
        covers,
        loaded: Instant::now(),
    })
}

async fn fetch_calendar(state: &AppState, animecat: bool) -> Option<Schedule> {
    let (base, path) = if animecat {
        (&state.config.animecat_api_base, "weekly")
    } else {
        (&state.config.bangumi_api_base, "calendar")
    };
    if base.trim().is_empty() {
        return None;
    }
    let response = state
        .http_client
        .get(format!("{}/{path}", base.trim_end_matches('/')))
        .header("Accept", "application/json")
        .timeout(Duration::from_secs(7))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    if animecat {
        let body: AnimecatResponse = response.json().await.ok()?;
        if !body.ok {
            return None;
        }
        schedule(body.data)
    } else {
        schedule(response.json().await.ok()?)
    }
}

async fn current(state: &AppState) -> Result<Arc<Schedule>, AppError> {
    // One refresh per process, including when a stale calendar is served.
    let mut snapshot = state.anime.snapshot.lock().await;
    if snapshot
        .refresh_after
        .is_none_or(|next| Instant::now() >= next)
    {
        let fresh = match fetch_calendar(state, true).await {
            Some(days) => Some(days),
            None => fetch_calendar(state, false).await,
        };
        let retry = if let Some(days) = fresh {
            snapshot.current = Some(Arc::new(days));
            state.config.bangumi_cache_seconds.clamp(60, 86400)
        } else {
            tracing::warn!("Weekly anime sources unavailable");
            60
        };
        snapshot.refresh_after = Some(Instant::now() + Duration::from_secs(retry));
    }
    snapshot
        .current
        .clone()
        .filter(|v| v.loaded.elapsed() < Duration::from_secs(72 * 3600))
        .ok_or_else(|| AppError::ServiceUnavailable("新番放送表暂时无法更新，请稍后重试".into()))
}

#[utoipa::path(get, path = "/api/v1/anime/calendar", tag = "anime",
    responses((status = 200, description = "Weekly anime broadcast schedule (cached)", body = Vec<AnimeWeekday>)))]
pub async fn anime_calendar(
    State(state): State<AppState>,
) -> Result<Json<Vec<AnimeWeekday>>, AppError> {
    Ok(Json(current(&state).await?.days.clone()))
}

async fn download(state: &AppState, url: Url) -> Option<Cover> {
    const MAX_BYTES: usize = 4 * 1024 * 1024;
    let mut res = state
        .http_client
        .get(url)
        .timeout(Duration::from_secs(7))
        .send()
        .await
        .ok()?;
    if !res.status().is_success()
        || res
            .content_length()
            .is_some_and(|size| size > MAX_BYTES as u64)
    {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.ok()? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    let format = image::guess_format(&bytes).ok()?;
    let fallback_mime = match format {
        image::ImageFormat::Jpeg => "image/jpeg",
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::WebP => "image/webp",
        image::ImageFormat::Gif => "image/gif",
        _ => return None,
    };

    // Keep GIFs and already-compact covers as-is; downscale & compress oversized posters (e.g. 3.5MB raw)
    if format == image::ImageFormat::Gif || bytes.len() <= 120 * 1024 {
        return Some((fallback_mime, Bytes::from(bytes)));
    }

    let optimized = tokio::task::spawn_blocking(move || optimize_cover(bytes, fallback_mime))
        .await
        .ok()?;
    Some(optimized)
}

fn optimize_cover(bytes: Vec<u8>, fallback_mime: &'static str) -> Cover {
    let Ok(img) = image::load_from_memory(&bytes) else {
        return (fallback_mime, Bytes::from(bytes));
    };
    let resized = if img.width() > 640 || img.height() > 900 {
        img.resize(640, 900, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgb = resized.to_rgb8();
    let mut out = Vec::with_capacity(64 * 1024);
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 84);
    if enc.encode_image(&rgb).is_ok() && !out.is_empty() && out.len() < bytes.len() {
        return ("image/jpeg", Bytes::from(out));
    }
    (fallback_mime, Bytes::from(bytes))
}

async fn load_cover(state: &AppState, original: &str) -> Option<Cover> {
    let _permit = state.anime.downloads.acquire().await.ok()?;
    let base = state.config.animecat_api_base.trim_end_matches('/');
    if !base.is_empty()
        && let Ok(mut relay) = Url::parse(&format!("{base}/image"))
    {
        relay.query_pairs_mut().append_pair("url", original);
        if let Some(image) = download(state, relay).await {
            return Some(image);
        }
    }
    download(state, Url::parse(original).ok()?).await
}

#[utoipa::path(get, path = "/api/v1/anime/covers/{id}", tag = "anime",
    params(("id" = i64, Path, description = "Current subject ID")),
    responses((status = 200, description = "Cached JPEG, PNG, WebP or GIF poster", content_type = "image/*", body = [u8]),
              (status = 404, description = "No poster available")))]
pub async fn anime_cover(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let calendar = current(&state).await?;
    let missing = || AppError::NotFound("暂无封面".into());
    let original = calendar.covers.get(&id).ok_or_else(missing)?;
    let (mime, bytes) = state
        .anime
        .images
        .optionally_get_with(original.clone(), load_cover(&state, original))
        .await
        .ok_or_else(missing)?;
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (
                header::CACHE_CONTROL,
                "public, max-age=86400, stale-while-revalidate=86400, stale-if-error=86400",
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    ))
}
