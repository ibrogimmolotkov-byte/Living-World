# LIVING WORLD — Архитектура проекта и технический стек (PROJECT_ARCHITECTURE)

**Статус документа:** отражает фактическую кодовую базу на момент Stage 2.2 (без домыслов).

---

## 1. Технический стек

- **Backend (`services/simulation/`):** Rust (`1.100.1`), Cargo (`Cargo.lock`), Tokio, Axum (REST API + WebSocket), SQLx (PostgreSQL).
- **База данных:** PostgreSQL (`15.20`), последовательные SQL-миграции в `migrations/001`–`006`.
- **Frontend (`apps/web/`):** TypeScript, React, Vite (`5.4.21`), PixiJS (изометрический 2D/2.5D рендер, шейдеры, слои карты и персонажей), Vitest (`2.1.9`), ESLint.
- **Общие контракты (`packages/shared-types/`):** TypeScript-типы для мира, часов, карты, игрока и событий (`clock.ts`, `events.ts`, `map.ts`, `player.ts`, `world.ts`).
- **Инфраструктура / локальный запуск:** `Dockerfile`, `docker-compose.yml`, `render.yaml`, `.env.example`.

---

## 2. Структура серверной части (`services/simulation/src/`)

- **Конфигурация и точка входа:**
  - `main.rs`, `lib.rs`, `config.rs` — загрузка конфигурации, жёсткая валидация production-параметров (cookie, access code, session secret, database URL).
- **API и транспорт (`api/`, `realtime/`):**
  - `api/auth.rs` — сессии, CSRF (точное совпадение scheme/host/port), trusted-proxy XFF extraction, brute-force rate limiter.
  - `api/world.rs`, `api/player.rs`, `api/clock.rs`, `api/routes.rs`, `api/websocket.rs` — REST-эндпоинты и WebSocket-поток (`world.snapshot` + `world.delta`).
  - `realtime/broadcaster.rs` — рассылка дельт подключённым клиентам.
- **Доменная модель (`domain/`):**
  - `world.rs`, `world_generation.rs`, `map.rs`, `clock.rs`, `player.rs`, `events.rs` — детерминированная генерация Шиганшины (`64×64`), серверное время и события мира.
  - `npc.rs`, `npc_generator.rs`, `needs.rs`, `schedule.rs` — 20 начальных жителей, потребности, индивидуальные расписания.
  - `identity.rs`, `personality.rs` — глубокая личность, биография, черты, эмоции, автобиография (Stage 2.1).
  - `memory.rs` — кратковременная (`SHORT_TERM_CAPACITY = 16`), долговременная (`LONG_TERM_CAPACITY = 80`, `LONG_TERM_HARD_LIMIT = 160`) и отложенная (`DEFERRED_OVERFLOW_CAPACITY = 32`) память с защитой важных (`importance >= 0.75`) и несохранённых записей.
  - `relationships.rs`, `social.rs` — 14D направленные отношения, 20 видов взаимодействий, слухи, репутация, группы, локальная очередь повторов (`MAX_PENDING_MEMORY_RETRIES = 64`, `MAX_MEMORY_RETRIES_PER_TICK = 4`).
- **Движок симуляции (`simulation/`):**
  - `engine.rs` — `SimulationEngine`, кэш активных миров, транзакционное сохранение/восстановление, автосохранение, связка с `MemoryRetrySpool` (WAL).
  - `tick.rs`, `update_scheduler.rs`, `npc_scheduler.rs`, `decision_engine.rs`, `movement.rs`, `social_engine.rs` — тиковый цикл, A* поиск пути, spatial grid, Utility AI и социальные взаимодействия.
- **Персистентность (`persistence/`):**
  - `database.rs` — пул SQLx и запуск миграций `001`–`006`.
  - `world_repository.rs`, `save_repository.rs` — атомарные транзакции PostgreSQL, идемпотентные upsert-ы, пометка `mark_persisted_ids` строго после `COMMIT`.
  - `memory_wal.rs` — `MemoryRetrySpool`, `WalFileSystem` / `RealWalFileSystem`, `MAX_WAL_ENTRIES_PER_WORLD = 2048`, `WalError::{CapacityFull, Io}`, `WalMetrics`.

---

## 3. Схема миграций БД (`migrations/`)

1. `001_initial_world.sql` — миры, игроки, базовые NPC.
2. `002_session_isolation.sql` — изоляция миров по сессиям.
3. `003_stage2_living_world.sql` — потребности, расписания, память и отношения Stage 2.0.
4. `004_stage2_integrity.sql` — ограничения целостности и уникальности.
5. `005_stage2_1_deep_npc.sql` — личность, биография, эмоции, автобиография и расширенная память Stage 2.1.
6. `006_stage2_2_social_system.sql` — 14D отношения, история взаимодействий, события, знания очевидцев, слухи, репутация и социальные группы Stage 2.2.

---

## 4. Клиентская часть (`apps/web/src/`)

- **Рендер (`engine/`):** `GameEngine`, `Renderer`, `IsometricGrid`, `TerrainLayer`, `BuildingBuilder`, `CityDecorBuilder`, `AtmosphereLayer`, `ShiganshinaShaderFilter`, `Camera`, `CharacterRig`, `AoTCharacterArt`, `ProceduralTextures`, `AssetManager`.
- **UI и фичи (`components/`, `features/`, `stores/`, `services/`):** `LoginScreen`, `WorldMenu`, `GameHUD`, `ClockControls`, `EntityInspector`, `AnimePortrait`, `SaveToast`, `MapCanvas`, `api.ts`, `websocket.ts`, `saveService.ts`, сторы Zustand/состояния (`worldStore`, `playerStore`, `uiStore`).

---

## 5. Ключевые инварианты архитектуры

- Сервер — единственный источник истины для симуляции, времени, памяти и отношений.
- Все лимиты памяти и очередей фиксированы и не могут ослабляться без записи в `DECISION_LOG.md`.
- Очистка WAL и пометка `persisted = true` допустимы **строго после подтверждённого PostgreSQL `COMMIT`**.
- Совместимость со старыми сохранениями (Stage 1 / 2.0 / 2.1 / 2.2) обязательна при каждом новом этапе.
