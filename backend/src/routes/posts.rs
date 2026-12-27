use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::{collections::BTreeMap, sync::Arc};
use utoipa::{IntoParams, ToSchema};

use crate::{
    auth_extract::{AuthUser, OptionalAuthUser},
    error::AppError,
    markdown::render_safe_html,
    state::AppState,
};

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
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
    pub last_reply_at: Option<NaiveDateTime>,
    pub last_replier: Option<PostAuthorSummary>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CommunityPulse {
    pub today_posts: i64,
    pub total_users: i64,
    pub active_members: Vec<PostAuthorSummary>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PostPage {
    pub items: Vec<PostPublic>,
    pub total: i64,
    pub skip: i64,
    pub limit: i64,
    pub all_count: i64,
    pub category_counts: BTreeMap<String, i64>,
    pub pulse: Option<CommunityPulse>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct ListPostsQuery {
    #[serde(default)]
    pub skip: i64,
    #[serde(default = "default_limit")]
    pub limit: i64,
    pub category: Option<String>,
    pub author_id: Option<i32>,
    /// Sort strictly by publication date instead of prioritizing pinned posts.
    #[serde(default)]
    pub latest: bool,
    /// Sort order: "active" (latest reply bump), "latest" (newest published), or "hot".
    pub sort: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct GetPostQuery {
    #[serde(default = "default_true")]
    pub track_view: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PostCreateRequest {
    pub title: String,
    pub content: String,
    pub summary: Option<String>,
    pub category: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_true")]
    pub is_published: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PostUpdateRequest {
    pub title: Option<String>,
    pub content: Option<String>,
    pub summary: Option<String>,
    pub category: Option<String>,
    pub tags: Option<Vec<String>>,
    pub is_published: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MarkdownPreviewRequest {
    pub content: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MarkdownPreviewResponse {
    pub html: String,
}

fn default_limit() -> i64 {
    20
}

fn default_true() -> bool {
    true
}

#[derive(Debug, FromRow)]
pub(crate) struct PostFeedRow {
    pub id: i32,
    pub title: String,
    pub summary: Option<String>,
    pub content: String,
    pub content_html: String,
    pub category: Option<String>,
    pub tags: Option<Vec<String>>,
    pub is_published: bool,
    pub is_pinned: bool,
    pub pinned_at: Option<NaiveDateTime>,
    pub views: i32,
    pub likes_count: i32,
    pub favorites_count: i32,
    pub comments_count: i32,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
    pub author_id: Option<i32>,
    pub author_username: Option<String>,
    pub author_avatar_url: Option<String>,
    pub author_title: Option<String>,
    pub author_is_superuser: Option<bool>,
    pub last_reply_at: Option<NaiveDateTime>,
    pub last_replier_id: Option<i32>,
    pub last_replier_username: Option<String>,
    pub last_replier_avatar_url: Option<String>,
    pub last_replier_title: Option<String>,
    pub last_replier_is_superuser: Option<bool>,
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
        let last_replier = match (row.last_replier_id, row.last_replier_username) {
            (Some(id), Some(username)) => Some(PostAuthorSummary {
                id,
                username,
                avatar_url: row.last_replier_avatar_url,
                title: row.last_replier_title,
                is_superuser: row.last_replier_is_superuser.unwrap_or(false),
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
            last_reply_at: row.last_reply_at,
            last_replier,
        }
    }
}

fn sanitize_tags(tags: Vec<String>) -> Vec<String> {
    let mut cleaned = Vec::new();
    for raw in tags {
        let t = raw.trim().trim_start_matches('#').trim();
        if !t.is_empty() && t.chars().count() <= 32 && !cleaned.iter().any(|x| x == t) {
            cleaned.push(t.to_string());
            if cleaned.len() >= 10 {
                break;
            }
        }
    }
    cleaned
}

async fn fetch_post_public(
    pool: &sqlx::PgPool,
    id: i32,
) -> Result<Option<PostPublic>, sqlx::Error> {
    let row = sqlx::query_as::<_, PostFeedRow>(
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
            u.is_superuser AS author_is_superuser,
            lr.last_reply_at,
            lr.last_replier_id,
            lr.last_replier_username,
            lr.last_replier_avatar_url,
            lr.last_replier_title,
            lr.last_replier_is_superuser
        FROM public.post p
        LEFT JOIN public."user" u ON u.id = p.author_id
        LEFT JOIN LATERAL (
            SELECT
                c.created_at AS last_reply_at,
                ru.id AS last_replier_id,
                ru.username AS last_replier_username,
                ru.avatar_url AS last_replier_avatar_url,
                ru.title AS last_replier_title,
                ru.is_superuser AS last_replier_is_superuser
            FROM public.comment c
            LEFT JOIN public."user" ru ON ru.id = c.author_id
            WHERE c.post_id = p.id AND c.is_deleted = FALSE
            ORDER BY c.created_at DESC, c.id DESC
            LIMIT 1
        ) lr ON TRUE
        WHERE p.id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(PostPublic::from))
}

#[utoipa::path(
    post,
    path = "/api/v1/posts/preview",
    tag = "posts",
    request_body = MarkdownPreviewRequest,
    responses(
        (status = 200, description = "Server-rendered sanitized Markdown HTML", body = MarkdownPreviewResponse)
    )
)]
pub async fn preview_markdown(
    Json(payload): Json<MarkdownPreviewRequest>,
) -> Result<Json<MarkdownPreviewResponse>, AppError> {
    if payload.content.len() > 200_000 {
        return Err(AppError::BadRequest("内容过长".into()));
    }
    Ok(Json(MarkdownPreviewResponse {
        html: render_safe_html(&payload.content),
    }))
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
    let skip = query.skip.max(0);
    let limit = query.limit.clamp(1, 100);
    let category = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let sort_mode = if query.latest {
        "latest"
    } else {
        match query.sort.as_deref().map(str::trim) {
            Some("active") => "active",
            Some("hot") => "hot",
            _ => "latest",
        }
    };

    let cache_key = format!(
        "feed:{}:{}:{}:{:?}:{}:{}",
        skip,
        limit,
        category.as_deref().unwrap_or(""),
        query.author_id,
        query.latest,
        sort_mode
    );
    if let Some(cached) = state.feed_cache.get(&cache_key).await {
        return Ok(Json((*cached).clone()));
    }

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let order_clause = match sort_mode {
        "active" => {
            "CASE WHEN NOT $5 THEN p.is_pinned END DESC, \
             CASE WHEN NOT $5 THEN p.pinned_at END DESC NULLS LAST, \
             COALESCE(lr.last_reply_at, p.created_at) DESC, p.id DESC"
        }
        "hot" => {
            "CASE WHEN NOT $5 THEN p.is_pinned END DESC, \
             CASE WHEN NOT $5 THEN p.pinned_at END DESC NULLS LAST, \
             (p.comments_count * 4 + p.likes_count * 2 + p.favorites_count * 2 + LEAST(p.views / 15, 30)) DESC, \
             COALESCE(lr.last_reply_at, p.created_at) DESC, p.id DESC"
        }
        _ => {
            "CASE WHEN NOT $5 THEN p.is_pinned END DESC, \
             CASE WHEN NOT $5 THEN p.pinned_at END DESC NULLS LAST, \
             p.created_at DESC, p.id DESC"
        }
    };

    let sql = format!(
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
            u.is_superuser AS author_is_superuser,
            lr.last_reply_at,
            lr.last_replier_id,
            lr.last_replier_username,
            lr.last_replier_avatar_url,
            lr.last_replier_title,
            lr.last_replier_is_superuser
        FROM public.post p
        LEFT JOIN public."user" u ON u.id = p.author_id
        LEFT JOIN LATERAL (
            SELECT
                c.created_at AS last_reply_at,
                ru.id AS last_replier_id,
                ru.username AS last_replier_username,
                ru.avatar_url AS last_replier_avatar_url,
                ru.title AS last_replier_title,
                ru.is_superuser AS last_replier_is_superuser
            FROM public.comment c
            LEFT JOIN public."user" ru ON ru.id = c.author_id
            WHERE c.post_id = p.id AND c.is_deleted = FALSE
            ORDER BY c.created_at DESC, c.id DESC
            LIMIT 1
        ) lr ON TRUE
        WHERE p.is_published = TRUE
          AND ($1::text IS NULL OR p.category = $1)
          AND ($2::int IS NULL OR p.author_id = $2)
        ORDER BY {order_clause}
        OFFSET $3 LIMIT $4
        "#
    );

    let rows = sqlx::query_as::<_, PostFeedRow>(&sql)
        .bind(category.as_deref())
        .bind(query.author_id)
        .bind(skip)
        .bind(limit)
        .bind(query.latest)
        .fetch_all(pool)
        .await?;

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM public.post p
        WHERE p.is_published = TRUE
          AND ($1::text IS NULL OR p.category = $1)
          AND ($2::int IS NULL OR p.author_id = $2)
        "#,
    )
    .bind(category.as_deref())
    .bind(query.author_id)
    .fetch_one(pool)
    .await?;

    let mut category_counts = BTreeMap::new();
    let mut all_count = total;
    let mut pulse = None;
    if query.author_id.is_none() {
        let grouped: Vec<(Option<String>, i64)> = sqlx::query_as(
            r#"
            SELECT p.category, COUNT(*)
            FROM public.post p
            WHERE p.is_published = TRUE
            GROUP BY p.category
            "#,
        )
        .fetch_all(pool)
        .await?;
        let mut sum = 0_i64;
        for (cat, cnt) in grouped {
            sum += cnt;
            if let Some(name) = cat.filter(|s| !s.is_empty()) {
                category_counts.insert(name, cnt);
            }
        }
        all_count = sum;

        let today_posts: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM public.post WHERE is_published = TRUE AND created_at >= CURRENT_DATE",
        )
        .fetch_one(pool)
        .await?;

        let total_users: i64 = sqlx::query_scalar(
            r#"SELECT COUNT(*) FROM public."user" WHERE is_active = TRUE AND is_banned = FALSE"#,
        )
        .fetch_one(pool)
        .await?;

        let active_members = sqlx::query_as::<_, PostAuthorSummary>(
            r#"
            WITH recent_activity AS (
                SELECT author_id AS user_id, MAX(created_at) AS last_at
                FROM public.post
                WHERE is_published = TRUE AND author_id IS NOT NULL
                GROUP BY author_id
                UNION ALL
                SELECT author_id AS user_id, MAX(created_at) AS last_at
                FROM public.comment
                WHERE is_deleted = FALSE
                GROUP BY author_id
            ),
            ranked AS (
                SELECT user_id, MAX(last_at) AS last_at
                FROM recent_activity
                GROUP BY user_id
            )
            SELECT u.id, u.username, u.avatar_url, u.title, u.is_superuser
            FROM ranked r
            JOIN public."user" u ON u.id = r.user_id
            WHERE u.is_active = TRUE AND u.is_banned = FALSE
            ORDER BY r.last_at DESC, u.id DESC
            LIMIT 8
            "#,
        )
        .fetch_all(pool)
        .await?;

        pulse = Some(CommunityPulse {
            today_posts,
            total_users,
            active_members,
        });
    }

    let page = PostPage {
        items: rows.into_iter().map(PostPublic::from).collect(),
        total,
        skip,
        limit,
        all_count,
        category_counts,
        pulse,
    };

    if skip == 0 || skip < total {
        state
            .feed_cache
            .insert(cache_key, Arc::new(page.clone()))
            .await;
    }
    Ok(Json(page))
}

#[utoipa::path(
    post,
    path = "/api/v1/posts",
    tag = "posts",
    request_body = PostCreateRequest,
    responses(
        (status = 201, description = "Post created", body = PostPublic),
        (status = 403, description = "User is muted")
    )
)]
pub async fn create_post(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(payload): Json<PostCreateRequest>,
) -> Result<(StatusCode, Json<PostPublic>), AppError> {
    if user.is_muted {
        return Err(AppError::Forbidden("您已被禁言，无法发布帖子".into()));
    }
    let title = payload.title.trim();
    let content = payload.content.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(AppError::BadRequest(
            "标题长度须在 1 到 200 字符之间".into(),
        ));
    }
    if content.is_empty() || content.len() > 200_000 {
        return Err(AppError::BadRequest("正文不能为空且不能超过 200KB".into()));
    }

    let summary = payload
        .summary
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(300).collect::<String>());
    let category = payload
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(40).collect::<String>());
    let tags = sanitize_tags(payload.tags);
    let content_html = render_safe_html(content);

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let post_id: i32 = sqlx::query_scalar(
        r#"
        INSERT INTO public.post (
            title, content, content_html, summary, category, tags,
            is_published, author_id, views, is_pinned,
            likes_count, favorites_count, comments_count,
            created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 0, FALSE, 0, 0, 0, NOW(), NOW())
        RETURNING id
        "#,
    )
    .bind(title)
    .bind(content)
    .bind(&content_html)
    .bind(summary.as_deref())
    .bind(category.as_deref())
    .bind(&tags)
    .bind(payload.is_published)
    .bind(user.id)
    .fetch_one(pool)
    .await?;

    // Fan-out system notifications to active followers when published
    if payload.is_published {
        let notif_content = format!("{} 发布了新帖《{}》", user.username, title)
            .chars()
            .take(300)
            .collect::<String>();
        let _ = sqlx::query(
            r#"
            INSERT INTO public.notification (recipient_id, sender_id, type, post_id, content, is_read, created_at)
            SELECT u.id, $1, 'SYSTEM'::public.notificationtype, $2, $3, FALSE, NOW()
            FROM public.user_relation r
            JOIN public."user" u ON u.id = r.from_user_id
            WHERE r.to_user_id = $1
              AND r.relation_type = 'FOLLOW'::public.relationtype
              AND u.is_active = TRUE
              AND u.is_banned = FALSE
            "#,
        )
        .bind(user.id)
        .bind(post_id)
        .bind(&notif_content)
        .execute(pool)
        .await;
    }

    state.feed_cache.invalidate_all();

    let post = fetch_post_public(pool, post_id)
        .await?
        .ok_or_else(|| AppError::Internal("Created post disappeared".into()))?;
    Ok((StatusCode::CREATED, Json(post)))
}

