-- One site-wide override. Removing it restores the server's environment settings.
CREATE TABLE public.mascot_settings (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    base_url TEXT NOT NULL,
    model TEXT NOT NULL,
    name TEXT NOT NULL,
    max_tokens INTEGER NOT NULL CHECK (max_tokens BETWEEN 1 AND 32768),
    enabled BOOLEAN NOT NULL,
    -- NULL uses the environment key only for its original endpoint.
    encrypted_key BYTEA,
    updated_by INTEGER NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
