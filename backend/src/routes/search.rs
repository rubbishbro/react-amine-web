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
    #[serde(default)]
    pub post_skip: i64,
    #[serde(default)]
    pub user_skip: i64,
    #[serde(default = "default_post_limit")]
    pub post_limit: i64,
    #[serde(default = "default_user_limit")]
    pub user_limit: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SearchAllResponse {
    pub post_total: i64,
    pub user_total: i64,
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

const MATCH_USERS: &str = r#"is_active AND NOT is_banned AND username ILIKE $1 ESCAPE '\'"#;

// SQL fragments are constants. Search terms are always bound, including for counts.
fn post_filter(q: &str) -> Option<(&'static str, String)> {
    let q = q.trim();
    if let Some(tag) = q.strip_prefix('#') {
        let tag = tag.trim();
        return (!tag.is_empty()).then(|| ("p.tags @> ARRAY[$1]::varchar[]", tag.to_owned()));
    }
    (!q.is_empty()).then(|| {
        (
            r#"(p.title ILIKE $1 ESCAPE '\' OR p.content ILIKE $1 ESCAPE '\')"#,
            format!("%{}%", escape_like(q)),
        )
    })
}

fn user_pattern(q: &str) -> Option<String> {
    let term = q.trim().trim_start_matches('#').trim();
    (!term.is_empty()).then(|| format!("%{}%", escape_like(term)))
}

async fn query_posts(
    pool: &sqlx::PgPool,
    q: &str,
    skip: i64,
    limit: i64,
) -> Result<Vec<PostPublic>, sqlx::Error> {
    let Some((predicate, value)) = post_filter(q) else {
        return Ok(Vec::new());
    };
    let sql = format!(
        r#"
        SELECT p.id, p.title, p.summary, p.content, p.content_html,
               p.category, p.tags, p.is_published, p.is_pinned, p.pinned_at,
               p.views, p.likes_count, p.favorites_count, p.comments_count,
               p.created_at, p.updated_at, u.id AS author_id,
               u.username AS author_username, u.avatar_url AS author_avatar_url,
               u.title AS author_title, u.is_superuser AS author_is_superuser,
               NULL::timestamp AS last_reply_at,
               NULL::int AS last_replier_id,
               NULL::text AS last_replier_username,
               NULL::text AS last_replier_avatar_url,
               NULL::text AS last_replier_title,
               NULL::bool AS last_replier_is_superuser
        FROM public.post p
        LEFT JOIN public."user" u ON u.id = p.author_id
        WHERE p.is_published AND {predicate}
        ORDER BY p.created_at DESC, p.id DESC
        OFFSET $2 LIMIT $3
    "#
    );
    let rows = sqlx::query_as::<_, PostFeedRow>(&sql)
        .bind(value)
        .bind(skip)
        .bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(PostPublic::from).collect())
}

async fn query_users(
    pool: &sqlx::PgPool,
    q: &str,
    skip: i64,
    limit: i64,
) -> Result<Vec<UserPublic>, sqlx::Error> {
    let Some(pattern) = user_pattern(q) else {
        return Ok(Vec::new());
    };
    let sql = format!(
        r#"
        SELECT id, email, username, "userSchool", "userClass",
               is_active, is_superuser, hashed_password, title,
               is_muted, is_banned, mute_count, ban_count,
               avatar_url, cover_url, bio, created_at, updated_at
        FROM public."user" WHERE {MATCH_USERS}
        ORDER BY id DESC OFFSET $2 LIMIT $3
    "#
    );
    let rows = sqlx::query_as::<_, UserRow>(&sql)
        .bind(pattern)
        .bind(skip)
        .bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(UserPublic::from).collect())
}

async fn post_count(pool: &sqlx::PgPool, q: &str) -> Result<i64, sqlx::Error> {
    let Some((predicate, value)) = post_filter(q) else {
        return Ok(0);
    };
    sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM public.post p WHERE p.is_published AND {predicate}"
    ))
    .bind(value)
    .fetch_one(pool)
    .await
}

async fn user_count(pool: &sqlx::PgPool, q: &str) -> Result<i64, sqlx::Error> {
    let Some(pattern) = user_pattern(q) else {
        return Ok(0);
    };
    sqlx::query_scalar(&format!(
        r#"SELECT COUNT(*) FROM public."user" WHERE {MATCH_USERS}"#
    ))
    .bind(pattern)
    .fetch_one(pool)
    .await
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

    let posts = query_posts(pool, &query.q, query.skip.max(0), query.limit.clamp(1, 50)).await?;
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

    let users = query_users(pool, &query.q, query.skip.max(0), query.limit.clamp(1, 50)).await?;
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

    let (posts, users, post_total, user_total) = tokio::try_join!(
        query_posts(
            pool,
            trimmed,
            query.post_skip.max(0),
            query.post_limit.clamp(1, 50)
        ),
        query_users(
            pool,
            trimmed,
            query.user_skip.max(0),
            query.user_limit.clamp(1, 50)
        ),
        post_count(pool, trimmed),
        user_count(pool, trimmed),
    )?;

    Ok(Json(SearchAllResponse {
        posts,
        users,
        query: trimmed.to_string(),
        is_tag_search: trimmed.starts_with('#'),
        post_total,
        user_total,
    }))
}
