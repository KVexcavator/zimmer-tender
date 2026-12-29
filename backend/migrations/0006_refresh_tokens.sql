CREATE TABLE refresh_tokens (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id bigint NOT NULL REFERENCES users(id),
    family_id uuid NOT NULL,
    token_hash text NOT NULL UNIQUE,
    expires_at timestamptz NOT NULL,
    used_at timestamptz,
    revoked_at timestamptz
);

CREATE INDEX refresh_tokens_family_idx ON refresh_tokens(family_id);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'zimmer_app') THEN
        EXECUTE 'GRANT SELECT, INSERT, UPDATE ON refresh_tokens TO zimmer_app';
        EXECUTE 'GRANT USAGE, SELECT ON SEQUENCE refresh_tokens_id_seq TO zimmer_app';
    END IF;
END $$;
