# Zimmer Tender

Тестовая тендерная площадка. Текущий реализованный этап: Шаг 1 — каркас сервисов.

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
docker compose run --rm api id
```

Остановка:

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

Frontend:

```bash
cd frontend
npm install
npm run build
npm run lint
npm test
```

В процессе запуска Compose база и S3 не публикуют порты наружу. Для локального backend и frontend используйте порты из `.env.example` или добавьте отдельный `compose.override.yaml`.
