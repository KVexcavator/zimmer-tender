CREATE TABLE suppliers (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id bigint NOT NULL UNIQUE REFERENCES users(id),
    name text NOT NULL,
    bin text NOT NULL UNIQUE CHECK (bin ~ '^[0-9]{12}$'),
    address text NOT NULL DEFAULT '',
    phone text NOT NULL DEFAULT '',
    contact_person text NOT NULL DEFAULT '',
    status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','accredited','rejected','blocked')),
    decision_reason text,
    decided_by bigint REFERENCES users(id),
    decided_at timestamptz
);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'zimmer_app') THEN
        EXECUTE 'GRANT SELECT, INSERT, UPDATE ON suppliers TO zimmer_app';
        EXECUTE 'GRANT USAGE, SELECT ON SEQUENCE suppliers_id_seq TO zimmer_app';
    END IF;
END $$;
