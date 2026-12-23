# LIVING WORLD — STAGE 2.0: RELEASE AUDIT & FINAL VERIFICATION REPORT

Дата: 2026-12-20  
Релизный архив: `living-world-stage2.0-RELEASE.zip`  
Охват: полный сквозной аудит и исправление всего проекта LIVING WORLD Stage 2.0 (Rust/Axum backend, PostgreSQL + миграции `001`–`004`, NPC Simulation Engine, WebSocket/REST API, `@living-world/shared-types`, React + PixiJS 8 frontend).

---

## 1. Все обнаруженные ошибки (полный сводный реестр)

### A. Обязательный список проверок и ранее выявленные дефекты (1–15)
1. **Race condition при сохранении NPC Memory (`simulation/engine.rs`, `domain/memory.rs`)** — подтверждено и закреплено: отслеживание точных `Uuid` воспоминаний, попавших в транзакцию (`mark_persisted_ids`), без глобального `mark_all_persisted()`.
2. **Начальные отношения NPC (`persistence/world_repository.rs`)** — все 16 направленных связей (8 пар жителей Сигансины) сохраняются в `npc_relationships` при создании мира и восстанавливаются после перезапуска.
3. **Кратковременная память при восстановлении (`simulation/npc_scheduler.rs`, `domain/memory.rs`)** — `hydrate_npcs_from_states_with_schedules` сохраняет пустую, только кратковременную, только долговременную и смешанную память без подмены шаблонами.
4. **Загрузка и использование `schedule_json` (`persistence/world_repository.rs`, `simulation/npc_scheduler.rs`)** — индивидуальные расписания загружаются из PostgreSQL, восстанавливаются в `NpcAgent.schedule` и `NpcState.schedule`, передаются по REST/WebSocket и отображаются в UI.
5. **Передача изменений Needs через `WorldDelta` (`simulation/npc_scheduler.rs`, `simulation/tick.rs`)** — отслеживается дельта потребностей относительно `last_broadcast_needs` (`>= 1.0`) и настроения (`> 0.015`), изменения гарантированно попадают в `world.delta`.
6. **Маскирование ошибок PostgreSQL (`persistence/world_repository.rs`, `persistence/save_repository.rs`)** — оставлены только явные fallback-проверки на SQLSTATE `42P01` (совместимость со Stage 1); все остальные ошибки БД и JSON-сериализации/десериализации пробрасываются через `?` (`PersistenceError`).
7. **Честный статус `WorldGenerationEngine` (`domain/world_generation.rs`)** — исправлена ссылка на миграцию (`003_stage2_living_world.sql`), добавлена константа `STAGE2_PROTOTYPE_ONLY = true` и метод `is_integrated_in_runtime() -> bool { false }`.
8. **Вытеснение кратковременной памяти в `recent_highlights()` (`domain/memory.rs`)** — зарезервировано до 4 слотов под непродвинутые кратковременные воспоминания.
9. **Пространственная сетка поиска соседей (`simulation/tick.rs`)** — $O(N^2)$ заменён на сетку `8×8` тайлов.
10. **Utility AI и память/отношения (`simulation/decision_engine.rs`)** — подключены `memory.recent_emotional_bias()` и `relationship_book.get(nearby_npc_id)` (`Friend`/`Family` vs `Rival`).
11. **Порядок подписки WebSocket (`api/websocket.rs`)** — `subscribe()` вызывается до `get_world_state()`.
12. **Очистка и идемпотентность `migrations/004_stage2_integrity.sql`** — объединены проверки в единый блок `DO $$` с предварительной очисткой невалидных/осиротевших строк перед добавлением `CHECK` и `FOREIGN KEY`.
13. **Dirty flags при конкурентном сохранении (`simulation/engine.rs`, `persistence/save_repository.rs`)** — per-NPC `mutation_generation` и выборочная запись `npc_states`/`npc_profiles` только для изменённых NPC (плюс `profile_or_needs = true` при гидрации Stage 1).
14. **Сериализация и защита от `NaN`/`Infinity` (`domain/needs.rs`, `domain/clock.rs`, `domain/memory.rs`)** — санитаризация `NaN`/`Infinity` и строгий диапазон `[0.0, 100.0]`.
15. **Совместимость frontend/backend (`packages/shared-types`, `apps/web`)** — добавлена `ScheduleSlotSchema`, `player: PlayerStateSchema.nullable().optional()`, безопасный `clock?: WorldClock | null` в `worldStore.applyDelta`, отображение расписания в `EntityInspector.tsx`.

