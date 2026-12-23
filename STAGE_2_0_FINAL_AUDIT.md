# LIVING WORLD — STAGE 2.0: ФИНАЛЬНЫЙ ТЕХНИЧЕСКИЙ АУДИТ И ОТЧЁТ О ПРОВЕРКЕ

Дата проведения аудита: 2026-12-20  
Область проверки: весь проект **LIVING WORLD Stage 2.0** (Rust/Axum backend, симуляция NPC, PostgreSQL и миграции, WebSocket/REST API, shared-types, React/PixiJS 8 frontend).  
Ограничение охвата: строго Stage 2.0 (без Stage 2.1, без титанов, без изменения канонической карты Сигансины и без внешних сервисов GitHub/Render).

---

## 1. Обзор проведённого аудита

Проведена полная сквозная проверка всех слоёв проекта, включая:
- доменную модель (`domain/needs.rs`, `domain/clock.rs`, `domain/memory.rs`, `domain/npc.rs`, `domain/personality.rs`, `domain/relationships.rs`, `domain/schedule.rs`, `domain/world_generation.rs`);
- симуляцию и ИИ (`simulation/decision_engine.rs`, `simulation/tick.rs`, `simulation/npc_scheduler.rs`, `simulation/engine.rs`, `simulation/movement.rs`);
- хранение данных и миграции (`migrations/001..004`, `persistence/database.rs`, `persistence/world_repository.rs`, `persistence/save_repository.rs`);
- сетевой уровень (`api/websocket.rs`, `api/routes.rs`, `api/auth.rs`, `api/worlds.rs`);
- общие контракты и фронтенд (`packages/shared-types/src/*`, `apps/web/src/stores/worldStore.ts`, `apps/web/src/features/world/useWorldSession.ts`, `apps/web/src/features/player/EntityInspector.tsx`, `apps/web/src/__tests__/stage1.test.tsx`).

---

## 2. Все обнаруженные проблемы (помимо первичного remediation-цикла)

| # | Серьёзность | Модуль / Файл | Обнаруженная проблема |
|---|-------------|---------------|-----------------------|
| 1 | Высокая | `simulation/tick.rs` | Поиск ближайшего соседа и разрешение социальных встреч выполнялись за $O(N^2)$ по всему списку NPC, что деградировало на 500–1000 NPC. |
| 2 | Высокая | `domain/memory.rs` | В `recent_highlights(limit)` сначала добавлялись все `long_term` записи и только потом `short_term`. При накоплении $\ge 10$ долговременных воспоминаний все кратковременные воспоминания вытеснялись из снимка и терялись при сериализации/перезапуске. |
| 3 | Высокая | `simulation/decision_engine.rs` | Utility AI (`decide_next_action`) не учитывал накопленную память NPC (эмоциональный фон прошлых событий) и существующие отношения (`Friend`/`Family` vs `Rival`) с ближайшим жителем. |
| 4 | Высокая | `api/websocket.rs` | Подписка на `engine.broadcaster.subscribe(world_id)` выполнялась **после** чтения начального снимка `get_world_state()`, из-за чего дельты, возникшие в промежутке между снимком и подпиской, могли быть пропущены клиентом. |
| 5 | Средняя | `persistence/world_repository.rs`, `persistence/save_repository.rs` | Ошибки сериализации `serde_json::to_value` глушились через `.unwrap_or_default()`, а `save_repository.rs` перезаписывал `npc_states` и `npc_profiles` для всех NPC на каждом сохранении независимо от `dirty`-флагов. |
| 6 | Средняя | `domain/needs.rs`, `domain/clock.rs`, `domain/memory.rs` | Отсутствовала защита от `NaN` / `Infinity` в дельтах времени, потребностях и эмоциональных оценках памяти. |
| 7 | Средняя | `migrations/` + `persistence/database.rs` | В `npc_relationships` отсутствовали `CHECK (npc_id <> target_npc_id)` и внешний ключ `FOREIGN KEY (target_npc_id) REFERENCES npc_states(id) ON DELETE CASCADE`. |
| 8 | Средняя | `domain/npc.rs`, `packages/shared-types`, `apps/web` | Индивидуальное расписание `schedule` не передавалось в `NpcState` (REST/WS) и не отображалось в `EntityInspector.tsx`; схема `WorldDeltaEventSchema` не принимала `player: null` от Rust `Option<PlayerState>`; обработчик `npc.updated` в `useWorldSession.ts` использовал небезопасный non-null assertion `clock!`. |

