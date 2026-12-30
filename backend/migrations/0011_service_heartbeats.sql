-- Отметки фоновых служб: по времени последней видно, что служба жива.
CREATE TABLE service_heartbeats (
    service text PRIMARY KEY CHECK (service IN ('scheduler')),
    at timestamptz NOT NULL
);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'zimmer_app') THEN
        EXECUTE 'REVOKE ALL ON service_heartbeats FROM zimmer_app';
        EXECUTE 'GRANT SELECT, INSERT, UPDATE ON service_heartbeats TO zimmer_app';
    END IF;
END $$;
