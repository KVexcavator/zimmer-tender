CREATE TABLE users (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    email text NOT NULL,
    password_hash text NOT NULL,
    full_name text NOT NULL,
    role text NOT NULL CHECK (role IN ('admin','manager','expert','approver','supplier')),
    is_active boolean NOT NULL DEFAULT true,
    must_change_password boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX users_email_nocase ON users (lower(email));

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'zimmer_app') THEN
        EXECUTE 'GRANT SELECT, INSERT, UPDATE ON users TO zimmer_app';
        EXECUTE 'GRANT USAGE, SELECT ON SEQUENCE users_id_seq TO zimmer_app';
    END IF;
END $$;