---

## 3. Список внесённых исправлений

1. **Пространственное хэширование $O(N)$ (`services/simulation/src/simulation/tick.rs`)**:
   - Введена пространственная сетка с ячейкой `8x8` тайлов (`SPATIAL_CELL_SIZE = 8.0`) для поиска ближайшего NPC и социальных встреч.
   - В `resolve_autonomous_encounter` учитывается текущая симпатия (`affinity`) между жителями.
2. **Влияние памяти и отношений на Utility AI (`services/simulation/src/simulation/decision_engine.rs`, `domain/memory.rs`, `simulation/npc_scheduler.rs`)**:
   - Добавлен `NpcMemory::recent_emotional_bias()` и поле `nearby_npc_id: Option<Uuid>` в `DecisionContext`.
   - Позитивные воспоминания усиливают стремление к общению, негативные (конфликты/тревоги) повышают осторожность и тягу к отдыху дома.
   - Присутствие `Friend`/`Family` рядом повышает приоритет `Socializing` с персонализированной целью; присутствие враждебного `Rival` подавляет желание общаться.
3. **Гарантия сохранности кратковременной памяти (`services/simulation/src/domain/memory.rs`)**:
   - `recent_highlights(limit)` резервирует до 4 слотов под непродвинутые кратковременные воспоминания, предотвращая их вытеснение долговременной памятью при `long_term.len() >= limit`.
4. **Защита от `NaN` / `Infinity` (`domain/needs.rs`, `domain/clock.rs`, `domain/memory.rs`)**:
   - Добавлена санитаризация `sanitize_need()` (`NaN`/`Infinity` $\to 50.0$, диапазон `[0.0, 100.0]`), проверка `.is_finite()` в `SimulationClock::advance` и в записи параметров памяти.
5. **Устранение окна потери WebSocket-дельт (`services/simulation/src/api/websocket.rs`)**:
   - `engine.broadcaster.subscribe(world_id)` перенесён **до** чтения `engine.get_world_state(...)`.
6. **Целостность БД и выборочная запись (`migrations/004_stage2_integrity.sql`, `persistence/database.rs`, `persistence/world_repository.rs`, `persistence/save_repository.rs`, `simulation/npc_scheduler.rs`)**:
   - Добавлена идемпотентная миграция `004_stage2_integrity.sql` (версия `4` в `schema_migrations`): `chk_npc_relationships_no_self` и `fk_npc_relationships_target_npc` (`ON DELETE CASCADE`).
   - Убрано маскирование ошибок сериализации `.unwrap_or_default()` $\to$ явный `?` (`PersistenceError::Serde`).
   - `save_repository.rs` выполняет `UPSERT` `npc_states` и `npc_profiles` только для изменённых (`dirty`) NPC; при гидрации старых Stage 1 сохранений выставляется `dirty.profile_or_needs = true` для сохранения дозаполненных профилей.
7. **Сквозная передача расписания и безопасность типов фронтенда (`domain/npc.rs`, `packages/shared-types/src/world.ts`, `events.ts`, `apps/web/src/stores/worldStore.ts`, `useWorldSession.ts`, `EntityInspector.tsx`)**:
   - `NpcState` теперь включает `schedule: Vec<ScheduleSlot>` (с `#[serde(default)]` для совместимости со Stage 1).
   - `ScheduleSlotSchema` добавлена в `@living-world/shared-types`, а `WorldDeltaEventSchema` принимает `player: PlayerStateSchema.nullable().optional()`.
   - `worldStore.applyDelta` безопасно обрабатывает `clock?: WorldClock | null`, убран `clock!` в `useWorldSession.ts`.
   - `EntityInspector.tsx` отображает актуальный блок «Распорядок дня» выбранного NPC.

---

## 4. Фактические результаты выполнения команд проверки

Все команды выполнены реально в чистой среде с новым кластером PostgreSQL и применением миграций `001`–`004` с нуля:

