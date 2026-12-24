-- Amine Web v2 Idempotent Schema + Performance Columns & Indexes
-- Compatible with both existing production anime_db and fresh CI PostgreSQL databases.

DO $$ BEGIN
    CREATE TYPE public.interactiontype AS ENUM ('LIKE', 'COMMENT', 'FAVORITE');
EXCEPTION
    WHEN duplicate_object THEN NULL;
END $$;

DO $$ BEGIN
    CREATE TYPE public.notificationtype AS ENUM ('REPLY', 'LIKE', 'FOLLOW', 'SYSTEM');
EXCEPTION
    WHEN duplicate_object THEN NULL;
END $$;

DO $$ BEGIN
    CREATE TYPE public.relationtype AS ENUM ('FOLLOW', 'BLOCK', 'MUTE');
EXCEPTION
    WHEN duplicate_object THEN NULL;
END $$;

CREATE TABLE IF NOT EXISTS public."user" (
    id SERIAL PRIMARY KEY,
    email VARCHAR NOT NULL UNIQUE,
    username VARCHAR NOT NULL UNIQUE,
    "userSchool" VARCHAR,
    "userClass" VARCHAR,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    is_superuser BOOLEAN NOT NULL DEFAULT FALSE,
    hashed_password VARCHAR NOT NULL,
    title VARCHAR,
    is_muted BOOLEAN NOT NULL DEFAULT FALSE,
    is_banned BOOLEAN NOT NULL DEFAULT FALSE,
    mute_count INTEGER NOT NULL DEFAULT 0,
    ban_count INTEGER NOT NULL DEFAULT 0,
    avatar_url VARCHAR,
    cover_url VARCHAR,
    bio VARCHAR,
    created_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS public.post (
    id SERIAL PRIMARY KEY,
    title VARCHAR NOT NULL,
    content VARCHAR NOT NULL,
    summary VARCHAR,
    category VARCHAR,
    tags VARCHAR[],
    created_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW(),
    is_published BOOLEAN NOT NULL DEFAULT TRUE,
    author_id INTEGER REFERENCES public."user"(id),
    views INTEGER NOT NULL DEFAULT 0,
    is_pinned BOOLEAN NOT NULL DEFAULT FALSE,
    pinned_at TIMESTAMP WITHOUT TIME ZONE
);

-- v2 Performance columns: server-side pre-rendered HTML & denormalized counters
ALTER TABLE public.post ADD COLUMN IF NOT EXISTS content_html TEXT NOT NULL DEFAULT '';
ALTER TABLE public.post ADD COLUMN IF NOT EXISTS likes_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE public.post ADD COLUMN IF NOT EXISTS favorites_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE public.post ADD COLUMN IF NOT EXISTS comments_count INTEGER NOT NULL DEFAULT 0;

CREATE TABLE IF NOT EXISTS public.comment (
    id SERIAL PRIMARY KEY,
    content VARCHAR(2000) NOT NULL,
    post_id INTEGER NOT NULL REFERENCES public.post(id),
    author_id INTEGER NOT NULL REFERENCES public."user"(id),
    parent_id INTEGER REFERENCES public.comment(id),
    likes INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW(),
    is_deleted BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE TABLE IF NOT EXISTS public.comment_like (
    id SERIAL PRIMARY KEY,
    comment_id INTEGER NOT NULL REFERENCES public.comment(id),
    user_id INTEGER NOT NULL REFERENCES public."user"(id),
    created_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW(),
    CONSTRAINT unique_comment_like UNIQUE (comment_id, user_id)
);

CREATE TABLE IF NOT EXISTS public.interaction (
    id SERIAL PRIMARY KEY,
    type public.interactiontype NOT NULL,
    content VARCHAR,
    created_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW(),
    user_id INTEGER REFERENCES public."user"(id),
    post_id INTEGER REFERENCES public.post(id)
);

CREATE TABLE IF NOT EXISTS public.notification (
    id SERIAL PRIMARY KEY,
    recipient_id INTEGER NOT NULL REFERENCES public."user"(id),
    sender_id INTEGER REFERENCES public."user"(id),
    type public.notificationtype NOT NULL,
    post_id INTEGER,
    comment_id INTEGER,
    content VARCHAR(300),
    is_read BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS public.announcement (
    id SERIAL PRIMARY KEY,
    title VARCHAR(120) NOT NULL,
    content VARCHAR(5000) NOT NULL,
    author_id INTEGER REFERENCES public."user"(id),
    created_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS public.user_relation (
    id SERIAL PRIMARY KEY,
    from_user_id INTEGER NOT NULL REFERENCES public."user"(id),
    to_user_id INTEGER NOT NULL REFERENCES public."user"(id),
    relation_type public.relationtype NOT NULL,
    created_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW(),
    CONSTRAINT unique_user_relation UNIQUE (from_user_id, to_user_id, relation_type)
);

CREATE TABLE IF NOT EXISTS public.dmattachment (
    id UUID PRIMARY KEY,
    storage_key VARCHAR(128) NOT NULL UNIQUE,
    owner_id INTEGER NOT NULL REFERENCES public."user"(id),
    receiver_id INTEGER REFERENCES public."user"(id),
    mime_type VARCHAR(100) NOT NULL,
    size INTEGER NOT NULL,
    created_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS public.directmessage (
    id SERIAL PRIMARY KEY,
    sender_id INTEGER NOT NULL REFERENCES public."user"(id),
    receiver_id INTEGER NOT NULL REFERENCES public."user"(id),
    content VARCHAR(2000) NOT NULL,
    is_read BOOLEAN NOT NULL DEFAULT FALSE,
    recalled BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP WITHOUT TIME ZONE NOT NULL DEFAULT NOW(),
    attachment_id UUID UNIQUE REFERENCES public.dmattachment(id)
);

-- v2 Performance composite & GIN indexes
CREATE INDEX IF NOT EXISTS ix_post_feed_order
    ON public.post (is_published, is_pinned DESC, pinned_at DESC NULLS LAST, created_at DESC);

CREATE INDEX IF NOT EXISTS ix_post_category_feed
    ON public.post (category, is_published, is_pinned DESC, pinned_at DESC NULLS LAST, created_at DESC);

CREATE INDEX IF NOT EXISTS ix_post_tags_gin
    ON public.post USING GIN (tags);

CREATE INDEX IF NOT EXISTS ix_notification_recipient_unread
    ON public.notification (recipient_id, is_read, created_at DESC);

CREATE INDEX IF NOT EXISTS ix_dm_pair_created
    ON public.directmessage (LEAST(sender_id, receiver_id), GREATEST(sender_id, receiver_id), created_at DESC);

CREATE INDEX IF NOT EXISTS ix_interaction_post_type
    ON public.interaction (post_id, type);
