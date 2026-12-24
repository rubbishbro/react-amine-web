-- Use the same counting rules as v1. The lock keeps live counter updates
-- from being overwritten while this one-time snapshot is applied.
LOCK TABLE public.post IN SHARE ROW EXCLUSIVE MODE;

WITH interactions AS (
    SELECT post_id,
           count(*) FILTER (WHERE type = 'LIKE')::integer AS likes,
           count(*) FILTER (WHERE type = 'FAVORITE')::integer AS favorites
    FROM public.interaction
    WHERE post_id IS NOT NULL
    GROUP BY post_id
), replies AS (
    SELECT post_id, count(*)::integer AS comments
    FROM public.comment
    WHERE is_deleted = FALSE
    GROUP BY post_id
), totals AS (
    SELECT p.id, coalesce(i.likes, 0) AS likes, coalesce(i.favorites, 0) AS favorites,
           coalesce(r.comments, 0) AS comments
    FROM public.post p
    LEFT JOIN interactions i ON i.post_id = p.id
    LEFT JOIN replies r ON r.post_id = p.id
)
UPDATE public.post p
SET likes_count = t.likes, favorites_count = t.favorites, comments_count = t.comments
FROM totals t
WHERE p.id = t.id AND (p.likes_count, p.favorites_count, p.comments_count)
    IS DISTINCT FROM (t.likes, t.favorites, t.comments);
