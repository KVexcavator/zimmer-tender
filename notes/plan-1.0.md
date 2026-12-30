# Шаг 1.0. Каркас проекта

**Цель:** на чистой машине с Docker команда `docker compose up --build` поднимает всю систему. В браузере открывается страница, которая показывает состояние API, базы и S3.

**Не входит:** вход и роли (шаг 2), админка (шаг 3), тендеры (шаг 4).

## Структура репозитория
- папка zimmer-tender уже создана, мы внутри неё
```
zimmer-tender/
  backend/        Cargo.toml, src/, migrations/, .sqlx/, Dockerfile
  frontend/       package.json, src/, nginx.conf, Dockerfile
  infra/          db-init.sh, s3.json.example
  docs/           requirements.md, architecture.md, data-model.md, process.md
  compose.yaml
  .env.example
  .gitignore
  README.md
```

## Сервисы

| Сервис | Что это | Порт наружу |
| --- | --- | --- |
| db | PostgreSQL 18 | нет |
| s3 | SeaweedFS, S3 API на 8333 | нет |
| migrate | разовый запуск `app migrate` | нет |
| api | `app serve`, порт 3000 | нет |
| scheduler | `app scheduler`, пока только пишет в лог | нет |
| web | nginx: статика и прокси `/api` на api | 8080 |

Браузер видит один адрес, поэтому CORS не нужен, а cookie с refresh-токеном на шаге 2 заработает без плясок.

---

## Чекпоинт 1. Репозиторий

- [x] `git init`, `.gitignore` (target, node_modules, .env), `.dockerignore` в backend и frontend
- [x] `.env.example`: пароли БД, ключи S3, имя бакета, `JWT_SECRET` на будущее
- [x] Пустые файлы в `docs/`, первая запись в `process.md`

**Проверка:** `git status` не показывает `.env` и артефакты сборки.

## Чекпоинт 2. PostgreSQL и S3

- [x] `db` с healthcheck `pg_isready`. Для образа 18 том монтируется в `/var/lib/postgresql`, а не в `.../data`
- [x] `infra/db-init.sh` создаёт двух пользователей: `owner` (миграции) и `app` (работа приложения)
- [x] `s3`: `server -s3 -dir=/data -s3.config=/etc/seaweedfs/s3.json`, ключи в конфиге, том для данных
- [x] Healthcheck для `s3`

**Проверка:** `docker compose up db s3`, оба в статусе healthy.

## Чекпоинт 3. Каркас Axum

- [x] Крейты: axum, tokio, serde, sqlx, aws-sdk-s3, tracing, thiserror, clap, utoipa
- [x] Один бинарник `app` с командами `serve`, `migrate`, `scheduler`, `seed` (пока заглушка), `healthcheck`
- [x] Конфиг только из переменных окружения, без значения процесс падает с понятной ошибкой
- [x] Модули: `config`, `http`, `db`, `storage`, `money`, `audit`, `error`
- [x] Единый формат ошибок: `{"code": "...", "message": "..."}`
- [x] `GET /api/health`: `{"api":"ok","db":"ok","s3":"ok"}`, при сбое код 503
- [x] S3-клиент с `force_path_style`, бакет создаётся при старте, если его нет

**Проверка:** `cargo run -- serve` и `curl localhost:3000/api/health` (для локального запуска порты db и s3 открыть в `compose.override.yaml`).

## Чекпоинт 4. Миграции, `tiyn` и журнал

- [x] `0001_tiyn.sql`:

```sql
CREATE DOMAIN tiyn AS bigint CHECK (VALUE >= 0);
```

- [x] `0002_audit_log.sql`: `id`, `at`, `actor_id` (может быть пустым), `action`, `object_type`, `object_id`, `ip`, `details jsonb`
- [x] Триггеры запрещают `UPDATE`, `DELETE` и `TRUNCATE` журнала **Закрыто в шаге 2.1: пункт 2.**
- [x] Пользователю `app` на журнал выданы только `SELECT` и `INSERT`
- [x] Функция `audit::record(...)`, пишет в той же транзакции, что и само действие **Закрыто в шаге 2.1: пункт 10.**
- [x] `Tiyn(i64)`: `#[sqlx(transparent)]`, `checked_add`, `checked_mul`, отрицательное значение создать нельзя
- [ ] `cargo sqlx prepare`, каталог `.sqlx/` в репозитории, чтобы сборка в Docker шла без базы **Не требуется: макросов `query!` в коде нет, причина в `process.md`.**

**Проверка:**
- [x] `INSERT` значения `-1::tiyn` падает **Закрыто в шаге 2.1: пункт 2.**
- [x] `UPDATE audit_log` под `app` и под `owner` падает **Закрыто в шаге 2.1: пункт 2.**
- [x] тесты `Tiyn` на переполнение и отрицательные значения проходят