| Проверка | Команда | Результат |
|----------|---------|-----------|
| PostgreSQL + миграции с нуля | `initdb` + `CREATE DATABASE living_world_test` + `run_migrations` (`001..004`) | **PASS** (версии `[1, 2, 3, 4]` в `schema_migrations`, 8x параллельный вызов без deadlock) |
| Форматирование Rust | `cargo fmt --check` | **PASS** (код выхода `0`) |
| Статический анализ Rust | `cargo clippy --all-targets --all-features -- -D warnings` | **PASS** (`0` предупреждений, `0` ошибок) |
| Тесты Rust (unit + integration) | `cargo test --locked` | **PASS** — **30/30** unit + **22/22** integration (**52/52**, `0` failed) |
| Установка зависимостей JS | `npm ci` | **PASS** (`299` пакетов установлены) |
| Проверка типов TypeScript | `npm run typecheck` | **PASS** (`@living-world/shared-types` + `@living-world/web`, `0` ошибок) |
| Линтер фронтенда | `npm run lint` | **PASS** (`eslint src`, `0` ошибок) |
| Тесты фронтенда | `npm run test` | **PASS** — **8/8** тестов Vitest (`stage1.test.tsx`, `239ms`) |
| Production-сборка фронтенда | `npm run build:web` | **PASS** (`vite build`, 845 модулей за `5.91s`) |

---

## 5. Результаты интеграционных и сценарных проверок

