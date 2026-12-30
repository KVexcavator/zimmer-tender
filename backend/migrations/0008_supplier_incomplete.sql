-- Поставщик регистрируется без данных компании: статус incomplete.
ALTER TABLE suppliers
    ALTER COLUMN name DROP NOT NULL,
    ALTER COLUMN bin DROP NOT NULL,
    ALTER COLUMN status SET DEFAULT 'incomplete',
    DROP CONSTRAINT suppliers_status_check,
    ADD CONSTRAINT suppliers_status_check
        CHECK (status IN ('incomplete','pending','accredited','rejected','blocked')),
    ADD CONSTRAINT suppliers_company_required
        CHECK (status = 'incomplete' OR (name IS NOT NULL AND bin IS NOT NULL));
