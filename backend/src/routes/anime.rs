use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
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
    name_cn: Option<String>,
    url: Option<String>,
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

fn httpsify(value: String) -> String {
    if let Some(rest) = value.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        value
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/anime/calendar",
    tag = "anime",
    responses(
        (status = 200, description = "Weekly anime broadcast schedule (cached)", body = Vec<AnimeWeekday>)
    )
)]
pub async fn anime_calendar(
    State(state): State<AppState>,
) -> Result<Json<Vec<AnimeWeekday>>, AppError> {
    const CACHE_KEY: &str = "bangumi:calendar";
    if let Some(cached) = state.anime_calendar_cache.get(CACHE_KEY).await {
        return Ok(Json((*cached).clone()));
    }

    let url = format!(
        "{}/calendar",
        state.config.bangumi_api_base.trim_end_matches('/')
    );
    let raw: Vec<BangumiCalendarDay> = state
        .http_client
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| AppError::Upstream(e.to_string()))?
        .error_for_status()
        .map_err(|e| AppError::Upstream(e.to_string()))?
        .json()
        .await
        .map_err(|e| AppError::Upstream(e.to_string()))?;

    let days: Vec<AnimeWeekday> = raw
        .into_iter()
        .map(|day| {
            let weekday = day.weekday;
            let weekday_id = weekday.as_ref().and_then(|w| w.id);
            let weekday_cn = weekday.and_then(|w| w.cn.or(w.en)).unwrap_or_default();
            let items = day
                .items
                .unwrap_or_default()
                .into_iter()
                .map(|it| {
                    let name = it.name.unwrap_or_default();
                    let name_cn = it
                        .name_cn
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(ToOwned::to_owned)
                        .unwrap_or_else(|| name.clone());
                    let image = it
                        .images
                        .and_then(|im| im.large.or(im.common).or(im.medium))
                        .map(httpsify)
                        .unwrap_or_default();
                    let url = it.url.map(httpsify).unwrap_or_else(|| {
                        it.id
                            .map(|id| format!("https://bgm.tv/subject/{id}"))
                            .unwrap_or_default()
                    });
                    AnimeItem {
                        id: it.id,
                        name,
                        name_cn,
                        image,
                        url,
                        air_date: it.air_date.unwrap_or_default(),
                        score: it.rating.and_then(|r| r.score),
                    }
                })
                .collect();

            AnimeWeekday {
                weekday_id,
                weekday_cn,
                items,
            }
        })
        .collect();

    state
        .anime_calendar_cache
        .insert(CACHE_KEY.to_string(), Arc::new(days.clone()))
        .await;

    Ok(Json(days))
}