### B. Дополнительно обнаруженные скрытые проблемы (выявлены и исправлены в данном цикле)
16. **Устаревшая пространственная сетка на фазе социальных встреч (`simulation/tick.rs`)** — `spatial_grid` строился до перемещения NPC и не обновлялся перед фазой встреч (`tick_counter % 5 == 0`), из-за чего NPC, пересекшие границу ячейки `8×8` или проснувшиеся за текущий тик, могли не находить друг друга.
17. **Скрытые `.unwrap_or_default()` и `.ok()` при чтении из PostgreSQL (`persistence/world_repository.rs`)** — `serde_json::from_value(p_val).unwrap_or_default()`, `serde_json::from_value(n_val).unwrap_or_default()`, `if let Ok(...)` для `schedule_json` и `row.try_get("snapshot_json").ok()` могли тихо скрывать повреждённые JSONB или ошибки колонок.
18. **Окно устаревших буферизованных дельт в WebSocket (`api/websocket.rs`)** — при подписке до `get_world_state()` в канале `rx` могла оказаться дельта, уже включённая в снимок, что приводило бы к кратковременному откату состояния на клиенте.
19. **Блокировка 10Hz тика автосохранением (`simulation/engine.rs`)** — `engine.autosave_dirty_worlds().await` выполнялся синхронно внутри 10Hz цикла тиков; медленный коммит PostgreSQL тормозил симуляцию всех миров.
20. **Вытеснение несохранённой долговременной памяти (`domain/memory.rs`)** — при переполнении `LONG_TERM_CAPACITY` (64) алгоритм мог удалить только что созданную несохранённую запись вместо уже сохранённой в PostgreSQL.
21. **Защита от самосвязей перед записью в БД (`world_repository.rs`, `save_repository.rs`)** — добавлен фильтр `rel.target_npc_id == npc_id`, гарантирующий, что ошибка `chk_npc_relationships_no_self` не сможет сорвать транзакцию сохранения.
22. **Откат состояния при out-of-order дельтах на фронтенде (`apps/web/src/stores/worldStore.ts`, `services/websocket.ts`)** — `applyDelta` и `setClock` не проверяли монотонность `revision`, а `WorldWebSocketClient` молча отбрасывал кадры, не прошедшие Zod-валидацию.

---

## 2. Все выполненные исправления

- **Пространственная сетка (`tick.rs`)**: пересборка `spatial_grid` по актуальным координатам после перемещения NPC перед фазой встреч (`tick_counter % 5 == 0`); покрыто тестом на пересечение границы ячейки `x=7.8 <-> x=8.4`.
- **PostgreSQL-репозиторий (`world_repository.rs`, `save_repository.rs`)**: убраны все `.unwrap_or_default()` и `.ok()` на чтении/десериализации (`personality_json`, `needs_json`, `schedule_json`, `snapshot_json`), добавлена защита от самосвязей, выборочная запись по `dirty`-флагам.
- **Миграция `004_stage2_integrity.sql`**: объединена в единый чистый блок `DO $$` без дублирования, с безопасной предочисткой невалидных/осиротевших строк перед добавлением `chk_npc_relationships_no_self` и `fk_npc_relationships_target_npc`.
- **WebSocket (`api/websocket.rs`)**: фиксация `(min_revision, min_iso)` из начального/ресинхронизированного снимка и отбрасывание любых устаревших буферизованных дельт.
- **Фоновый цикл симуляции (`simulation/engine.rs`)**: автосохранение вынесено в отдельную неблокирующую `tokio::spawn`-задачу с `AtomicBool`-защитой от наложения.
- **Память (`domain/memory.rs`)**: приоритетное вытеснение уже сохранённых (`persisted == true`) записей при достижении `LONG_TERM_CAPACITY`.
- **Прототип генерации (`domain/world_generation.rs`)**: исправлен путь миграции в комментариях и добавлены явные маркеры `STAGE2_PROTOTYPE_ONLY = true` / `is_integrated_in_runtime() == false`.
- **Фронтенд (`worldStore.ts`, `websocket.ts`, `EntityInspector.tsx`, `useWorldSession.ts`, `shared-types`)**: добавлена монотонная защита `if (revision < prev.revision) return prev`, логирование ошибок схемы WebSocket, отображение расписания NPC и полная совместимость схем.

