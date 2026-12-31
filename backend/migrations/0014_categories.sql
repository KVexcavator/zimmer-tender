-- Категории закупок. Не удаляются: на них будут ссылаться тендеры.
CREATE TABLE categories (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    title text NOT NULL CHECK (btrim(title) <> ''),
    is_active boolean NOT NULL DEFAULT true
);

CREATE UNIQUE INDEX categories_title_nocase ON categories (lower(title));

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'zimmer_app') THEN
        EXECUTE 'REVOKE ALL ON categories FROM zimmer_app';
        EXECUTE 'GRANT SELECT, INSERT, UPDATE ON categories TO zimmer_app';
    END IF;
END $$;
