# Журнал работы с AI

Шаги 1–2 создаются на базе `notes/tender-platform-plan.md`, `notes/plan-1.md` и `notes/plan-2.md`.

## Решения

- Один Rust-бинарник обслуживает API, миграции, seed, scheduler и healthcheck.
- PostgreSQL и SeaweedFS запускаются только внутри Compose-сети.
- Frontend раздаётся nginx и использует `/api` как единый адрес.
- Access-токен хранится только в памяти frontend; refresh-токен находится в HttpOnly-cookie.

Проверки и правки:

- Backend проверяется `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.
- Frontend собирается через `npm run build` в Node.js 24 образе Docker.
- Docker Compose проверяется командой `docker compose config --quiet`.
- Исправлены права PostgreSQL 18, синтаксис журнала и readiness-период SeaweedFS.
- Для jsonwebtoken 12 явно включён crypto provider `aws_lc_rs`.
- Реально проверены login, refresh и повторная регистрация с уникальностью email/BIN.
- Финальная проверка: `GET /api/health` возвращает `{"api":"ok","db":"ok","s3":"ok"}`.
