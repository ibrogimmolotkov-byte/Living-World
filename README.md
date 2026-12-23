# LIVING WORLD — Shiganshina

Личная фанатская 2D-симуляция мира с оригинальной аниме-графикой. Некоммерческий игровой прототип.

## Браузерная версия (Render)

`browser-edition/` — настоящий Rust-движок, скомпилированный в WebAssembly, React/PixiJS, карта 160×160, 493 объекта и 20 автономных NPC. Сохранения в IndexedDB локальны для устройства и домена. Мир при закрытии браузера ставится на паузу. Сервер и PostgreSQL для этой версии не требуются.

Build: `cd browser-edition && npm ci && VITE_BROWSER_EDITION=true npm run build:web`. Publish: `browser-edition/apps/web/dist`.

## Серверная версия

Корень репозитория содержит оригинальную Rust/PostgreSQL + React/PixiJS версию. Stage 2.3.4 candidate; проверки производительности остаются открытыми. См. `SERVER_README.md`, `STAGE_2_3_4_AUDIT_REPORT.md`, `EXPANDED_CITY_REPORT.md`. Шаблон `render-server.example.yaml` не является готовой безопасной бесплатной конфигурацией: серверному WAL требуется долговременное хранилище, а реальные секреты задаются вне Git.

Все изображения созданы для прототипа. Не включает пользовательские сохранения, пароли или API-ключи.
