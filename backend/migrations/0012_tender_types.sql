-- Тип тендера и его настройка. Каждое сохранение добавляет версию, прежние не меняются:
-- тендер ссылается на свою версию, и правка типа его не затрагивает.
CREATE TABLE tender_types (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    title text NOT NULL CHECK (btrim(title) <> ''),
    is_active boolean NOT NULL DEFAULT true,
    version integer NOT NULL DEFAULT 1
);

CREATE UNIQUE INDEX tender_types_title_nocase ON tender_types (lower(title));

CREATE TABLE tender_type_versions (
    type_id bigint NOT NULL REFERENCES tender_types (id),
    version integer NOT NULL CHECK (version > 0),
    settings jsonb NOT NULL,
    -- Пусто у типов, созданных командой seed.
    created_by bigint REFERENCES users (id),
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (type_id, version)
);

-- Текущая версия всегда существует. Проверка в конце транзакции: тип создаётся раньше версии.
ALTER TABLE tender_types
    ADD CONSTRAINT tender_types_current_version
    FOREIGN KEY (id, version) REFERENCES tender_type_versions (type_id, version)
    DEFERRABLE INITIALLY DEFERRED;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'zimmer_app') THEN
        EXECUTE 'REVOKE ALL ON tender_types, tender_type_versions FROM zimmer_app';
        EXECUTE 'GRANT SELECT, INSERT, UPDATE ON tender_types TO zimmer_app';
        EXECUTE 'GRANT SELECT, INSERT ON tender_type_versions TO zimmer_app';
    END IF;
END $$;
