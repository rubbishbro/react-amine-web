use std::collections::BTreeMap;

use super::models::{CommunityPulse, PostAuthorSummary, PostFeedRow, PostPublic};

const POST_FEED_SELECT: &str = r#"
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
"#;

pub(super) async fn fetch_post_public(
    pool: &sqlx::PgPool,
    id: i32,
) -> Result<Option<PostPublic>, sqlx::Error> {
    let sql = format!("{POST_FEED_SELECT} WHERE p.id = $1");
    let row = sqlx::query_as::<_, PostFeedRow>(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(PostPublic::from))
}

pub(super) async fn fetch_post_feed(
    pool: &sqlx::PgPool,
    category: Option<&str>,
    author_id: Option<i32>,
    skip: i64,
    limit: i64,
    latest: bool,
    sort_mode: &str,
) -> Result<Vec<PostPublic>, sqlx::Error> {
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
        {POST_FEED_SELECT}
        WHERE p.is_published = TRUE
          AND ($1::text IS NULL OR p.category = $1)
          AND ($2::int IS NULL OR p.author_id = $2)
        ORDER BY {order_clause}
        OFFSET $3 LIMIT $4
        "#
    );

    let rows = sqlx::query_as::<_, PostFeedRow>(&sql)
        .bind(category)
        .bind(author_id)
        .bind(skip)
        .bind(limit)
        .bind(latest)
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(PostPublic::from).collect())
}

pub(super) async fn fetch_category_counts(
    pool: &sqlx::PgPool,
) -> Result<(i64, BTreeMap<String, i64>), sqlx::Error> {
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

    let mut counts = BTreeMap::new();
    let mut sum = 0_i64;
    for (cat, cnt) in grouped {
        sum += cnt;
        if let Some(name) = cat.filter(|s| !s.is_empty()) {
            counts.insert(name, cnt);
        }
    }
    Ok((sum, counts))
}

pub(super) async fn fetch_community_pulse(
    pool: &sqlx::PgPool,
) -> Result<CommunityPulse, sqlx::Error> {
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

    Ok(CommunityPulse {
        today_posts,
        total_users,
        online_count: 0,
        online_user_ids: Vec::new(),
        active_members,
    })
}
