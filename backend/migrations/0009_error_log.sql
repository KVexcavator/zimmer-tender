-- Журнал сбоев: что сломалось и почему. Действия людей пишутся в audit_log.
-- Внешнего ключа на users нет: запись о сбое не должна зависеть от других таблиц.
CREATE TABLE error_log (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    request_id text NOT NULL,
    occurred_at timestamptz NOT NULL,
    source text NOT NULL CHECK (source IN ('api', 'scheduler')),
    code text NOT NULL,
    method text,
    path text,
    user_id bigint,
    cause text NOT NULL,
    app_version text NOT NULL
);

CREATE INDEX error_log_occurred_at_idx ON error_log (occurred_at);
CREATE INDEX error_log_request_id_idx ON error_log (request_id);

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'zimmer_app') THEN
        EXECUTE 'REVOKE ALL ON error_log FROM zimmer_app';
        EXECUTE 'GRANT SELECT, INSERT, DELETE ON error_log TO zimmer_app';
        EXECUTE 'GRANT USAGE, SELECT ON SEQUENCE error_log_id_seq TO zimmer_app';
    END IF;
END $$;
