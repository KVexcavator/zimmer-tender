CREATE TABLE login_attempts (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    email text NOT NULL,
    ip text NOT NULL,
    attempted_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX login_attempts_email_ip_attempted_at_idx
    ON login_attempts (email, ip, attempted_at DESC);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'zimmer_app') THEN
        EXECUTE 'GRANT SELECT, INSERT ON login_attempts TO zimmer_app';
        EXECUTE 'GRANT USAGE, SELECT ON SEQUENCE login_attempts_id_seq TO zimmer_app';
    END IF;
END $$;