---

## 3. Изменённые файлы

- `migrations/004_stage2_integrity.sql`
- `services/simulation/src/persistence/database.rs`
- `services/simulation/src/persistence/world_repository.rs`
- `services/simulation/src/persistence/save_repository.rs`
- `services/simulation/src/domain/needs.rs`
- `services/simulation/src/domain/clock.rs`
- `services/simulation/src/domain/memory.rs`
- `services/simulation/src/domain/npc.rs`
- `services/simulation/src/domain/world_generation.rs`
- `services/simulation/src/simulation/decision_engine.rs`
- `services/simulation/src/simulation/tick.rs`
- `services/simulation/src/simulation/npc_scheduler.rs`
- `services/simulation/src/simulation/engine.rs`
- `services/simulation/src/api/websocket.rs`
- `services/simulation/tests/integration_tests.rs`
- `packages/shared-types/src/world.ts`
- `packages/shared-types/src/events.ts`
- `apps/web/src/stores/worldStore.ts`
- `apps/web/src/services/websocket.ts`
- `apps/web/src/features/world/useWorldSession.ts`
- `apps/web/src/features/player/EntityInspector.tsx`
- `apps/web/src/__tests__/stage1.test.tsx`
- `STAGE_2_0_RELEASE_AUDIT.md`

---

## 4. Результаты реальных тестов (все 63 теста выполнены фактически)

| Инструмент / Набор | Команда | Результат |
|--------------------|---------|-----------|
| Rust форматирование | `cargo fmt --check` | **PASS** (`exit 0`) |
| Rust линтер | `cargo clippy --all-targets --all-features -- -D warnings` | **PASS** (`0` warnings, `0` errors) |
| Rust unit-тесты | `cargo test --locked --lib` | **PASS** — **32/32** (`1.20s`) |
| Rust PostgreSQL/HTTP/WS тесты | `cargo test --locked --test integration_tests` | **PASS** — **22/22** (`2.10s`) |
| Установка JS-зависимостей | `npm ci` | **PASS** (`299` пакетов) |
| TypeScript проверка типов | `npm run typecheck` | **PASS** (`0` ошибок) |
| ESLint | `npm run lint` | **PASS** (`0` ошибок) |
| Vitest фронтенд-тесты | `npm run test` | **PASS** — **9/9** (`244ms`) |
| Production-сборка Vite | `npm run build:web` | **PASS** (`845` модулей за `5.21s`) |

---

## 5. Результаты PostgreSQL и миграций

- Инициализирован чистый кластер PostgreSQL (`initdb`) и создана БД `living_world_test`.
- Применены миграции `001_initial_world.sql`, `002_session_isolation.sql`, `003_stage2_living_world.sql`, `004_stage2_integrity.sql` с нуля.
- Подтверждено `schema_migrations = [1, 2, 3, 4]`.
- 8 одновременных вызовов `run_migrations` под `pg_advisory_xact_lock` завершились без deadlock и без дублирования.
- Подтверждён отказ PostgreSQL на попытке вставить самосвязь (`chk_npc_relationships_no_self`) и чистый откат ошибочной DDL-транзакции (`final_audit_migrations_idempotent_concurrent_and_rollback_safe`).
- Подтверждена обратная совместимость со Stage 1 (`stage2_test10_legacy_stage1_database_save_loads_without_npc_profiles`) и явная проброска ошибок закрытого пула (`final_audit_db_errors_propagate_not_masked`).

---

## 6. Результаты восстановления после полного перезапуска

Выполнен реальный 10-шаговый интеграционный тест `final_audit_full_10_step_server_restart_lifecycle`:
1. Создан мир с 20 жителями Сигансины и 16 направленными начальными связями.
2. Проведена автономная симуляция.
3. Изменены потребности (`hunger = 33.5`), добавлены кратковременное и долговременное воспоминания, изменены отношения и назначено индивидуальное расписание из 3 слотов.
4. Выполнено сохранение в PostgreSQL через REST API (`POST /api/v1/worlds/:id/save`).
5. **Полностью остановлен Axum-сервер (`server_1.abort()`) и удалён `SimulationEngine` (`drop(engine_1)`)**.
6. Запущен новый экземпляр `SimulationEngine` и новый Axum-сервер против той же БД PostgreSQL.
7. Мир загружен из PostgreSQL — подтверждено точное восстановление всех 20 UUID, потребностей, кратковременной и долговременной памяти, отношений и индивидуального расписания.
8. Симуляция продолжена на новом сервере — подтверждено живое движение и автономные решения NPC.

