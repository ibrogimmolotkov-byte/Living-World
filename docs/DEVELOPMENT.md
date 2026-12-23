# LIVING WORLD — Development & iPhone-Only Cloud Workflow

## Локальная разработка (HTTP, `COOKIE_SECURE=false`)

1. Скопируйте `.env.example` в `.env`:
   - оставьте `APP_ENV=development` и `COOKIE_SECURE=false` для работы по HTTP;
   - задайте собственный `APP_ACCESS_CODE` (небезопасный fallback `shiganshina-local-dev` удалён);
   - `SESSION_SECRET` в режиме `development` можно оставить пустым (будет создан временный ключ) или задать строку длиной 32+ символов.
2. Запустите PostgreSQL и сервер через `docker compose up --build` (или локально `cargo run` в `services/simulation` и `npm run dev:web`).

## Запуск без ПК (iPhone-only через Render Blueprint)

Проект содержит `Dockerfile` (`rust:1-slim-bookworm` + `Cargo.lock` + `cargo build --release --locked`) и `render.yaml`:

1. Загрузите репозиторий `living-world` в GitHub.
2. Откройте [dashboard.render.com](https://dashboard.render.com) в Safari на iPhone → **New + → Blueprint** → выберите репозиторий.
3. Render автоматически прочитает `render.yaml`, выставит `APP_ENV=production` и `COOKIE_SECURE=true`, создаст базу PostgreSQL `living-world-db` и сгенерирует `SESSION_SECRET`.
4. Вручную задайте `APP_ACCESS_CODE` (сервер откажется запускаться в production без него или при слабом `SESSION_SECRET` < 32 символов).
5. Убедитесь, что `CORS_ALLOWED_ORIGINS` указывает на фактический HTTPS-домен сервиса.
6. Откройте выданный HTTPS URL в Safari на iPhone и войдите по `APP_ACCESS_CODE` (секреты никогда не попадают в JS bundle, HTML, URL, `localStorage` или `sessionStorage`).

## Переменные окружения

См. `.env.example`:
- `APP_ENV` — `development` (или `dev`/`local`/`test`) для локальной разработки; по умолчанию `production` (fail-closed).
- `DATABASE_URL` — строка подключения PostgreSQL.
- `HOST` / `PORT` — адрес и порт сервера (по умолчанию `0.0.0.0:8080`).
- `APP_ACCESS_CODE` — серверный код доступа для `POST /api/v1/auth/login` (обязателен всегда, без fallback).
- `SESSION_SECRET` — серверный секрет HMAC-SHA256 для подписи `HttpOnly` cookie `lw_session` (обязателен и `>= 32` символов в production; никогда не генерируется молча в production).
- `COOKIE_SECURE` — флаг `Secure` на cookie (`true` обязательно в production HTTPS, `false` допустимо в `development` HTTP).
- `CORS_ALLOWED_ORIGINS` — явный список разрешённых origins (`scheme://host[:port]`; wildcard `*` запрещён).
- `TRUSTED_PROXIES` — список IP-адресов доверенных reverse proxy (через запятую), от которых разрешено читать `X-Forwarded-For` для rate limiter; по умолчанию пусто (используется только реальный TCP-IP соединения).
- `WORLD_START_DATE` — условная стартовая дата мира (`0844-04-01T08:00:00`).
- `MAP_WIDTH`, `MAP_HEIGHT` — размеры нового мира (по умолчанию `160 × 160`; для лёгкого тестирования `64 × 64`, существующие сохранения не меняются). Допустимые размеры API: 24–160 клеток по каждой оси..
- `BASE_GAME_MINUTES_PER_REAL_SECOND` — базовая скорость часов при `×1` (`1.0`).
- `AUTOSAVE_INTERVAL_SECONDS` — период автосохранения в секундах (`30`).
- `STATIC_DIR` — путь к собранному `apps/web/dist`.

## Проверка качества

Backend (`services/simulation`):
```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release --locked
```

Frontend (корень монорепозитория):
```bash
npm run typecheck
npm run lint
npm run test:web
npm run build:web
```

## Как безопасно настроить `TRUSTED_PROXIES`

- По умолчанию `TRUSTED_PROXIES` оставлен **пустым**: сервер использует только реальный TCP-IP соединения и игнорирует `X-Forwarded-For`.
- Никогда не добавляйте в `TRUSTED_PROXIES` выдуманные адреса, `*` или `0.0.0.0/0` (парсер принимает только конкретные IPv4/IPv6-адреса и отбрасывает `0.0.0.0` и `::`).
- После получения **подтверждённого** списка IP-адресов обратного прокси от вашего хостинг-провайдера укажите их через запятую в переменной окружения `TRUSTED_PROXIES` (например, `TRUSTED_PROXIES=<confirmed_proxy_ip_1>,<confirmed_proxy_ip_2>`).
- Если хостинг не предоставляет стабильных подтверждённых IP прокси, оставьте `TRUSTED_PROXIES` пустым.
