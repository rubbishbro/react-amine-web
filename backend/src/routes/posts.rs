use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::sync::Arc;
use utoipa::{IntoParams, ToSchema};

use crate::{error::AppError, markdown::render_safe_html, state::AppState};

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PostAuthorSummary {
    pub id: i32,
    pub username: String,
    pub avatar_url: Option<String>,
    pub title: Option<String>,
    pub is_superuser: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PostPublic {
    pub id: i32,
    pub title: String,
    pub summary: Option<String>,
    pub content: String,
    pub content_html: String,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub is_published: bool,
    pub is_pinned: bool,
    pub pinned_at: Option<NaiveDateTime>,
    pub views: i32,
    pub likes: i32,
    pub favorites: i32,
    pub replies: i32,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub author: Option<PostAuthorSummary>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PostPage {
    pub items: Vec<PostPublic>,
    pub total: i64,
    pub skip: i64,
    pub limit: i64,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListPostsQuery {
    #[serde(default)]
    pub skip: i64,
    #[serde(default = "default_limit")]
    pub limit: i64,
    pub category: Option<String>,
}

fn default_limit() -> i64 {
    20
}

#[derive(Debug, FromRow)]
struct PostFeedRow {
    id: i32,
    title: String,
    summary: Option<String>,
    content: String,
    content_html: String,
    category: Option<String>,
    tags: Option<Vec<String>>,
    is_published: bool,
    is_pinned: bool,
    pinned_at: Option<NaiveDateTime>,
    views: i32,
    likes_count: i32,
    favorites_count: i32,
    comments_count: i32,
    created_at: NaiveDateTime,
    updated_at: NaiveDateTime,
    author_id: Option<i32>,
    author_username: Option<String>,
    author_avatar_url: Option<String>,
    author_title: Option<String>,
    author_is_superuser: Option<bool>,
}

impl From<PostFeedRow> for PostPublic {
    fn from(row: PostFeedRow) -> Self {
        let content_html = if row.content_html.is_empty() {
            render_safe_html(&row.content)
        } else {
            row.content_html
        };
        let author = match (row.author_id, row.author_username) {
            (Some(id), Some(username)) => Some(PostAuthorSummary {
                id,
                username,
                avatar_url: row.author_avatar_url,
                title: row.author_title,
                is_superuser: row.author_is_superuser.unwrap_or(false),
            }),
            _ => None,
        };
        Self {
            id: row.id,
            title: row.title,
            summary: row.summary,
            content: row.content,
            content_html,
            category: row.category,
            tags: row.tags.unwrap_or_default(),
            is_published: row.is_published,
            is_pinned: row.is_pinned,
            pinned_at: row.pinned_at,
            views: row.views,
            likes: row.likes_count,
            favorites: row.favorites_count,
            replies: row.comments_count,
            created_at: row.created_at,
            updated_at: row.updated_at,
            author,
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/posts",
    tag = "posts",
    params(ListPostsQuery),
    responses(
        (status = 200, description = "Paginated published posts", body = PostPage)
    )
)]
pub async fn list_posts(
    State(state): State<AppState>,
    Query(query): Query<ListPostsQuery>,
) -> Result<Json<PostPage>, AppError> {
    let skip = query.skip.clamp(0, 10_000);
    let limit = query.limit.clamp(1, 100);
    let category = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let cache_key = format!(
        "feed:{}:{}:{}",
        skip,
        limit,
        category.as_deref().unwrap_or("")
    );
    if let Some(cached) = state.feed_cache.get(&cache_key).await {
        return Ok(Json((*cached).clone()));
    }

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    // Single joined query using denormalized counters + composite index
    let rows = sqlx::query_as::<_, PostFeedRow>(
        r#"
        SELECT
            p.id, p.title, p.summary, p.content, p.content_html,
            p.category, p.tags, p.is_published, p.is_pinned, p.pinned_at,
            p.views, p.likes_count, p.favorites_count, p.comments_count,
            p.created_at, p.updated_at,
            u.id AS author_id,
            u.username AS author_username,
            u.avatar_url AS author_avatar_url,
            u.title AS author_title,
            u.is_superuser AS author_is_superuser
        FROM public.post p
        LEFT JOIN public."user" u ON u.id = p.author_id
        WHERE p.is_published = TRUE
          AND ($1::text IS NULL OR p.category = $1)
        ORDER BY p.is_pinned DESC, p.pinned_at DESC NULLS LAST, p.created_at DESC
        OFFSET $2 LIMIT $3
        "#,
    )
    .bind(category.as_deref())
    .bind(skip)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM public.post p
        WHERE p.is_published = TRUE
          AND ($1::text IS NULL OR p.category = $1)
        "#,
    )
    .bind(category.as_deref())
    .fetch_one(pool)
    .await?;

    let page = PostPage {
        items: rows.into_iter().map(PostPublic::from).collect(),
        total,
        skip,
        limit,
    };

    state
        .feed_cache
        .insert(cache_key, Arc::new(page.clone()))
        .await;
    Ok(Json(page))
}

#[utoipa::path(
    get,
    path = "/api/v1/posts/{id}",
    tag = "posts",
    params(
        ("id" = i32, Path, description = "Post ID")
    ),
    responses(
        (status = 200, description = "Published post detail", body = PostPublic),
        (status = 404, description = "Post not found")
    )
)]
pub async fn get_post(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> Result<Json<PostPublic>, AppError> {
    if id <= 0 {
        return Err(AppError::BadRequest("Invalid post id".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let row = sqlx::query_as::<_, PostFeedRow>(
        r#"
        UPDATE public.post p
        SET views = p.views + 1
        FROM (
            SELECT u.id AS uid, u.username, u.avatar_url, u.title, u.is_superuser
            FROM public."user" u
        ) author_sub
        WHERE p.id = $1 AND p.is_published = TRUE
          AND (p.author_id = author_sub.uid)
        RETURNING
            p.id, p.title, p.summary, p.content, p.content_html,
            p.category, p.tags, p.is_published, p.is_pinned, p.pinned_at,
            p.views, p.likes_count, p.favorites_count, p.comments_count,
            p.created_at, p.updated_at,
            author_sub.uid AS author_id,
            author_sub.username AS author_username,
            author_sub.avatar_url AS author_avatar_url,
            author_sub.title AS author_title,
            author_sub.is_superuser AS author_is_superuser
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    if let Some(row) = row {
        return Ok(Json(PostPublic::from(row)));
    }

    // Fallback when author_id is NULL
    let orphan = sqlx::query_as::<_, PostFeedRow>(
        r#"
        UPDATE public.post p
        SET views = p.views + 1
        WHERE p.id = $1 AND p.is_published = TRUE AND p.author_id IS NULL
        RETURNING
            p.id, p.title, p.summary, p.content, p.content_html,
            p.category, p.tags, p.is_published, p.is_pinned, p.pinned_at,
            p.views, p.likes_count, p.favorites_count, p.comments_count,
            p.created_at, p.updated_at,
            NULL::int AS author_id,
            NULL::text AS author_username,
            NULL::text AS author_avatar_url,
            NULL::text AS author_title,
            NULL::bool AS author_is_superuser
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Post not found".into()))?;

    Ok(Json(PostPublic::from(orphan)))
}