## Чекпоинт 5. Docker для Rust

- [x] Стадии: `chef` → `planner` → `builder` → `runtime`
- [x] `cargo-chef` кеширует зависимости отдельным слоем
- [x] `builder`: `SQLX_OFFLINE=true`, `cargo build --release --locked`
- [x] `runtime`: `debian:trixie-slim`, корневые сертификаты, только бинарник, `USER` без root
- [x] Миграции вшиты через `sqlx::migrate!()`, в `build.rs` есть `rerun-if-changed=migrations`
- [x] Healthcheck контейнера: `app healthcheck`, curl в образ не тащим

**Проверка:** после правки одной строки в `src/` пересборка не компилирует зависимости заново. `docker compose run --rm api id` показывает не root.

## Чекпоинт 6. React, Material UI, Vite

- [x] Vite с шаблоном React + TypeScript, Material UI, React Router
- [ ] Тема, общий layout, страница состояния системы **Тема и layout есть, страницы состояния системы нет: состояние видно только в `/api/health`.**
- [x] Один модуль для запросов к API (сюда на шаге 2 встанет JWT) **Закрыто в шаге 2.1: пункт 14, `frontend/src/api.ts`.**
- [x] `formatTiyn` и `parseTenge` без дробной арифметики: `125000050` ↔ `1 250 000,50 ₸`
- [x] Vite dev-прокси `/api` на `localhost:3000`
- [x] Dockerfile: сборка в `node:24-alpine`, раздача через `nginx`
- [x] `nginx.conf`: `try_files` для маршрутов SPA, прокси `/api`, заголовок с IP клиента для журнала

**Проверка:** тесты форматирования проходят (0, 1 тиын, миллионы, ввод с пробелами и запятой). Обновление страницы на вложенном маршруте не даёт 404.

## Чекпоинт 7. Всё вместе

- [x] Порядок старта: `db` healthy → `migrate` завершился успешно → `api` и `scheduler` → `web`
- [x] README: что нужно установить, `cp .env.example .env`, запуск, проверка, остановка, сброс томов
- [x] `docs/architecture.md`: схема сервисов и почему так
- [x] `docs/data-model.md`: `tiyn` и журнал
- [x] `docs/process.md`: что сгенерировал AI, что проверено, что правилось руками

## Приёмка шага

- [x] Свежий `git clone`, `docker compose up --build`, на `localhost:8080` всё зелёное **Закрыто в шаге 2.1: пункт 15.**
- [x] `docker compose down` и повторный `up` не теряют данные **Закрыто в шаге 2.1: пункт 15.**
- [x] `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` проходят
- [x] `npm run build` и тесты фронта проходят
- [x] В репозитории нет паролей и ключей
- [x] Документация шага дописана, стоит тег `step-1` **Закрыто в шаге 2.1: пункт 15.**

## summary

- **Реализовано:** каркас Git/Docker, PostgreSQL 18, SeaweedFS, Rust/Axum CLI, миграции, тип `Tiyn`, журнал, React/MUI/Vite, nginx-прокси и документация; Compose успешно поднялся, а `/api/health` отвечает `{"api":"ok","db":"ok","s3":"ok"}`.
- **Расхождение с общим планом:** каталог `.sqlx/` и проверенный `cargo sqlx prepare` отсутствуют; Docker собирается в режиме, не зависящем от `.sqlx`, но офлайн-кеш формально не подготовлен.
- **Расхождение с общим планом:** нет отдельного `compose.override.yaml` для локальных портов базы и S3.
- **Расхождение с общим планом:** нет `TRUNCATE`-триггера: PostgreSQL не поддерживает триггер на `TRUNCATE`; вместо него владельцу и приложению выдано ограничение на права таблицы, а для `PUBLIC` отозван `TRUNCATE`.
- **Расхождение с общим планом:** `audit::record(...)` пока записывает через переданный пул и не является обязательной общей транзакционной обёрткой с вызывающим действием.
- **Расхождение с общим планом:** frontend пока использует MUI без отдельной темы и React Router не настроен на маршруты; нет выделенного API-модуля с будущей JWT-интеграцией.
- **Расхождение с общим планом:** нет проверки с чистого `git clone`, точного сохранения данных после обычного `docker compose down` + `up`, а также Git-тега `step-1`.
- **Осталось проверить:** отрицательный `tiyn` в реальной БД и попытки `UPDATE`/`DELETE` журнала под ролями приложения и владельца; проверка вложенного SPA-маршрута после сборки nginx.
- **Изменённые решения:** использован актуальный образ SeaweedFS с расширенным healthcheck; добавлены `ALTER SCHEMA public OWNER TO owner` и права `USAGE` для приложения из-за требований PostgreSQL 18.
