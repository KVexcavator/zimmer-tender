# Zimmer Tender

Тестовая тендерная площадка. Реализованы Шаги 1–2.

## Требования

- Docker Engine с Compose v2
- Для локальной разработки: Rust 1.95+, Node.js 24+, npm

## Запуск

```bash
cp .env.example .env
docker compose up --build
```

Открыть `http://localhost:8080`. API health: `http://localhost:8080/api/health`.

## Проверка

```bash
docker compose ps
curl http://localhost:8080/api/health
docker compose run --rm api seed
```

## Посеяные тестовые учётные записи

Команда `docker compose run --rm api seed` создаёт или обновляет тестовые учётные записи ниже. Повторный запуск дублей не создаёт.

Пароль для всех аккаунтов: `Test1234!`

| Роль | Email | Статус поставщика |
| --- | --- | --- |
| Администратор | `admin@example.kz` | — |
| Менеджер закупок | `manager@example.kz` | — |
| Эксперт комиссии | `expert@example.kz` | — |
| Руководитель/утверждающий | `approver@example.kz` | — |
| Поставщик | `accredited@example.kz` | `accredited` |
| Поставщик | `pending@example.kz` | `pending` |
| Поставщик | `rejected@example.kz` | `rejected` |
| Поставщик, профиль не заполнен | `incomplete@example.kz` | `incomplete` |

Учётные записи предназначены только для тестового запуска на локальной машине.

## Остановка

```bash
docker compose down
```

Полный сброс данных:

```bash
docker compose down -v
```

## Локальная разработка

Backend:

```bash
cd backend
cargo fmt --check
cargo clippy -- -D warnings
cargo test
cargo run -- serve
```

Integration-тесты backend используют отдельную PostgreSQL-роль с `CREATEDB` и настоящую S3-службу:

```bash
docker compose up -d db s3
cd backend
# тесты подхватывают .env, а адрес s3:8333 из него виден только внутри Docker
export S3_ENDPOINT=http://127.0.0.1:8333
DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender cargo test health_returns_ok
DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender cargo test audit_guard
DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender cargo test auth_extractor
DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender cargo test role_matrix
DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender cargo test --test refresh_rotation
DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender cargo test --test login_attempts
DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender cargo test --test admin_users
DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender cargo test --test password_reset
DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender cargo test --test supplier_registration
DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender cargo test --test supplier_status
DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender cargo test --test audit_events
```

Frontend:

```bash
cd frontend
npm install
npm run build
npm run lint
npm test
```

`compose.override.yaml` публикует PostgreSQL и S3 только на `127.0.0.1` для локальной разработки.