#[utoipa::path(
    get,
    path = "/api/v1/posts/{id}",
    tag = "posts",
    params(
        ("id" = i32, Path, description = "Post ID"),
        GetPostQuery
    ),
    responses(
        (status = 200, description = "Post detail", body = PostPublic),
        (status = 404, description = "Post not found")
    )
)]
pub async fn get_post(
    State(state): State<AppState>,
    OptionalAuthUser(viewer): OptionalAuthUser,
    Path(id): Path<i32>,
    Query(query): Query<GetPostQuery>,
) -> Result<Json<PostPublic>, AppError> {
    if id <= 0 {
        return Err(AppError::BadRequest("Invalid post id".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let mut post = fetch_post_public(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("Post not found".into()))?;

    if !post.is_published {
        let can_view = viewer
            .as_ref()
            .is_some_and(|u| u.is_superuser || post.author.as_ref().is_some_and(|a| a.id == u.id));
        if !can_view {
            return Err(AppError::NotFound("Post not found".into()));
        }
    } else if query.track_view {
        let new_views: i32 = sqlx::query_scalar(
            "UPDATE public.post SET views = views + 1 WHERE id = $1 RETURNING views",
        )
        .bind(id)
        .fetch_one(pool)
        .await?;
        post.views = new_views;
    }

    Ok(Json(post))
}

#[utoipa::path(
    put,
    path = "/api/v1/posts/{id}",
    tag = "posts",
    params(
        ("id" = i32, Path, description = "Post ID")
    ),
    request_body = PostUpdateRequest,
    responses(
        (status = 200, description = "Post updated", body = PostPublic),
        (status = 403, description = "Not enough permissions"),
        (status = 404, description = "Post not found")
    )
)]
pub async fn update_post(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<i32>,
    Json(payload): Json<PostUpdateRequest>,
) -> Result<Json<PostPublic>, AppError> {
    if id <= 0 {
        return Err(AppError::BadRequest("Invalid post id".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let existing = fetch_post_public(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("Post not found".into()))?;

    if !user.is_superuser && existing.author.as_ref().map(|a| a.id) != Some(user.id) {
        return Err(AppError::Forbidden("Not enough permissions".into()));
    }

    let title = match payload.title {
        Some(t) => {
            let trimmed = t.trim().to_string();
            if trimmed.is_empty() || trimmed.chars().count() > 200 {
                return Err(AppError::BadRequest(
                    "标题长度须在 1 到 200 字符之间".into(),
                ));
            }
            trimmed
        }
        None => existing.title,
    };

    let (content, content_html) = match payload.content {
        Some(c) => {
            let trimmed = c.trim().to_string();
            if trimmed.is_empty() || trimmed.len() > 200_000 {
                return Err(AppError::BadRequest("正文不能为空且不能超过 200KB".into()));
            }
            let html = render_safe_html(&trimmed);
            (trimmed, html)
        }
        None => (existing.content, existing.content_html),
    };

    let summary = match payload.summary {
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.chars().take(300).collect::<String>())
            }
        }
        None => existing.summary,
    };

    let category = match payload.category {
        Some(c) => {
            let trimmed = c.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.chars().take(40).collect::<String>())
            }
        }
        None => existing.category,
    };

    let tags = match payload.tags {
        Some(t) => sanitize_tags(t),
        None => existing.tags,
    };
    let is_published = payload.is_published.unwrap_or(existing.is_published);

    sqlx::query(
        r#"
        UPDATE public.post
        SET title = $1,
            content = $2,
            content_html = $3,
            summary = $4,
            category = $5,
            tags = $6,
            is_published = $7,
            updated_at = NOW()
        WHERE id = $8
        "#,
    )
    .bind(&title)
    .bind(&content)
    .bind(&content_html)
    .bind(summary.as_deref())
    .bind(category.as_deref())
    .bind(&tags)
    .bind(is_published)
    .bind(id)
    .execute(pool)
    .await?;

    state.feed_cache.invalidate_all();

    let updated = fetch_post_public(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("Post not found".into()))?;
    Ok(Json(updated))
}

