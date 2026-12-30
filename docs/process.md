# Журнал работы с AI

Шаги 1–2 создаются на базе `notes/tender-platform-plan.md`, `notes/plan-1.md` и `notes/plan-2.md`.

## Решения

- Один Rust-бинарник обслуживает API, миграции, seed, scheduler и healthcheck.
- PostgreSQL и SeaweedFS запускаются только внутри Compose-сети.
- Frontend раздаётся nginx и использует `/api` как единый адрес.
- Access-токен хранится только в памяти frontend; refresh-токен находится в HttpOnly-cookie.
- Каталог `.sqlx/` не нужен, пока в коде нет макросов `query!`: запросы проверяются тестами на настоящей базе, а не при сборке.
- Схема API строится из кода через `utoipa`, доступна по `/api/openapi.json` и лежит в `docs/openapi.json`. Тест падает, если файл устарел или маршрут не описан. Обновить: `cargo run -- openapi > ../docs/openapi.json` из каталога `backend`.

## Кто писал код

- До пункта 6 шага 2.5 включительно задачи ставил Claude, код писал Copilot.
- С пункта 7 шага 2.5 код пишет Claude Code: сначала план пункта, после подтверждения код, тесты и отдельный коммит.

Проверки и правки:

- Backend проверяется `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.
- Frontend собирается через `npm run build` в Node.js 24 образе Docker.
- Docker Compose проверяется командой `docker compose config --quiet`.
- Исправлены права PostgreSQL 18, синтаксис журнала и readiness-период SeaweedFS.
- `jsonwebtoken` 12 собирается с провайдером `aws_lc_rs`: без явно выбранного провайдера вход падал с panic.
- Реально проверены login, refresh и повторная регистрация с уникальностью email/BIN.
- Финальная проверка: `GET /api/health` возвращает `{"api":"ok","db":"ok","s3":"ok"}`.
