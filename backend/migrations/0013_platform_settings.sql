-- Настройки площадки: ровно одна строка, приложение может её только менять.
CREATE TABLE platform_settings (
    id boolean PRIMARY KEY DEFAULT true CHECK (id),
    min_days integer NOT NULL DEFAULT 7 CHECK (min_days BETWEEN 1 AND 365),
    extension_days integer NOT NULL DEFAULT 3 CHECK (extension_days BETWEEN 1 AND 30),
    min_participants integer NOT NULL DEFAULT 2 CHECK (min_participants BETWEEN 1 AND 20),
    max_file_mb integer NOT NULL DEFAULT 20 CHECK (max_file_mb BETWEEN 1 AND 100),
    version integer NOT NULL DEFAULT 1
);

INSERT INTO platform_settings DEFAULT VALUES;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'zimmer_app') THEN
        EXECUTE 'REVOKE ALL ON platform_settings FROM zimmer_app';
        EXECUTE 'GRANT SELECT, UPDATE ON platform_settings TO zimmer_app';
    END IF;
END $$;