#[utoipa::path(
    delete,
    path = "/api/v1/posts/{id}",
    tag = "posts",
    params(
        ("id" = i32, Path, description = "Post ID")
    ),
    responses(
        (status = 200, description = "Post deleted", body = PostPublic),
        (status = 403, description = "Not enough permissions"),
        (status = 404, description = "Post not found")
    )
)]
pub async fn delete_post(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<i32>,
) -> Result<Json<PostPublic>, AppError> {
    if id <= 0 {
        return Err(AppError::BadRequest("Invalid post id".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let snapshot = fetch_post_public(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("Post not found".into()))?;

    if !user.is_superuser && snapshot.author.as_ref().map(|a| a.id) != Some(user.id) {
        return Err(AppError::Forbidden("Not enough permissions".into()));
    }

    let mut tx = pool.begin().await?;
    sqlx::query(
        "DELETE FROM public.comment_like WHERE comment_id IN (SELECT id FROM public.comment WHERE post_id = $1)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE public.comment SET parent_id = NULL WHERE post_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM public.comment WHERE post_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM public.interaction WHERE post_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM public.post WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    state.feed_cache.invalidate_all();
    Ok(Json(snapshot))
}

async fn set_pin_state(
    state: &AppState,
    user_is_superuser: bool,
    id: i32,
    pinned: bool,
) -> Result<Json<PostPublic>, AppError> {
    if !user_is_superuser {
        return Err(AppError::Forbidden("没有管理员权限".into()));
    }
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let exists: Option<i32> = sqlx::query_scalar("SELECT id FROM public.post WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    if exists.is_none() {
        return Err(AppError::NotFound("Post not found".into()));
    }

    if pinned {
        sqlx::query(
            "UPDATE public.post SET is_pinned = TRUE, pinned_at = COALESCE(pinned_at, NOW()) WHERE id = $1",
        )
        .bind(id)
        .execute(pool)
        .await?;
    } else {
        sqlx::query("UPDATE public.post SET is_pinned = FALSE, pinned_at = NULL WHERE id = $1")
            .bind(id)
            .execute(pool)
            .await?;
    }

    state.feed_cache.invalidate_all();
    let updated = fetch_post_public(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound("Post not found".into()))?;
    Ok(Json(updated))
}

#[utoipa::path(
    post,
    path = "/api/v1/posts/{id}/pin",
    tag = "posts",
    params(("id" = i32, Path, description = "Post ID")),
    responses(
        (status = 200, description = "Post pinned", body = PostPublic),
        (status = 403, description = "Admin required")
    )
)]
pub async fn pin_post(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<i32>,
) -> Result<Json<PostPublic>, AppError> {
    set_pin_state(&state, user.is_superuser, id, true).await
}

#[utoipa::path(
    delete,
    path = "/api/v1/posts/{id}/pin",
    tag = "posts",
    params(("id" = i32, Path, description = "Post ID")),
    responses(
        (status = 200, description = "Post unpinned", body = PostPublic),
        (status = 403, description = "Admin required")
    )
)]
pub async fn unpin_post(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<i32>,
) -> Result<Json<PostPublic>, AppError> {
    set_pin_state(&state, user.is_superuser, id, false).await
}