---

## 7. Результаты нагрузочных тестов (20 / 100 / 500 / 1000 NPC)

Замеры выполнены реальным тестом `final_audit_performance_scaling_20_100_500_1000_npcs` (20 тиков на масштаб, **unoptimized debug-сборка**):

| Масштаб | Средний тик (debug) | 20 тиков | Распределение LOD (Active / Nearby / Background) | NaN / Ошибки |
|---------|---------------------|----------|--------------------------------------------------|--------------|
| **20 NPC** | `1.006 ms` | `20.11 ms` | `5 / 11 / 4` | `0` |
| **100 NPC** | `2.896 ms` | `57.91 ms` | `20 / 57 / 23` | `0` |
| **500 NPC** | `13.865 ms` | `277.30 ms` | `104 / 287 / 109` | `0` |
| **1000 NPC** | `25.058 ms` | `501.15 ms` | `206 / 575 / 219` | `0` |

Масштабирование линейное $O(N)$ (`~25 µs` на NPC в debug-сборке), все три уровня LOD активны, запас до бюджета 10Hz-тика (`100 ms`) — ~4x даже без `--release`.

---

## 8. Оставшиеся ограничения и аудит зависимостей

1. **Уязвимости npm (`npm audit` — 7 advisories, все требуют SemVer major upgrade)**:
   - `vite` (`<=6.4.2`, critical/moderate) и `esbuild` (`<=0.24.2`, moderate) $\to$ исправление требует `vite@8.x` (Node `20.19+` / `>=22`).
   - `vitest` (`<3.2.6`, critical), `@vitest/mocker` (moderate), `tinypool` (`<=2.1.2`, critical), `vite-node` (moderate) $\to$ dev/test-зависимости, исправление требует `vitest@5.x` (Node `20.19+` / `>=22`).
   - `zod` (`<4.6.6`, high, GHSA-mrhx-c7xc-m3w5) $\to$ исправление требует breaking major `zod@4.x`.
   - **Причина невыполнения автообновления**: текущая среда работает на Node `v18.20.4`, где `vite 8` / `vitest 5` несовместимы по `engines`, а `zod 4` несёт breaking API changes. В production-бандле браузера `vitest`/`esbuild`/`tinypool`/`vite-node` не исполняются; переход на Node 22 LTS + `vite 8`/`vitest 5`/`zod 4` рекомендуется выполнить отдельным инфраструктурным обновлением.
2. **`WorldGenerationEngine` (`domain/world_generation.rs`)**: является детерминированным прототипом-фундаментом (помечен `STAGE2_PROTOTYPE_ONLY = true`), не подключён к активному тику канонической Сигансины (`64×64`).
3. **Размер бандла Vite**: предупреждение для `index-*.js` (`621.48 kB` / `193.18 kB` gzip) из-за PixiJS 8 WebGL; на работоспособность не влияет.

---

## 9. Непроверенные функции (ограничения headless-среды)

- Реальный рендеринг WebGL2/GLSL на физическом iPhone Safari и замер FPS на мобильном GPU (в headless-контейнере Linux нет физического iOS-устройства; логика камеры, `gesturestart`, `webglcontextlost`/`webglcontextrestored`, WebSocket visibility-resume и HUD проверены через Vitest/jsdom и production-сборку).
- Запуск `cargo audit` (утилита `cargo-audit` не установлена в контейнере, а внешняя сеть для установки crates не использовалась).

---

## 10. Финальный статус Stage 2.0

**STAGE 2.0 — RELEASE READY (ЗАВЕРШЁН).**  
Все 15 обязательных пунктов и 7 дополнительно выявленных скрытых дефектов исправлены, подтверждены 63 автоматизированными тестами (32 Rust unit + 22 Rust PostgreSQL/HTTP/WS integration + 9 Vitest), чистой компиляцией без предупреждений и проверенным архивом `living-world-stage2.0-RELEASE.zip`.
