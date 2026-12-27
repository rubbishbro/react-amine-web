use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::collections::BTreeMap;
use utoipa::{IntoParams, ToSchema};

use crate::markdown::render_safe_html;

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
    pub online_count: i64,
    pub online_user_ids: Vec<i32>,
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

pub(super) fn sanitize_tags(tags: Vec<String>) -> Vec<String> {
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
