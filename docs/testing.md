# Разработка и тесты

Нужны Rust 1.95+, Node.js 24+ и Docker для базы и хранилища.

## Тесты сервера

Работают с настоящими PostgreSQL и S3. Для каждого теста создаётся временная база, данные площадки не затрагиваются.

```bash
docker compose up -d db s3
cd backend
export S3_ENDPOINT=http://127.0.0.1:8333
export DATABASE_URL=postgresql://zimmer_test:change_test_password@127.0.0.1:5432/zimmer_tender
cargo test
cargo test role_matrix   # одна группа, по имени файла из backend/tests/it
```

Переменные нужны, потому что адреса `db` и `s3` из `.env` видны только внутри Docker. Пароль замените, если меняли его в `.env`.

| Группа | Что проверяет |
| --- | --- |
| `role_matrix`, `auth_extractor` | Каждая роль попадает только туда, куда можно |
| `refresh_rotation`, `login_attempts`, `password_reset` | Сессии, защита от подбора, смена и сброс пароля |
| `supplier_registration`, `supplier_status` | Регистрация и переходы статусов |
| `admin_users` | Управление сотрудниками |
| `tender_types` | Версии типов, поля, правила этапов и критериев, одновременная правка, откат при сбое журнала |
| `categories`, `settings` | Категории и настройки площадки: повторы, границы, журнал |
| `audit_events`, `audit_guard`, `app_role` | Полнота журнала действий и его защита |
| `audit_view`, `error_view` | Просмотр журналов: фильтры, листание, поиск причины по номеру |
| `api_errors`, `request_errors`, `field_errors`, `error_log` | Ошибки, сбои, остановка сервера |
| `openapi` | Схема API совпадает с кодом |
| `seed`, `health`, `system` | Тестовые данные, состояние системы, запуск на пустом хранилище |

## Тесты интерфейса

```bash
cd frontend
npm install
npm test
```

Проверяют доступ к страницам по ролям, продление сессии, правку типа тендера, контраст цветов, показ ошибок и наличие текста для каждого кода ошибки.

Сквозные сценарии в браузере проверялись скриптами при приёмке шагов, в репозитории их пока нет.

## Запуск без сборки образов

После тестовых переменных выше добавьте остальные и запустите сервер, затем интерфейс во втором терминале:

```bash
# терминал 1, каталог backend
export APP_DATABASE_URL=postgresql://zimmer_app:change_app_password@127.0.0.1:5432/zimmer_tender
export DATABASE_URL=postgresql://zimmer_owner:change_owner_password@127.0.0.1:5432/zimmer_tender
export S3_ENDPOINT=http://127.0.0.1:8333 S3_BUCKET=zimmer-tender
export S3_ACCESS_KEY=zimmer_access S3_SECRET_KEY=zimmer_secret
export JWT_SECRET=local_development_secret_32_bytes RUST_LOG=info
cargo run -- migrate
cargo run -- serve

# терминал 2, каталог frontend
npm run dev
```

Интерфейс откроется на `http://localhost:5173`, запросы `/api` он передаёт серверу на порт 3000.

## Проверки перед коммитом

```bash
cd backend && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cd frontend && npm run build && npm test
```

## Правила кода

- Рабочий код сервера не паникует и не теряет причину ошибки: `unwrap`, `expect`, `panic!`, обращение по индексу и `map_err(|_| ...)` запрещены в `backend/Cargo.toml`. Исключение оформляется как `#[expect(..., reason = "...")]`. В тестах `unwrap` разрешён.
- Действие и запись в журнал сохраняются в одной транзакции.
- После изменения API схема обновляется командой из каталога `backend`, иначе упадёт тест:

```bash
cargo run -- openapi > ../docs/openapi.json
```

- Новая ошибка добавляется по [инструкции](errors.md#как-добавить-код-ошибки).
