use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::{
    auth_extract::UserRow,
    error::AppError,
    routes::{
        posts::{PostFeedRow, PostPublic},
        users::UserPublic,
    },
    state::AppState,
};

#[derive(Debug, Deserialize, IntoParams)]
pub struct SearchQuery {
    pub q: String,
    #[serde(default)]
    pub skip: i64,
    #[serde(default = "default_search_limit")]
    pub limit: i64,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct SearchAllQuery {
    pub q: String,
    #[serde(default = "default_post_limit")]
    pub post_limit: i64,
    #[serde(default = "default_user_limit")]
    pub user_limit: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SearchAllResponse {
    pub posts: Vec<PostPublic>,
    pub users: Vec<UserPublic>,
    pub query: String,
    pub is_tag_search: bool,
}

fn default_search_limit() -> i64 {
    30
}

fn default_post_limit() -> i64 {
    30
}

fn default_user_limit() -> i64 {
    10
}

fn escape_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

async fn query_posts(
    pool: &sqlx::PgPool,
    q: &str,
    skip: i64,
    limit: i64,
) -> Result<(Vec<PostPublic>, bool), sqlx::Error> {
    let trimmed = q.trim();
    if trimmed.is_empty() {
        return Ok((Vec::new(), false));
    }

    if let Some(raw_tag) = trimmed.strip_prefix('#') {
        let tag = raw_tag.trim();
        if tag.is_empty() {
            return Ok((Vec::new(), true));
        }
        // Uses GIN index ix_post_tags_gin via array containment (@>)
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
              AND p.tags @> ARRAY[$1]::varchar[]
            ORDER BY p.created_at DESC
            OFFSET $2 LIMIT $3
            "#,
        )
        .bind(tag)
        .bind(skip)
        .bind(limit)
        .fetch_all(pool)
        .await?;

        Ok((rows.into_iter().map(PostPublic::from).collect(), true))
    } else {
        let pattern = format!("%{}%", escape_like(trimmed));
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
              AND (p.title ILIKE $1 ESCAPE '\' OR p.content ILIKE $1 ESCAPE '\')
            ORDER BY p.created_at DESC
            OFFSET $2 LIMIT $3
            "#,
        )
        .bind(&pattern)
        .bind(skip)
        .bind(limit)
        .fetch_all(pool)
        .await?;

        Ok((rows.into_iter().map(PostPublic::from).collect(), false))
    }
}

async fn query_users(
    pool: &sqlx::PgPool,
    q: &str,
    skip: i64,
    limit: i64,
) -> Result<Vec<UserPublic>, sqlx::Error> {
    let trimmed = q.trim().trim_start_matches('#').trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let pattern = format!("%{}%", escape_like(trimmed));
    let rows = sqlx::query_as::<_, UserRow>(
        r#"
        SELECT id, email, username, "userSchool", "userClass",
               is_active, is_superuser, hashed_password, title,
               is_muted, is_banned, mute_count, ban_count,
               avatar_url, cover_url, bio, created_at, updated_at
        FROM public."user"
        WHERE is_active = TRUE
          AND is_banned = FALSE
          AND username ILIKE $1 ESCAPE '\'
        ORDER BY id DESC
        OFFSET $2 LIMIT $3
        "#,
    )
    .bind(&pattern)
    .bind(skip)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(UserPublic::from).collect())
}

#[utoipa::path(
    get,
    path = "/api/v1/search/posts",
    tag = "search",
    params(SearchQuery),
    responses(
        (status = 200, description = "Matching published posts", body = Vec<PostPublic>)
    )
)]
pub async fn search_posts(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<PostPublic>>, AppError> {
    if query.q.chars().count() > 100 {
        return Err(AppError::BadRequest("搜索词不能超过 100 字符".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let (posts, _) = query_posts(
        pool,
        &query.q,
        query.skip.clamp(0, 10_000),
        query.limit.clamp(1, 50),
    )
    .await?;
    Ok(Json(posts))
}

#[utoipa::path(
    get,
    path = "/api/v1/search/users",
    tag = "search",
    params(SearchQuery),
    responses(
        (status = 200, description = "Matching active users", body = Vec<UserPublic>)
    )
)]
pub async fn search_users(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<UserPublic>>, AppError> {
    if query.q.chars().count() > 100 {
        return Err(AppError::BadRequest("搜索词不能超过 100 字符".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let users = query_users(
        pool,
        &query.q,
        query.skip.clamp(0, 10_000),
        query.limit.clamp(1, 50),
    )
    .await?;
    Ok(Json(users))
}

#[utoipa::path(
    get,
    path = "/api/v1/search/all",
    tag = "search",
    params(SearchAllQuery),
    responses(
        (status = 200, description = "Combined posts and users search", body = SearchAllResponse)
    )
)]
pub async fn search_all(
    State(state): State<AppState>,
    Query(query): Query<SearchAllQuery>,
) -> Result<Json<SearchAllResponse>, AppError> {
    let trimmed = query.q.trim();
    if trimmed.chars().count() > 100 {
        return Err(AppError::BadRequest("搜索词不能超过 100 字符".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let ((posts, is_tag_search), users) = tokio::try_join!(
        query_posts(pool, trimmed, 0, query.post_limit.clamp(1, 50)),
        query_users(pool, trimmed, 0, query.user_limit.clamp(1, 50)),
    )?;

    Ok(Json(SearchAllResponse {
        posts,
        users,
        query: trimmed.to_string(),
        is_tag_search,
    }))
}