Подтверждены автоматизированными тестами на реальном PostgreSQL, HTTP и WebSocket:
- **Полный 10-шаговый цикл перезапуска сервера** (`final_audit_full_10_step_server_restart_lifecycle`): создание мира $\to$ проверка 20 NPC и 16 направленных начальных связей $\to$ симуляция $\to$ изменение потребностей, кратковременной и долговременной памяти, отношений и индивидуального расписания $\to$ сохранение $\to$ полная остановка Axum-сервера и удаление `SimulationEngine` $\to$ запуск нового сервера и `SimulationEngine` на той же БД $\to$ восстановление всех 20 NPC, памяти, отношений, потребностей и расписания $\to$ продолжение автономной симуляции и движения NPC.
- **Конкурентное добавление воспоминания во время транзакции сохранения** (`audit_test1_concurrent_memory_added_during_save_is_not_lost`): память `M2`, добавленная во время блокировки транзакции `FOR UPDATE`, не помечается сохранённой и гарантированно записывается следующим автосохранением.
- **Миграции, идемпотентность, ограничения и откат** (`final_audit_migrations_idempotent_concurrent_and_rollback_safe`): 8 одновременных вызовов `run_migrations` проходят без ошибок; `CHECK (npc_id <> target_npc_id)` отклоняет самосвязи на уровне PostgreSQL; ошибочная DDL-транзакция откатывается без записи версии.
- **Переподключение WebSocket и live-дельты** (`final_audit_websocket_reconnect_resyncs_fresh_state_and_deltas`, `audit_test7_websocket_transmits_updated_npc_needs_delta`): повторное подключение получает актуальный `world.snapshot` с обновлёнными потребностями и расписанием и немедленно продолжает получать `world.delta`.
- **Явная проброска ошибок БД** (`final_audit_db_errors_propagate_not_masked`): закрытый пул PostgreSQL возвращает `Err`, а не маскируется под пустой мир.
- **Обратная совместимость со Stage 1** (`stage2_test10_legacy_stage1_database_save_loads_without_npc_profiles`, `stage2_test10_stage1_legacy_npc_json_hydrates_cleanly_preserving_id`): старые сохранения без таблиц `npc_profiles`/`npc_memories`/`npc_relationships` загружаются с сохранением всех 20 UUID и корректно дозаполняются.
- **Интеграция фронтенда Stage 2.0** (тест #12 в `apps/web/src/__tests__/stage1.test.tsx`): парсинг `world.delta` с `player: null`, безопасная обработка `npc.updated` без `clock`, обновление `needs`, `recentMemories`, `relationships` и `schedule` в `EntityInspector`.

---

## 6. Проверка производительности и масштабирования (20 / 100 / 500 / 1000 NPC)

Замеры выполнены реальным тестом `final_audit_performance_scaling_20_100_500_1000_npcs` (20 тиков на каждый масштаб, **unoptimized debug-сборка**):

| Количество NPC | Среднее время 1 тика (debug) | Время 20 тиков | Распределение LOD (Active / Nearby / Background) | NaN / Ошибки |
|----------------|------------------------------|----------------|--------------------------------------------------|--------------|
| **20 NPC** | `0.490 ms` | `9.79 ms` | `5 / 11 / 4` | `0` |
| **100 NPC** | `2.033 ms` | `40.66 ms` | `20 / 57 / 23` | `0` |
| **500 NPC** | `10.783 ms` | `215.66 ms` | `104 / 287 / 109` | `0` |
| **1000 NPC** | `22.934 ms` | `458.69 ms` | `206 / 575 / 219` | `0` |

Масштабирование строго линейное $O(N)$ (`~22 µs` на одного NPC в debug-режиме), все три уровня LOD (`Active`, `Nearby`, `Background`) корректно активируются, бюджет тика 10 Hz (`100 ms`) выдерживается с запасом более чем в 4 раза даже без release-оптимизаций.

---

## 7. Безопасность (регрессионная проверка)

Все проверки безопасности пройдены без регрессий:
- CSRF (проверка `Origin`/`Referer` с точным совпадением схемы, хоста и порта) — **PASS**;
- `HttpOnly` cookie, изоляция сессий и миров между клиентами — **PASS**;
- защита от брутфорса логина (`LoginRateLimiter`, 429 + `Retry-After`) — **PASS**;
- изоляция `TRUSTED_PROXIES` и защита от подделки `X-Forwarded-For` на реальном TCP reverse proxy — **PASS**;
- проверка `Origin` на WebSocket-подключениях — **PASS**.

---

## 8. Известные ограничения и рамки Stage 2.0

Для полной прозрачности зафиксированы следующие границы текущей реализации Stage 2.0:
1. **`WorldGenerationEngine` и таблица `world_chunks`**: реализован детерминированный каркас процедурной генерации чанков (`domain/world_generation.rs`) и таблица `world_chunks` в PostgreSQL (покрыто unit-тестом), но в Stage 2.0 активная игровая область ограничена каноническим районом Сигансины (`64×64`), поэтому потоковая подгрузка внешних чанков за стеной намеренно не подключена к основному тику (задел для будущих этапов).
2. **Предупреждение Vite о размере бандла (`621.35 kB` / `193.12 kB` gzip)**: связано с включением PixiJS 8 WebGL в основной чанк; на работоспособность и сборку не влияет, разделение на чанки (`manualChunks`) может быть выполнено при необходимости в следующих этапах.
3. **Зависимости dev-инструментария npm**: `npm audit` сообщает о 7 уязвимостях в транзитивных dev-зависимостях (присутствовавших в `package-lock.json`); обновление мажорных версий пакетов сознательно не выполнялось во избежание поломки совместимости `npm ci` и Node 18.

---

## 9. Инструкция запуска с нуля после распаковки архива

```bash
# 1. Распаковать архив
unzip living-world-stage2.0-FINAL.zip -d living-world
cd living-world

# 2. Запустить PostgreSQL и создать БД
createdb living_world

# 3. Запустить Rust-сервер (миграции 001..004 применятся автоматически при старте)
cd services/simulation
export DATABASE_URL="postgres://postgres:postgres@127.0.0.1:5432/living_world"
export ACCESS_CODE="shiganshina-local-dev"
export SESSION_SECRET="change-me-to-a-long-32-char-secret-key"
cargo run

# 4. В другом терминале собрать и запустить фронтенд
cd ../../
npm ci
npm run build:web
npm run dev:web
```

---

## 10. Итоговый вердикт по готовности Stage 2.0

**Stage 2.0 полностью закрыт и готов к переходу к следующему этапу.**  
Все выявленные критические, средние и скрытые дефекты исправлены, подтверждены 60 автоматизированными тестами (52 Rust + 8 Vitest), чистой сборкой без предупреждений `clippy`/`tsc`/`eslint` и проверкой масштабирования до 1000 NPC.
