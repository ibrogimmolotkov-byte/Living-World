# LIVING WORLD — STAGE 2.2: COMPLETE SYSTEM-WIDE MEMORY RELIABILITY AUDIT & FINAL REMEDIATION

**Дата:** 2026-12-20  
**Область:** Сквозной аудит и финальное исправление конвейера памяти NPC (`NPC Event → MemoryEntry → NpcMemory → Deferred Queue → Retry Queue → WAL → PostgreSQL Transaction → COMMIT → mark_persisted_ids → WAL cleanup`).  
**Базовая среда проверки:** Rust `1.100.1`, Cargo `1.100.1`, Node `v18.20.4`, PostgreSQL `15.20` (чистый кластер + все миграции `001`–`006`).

---

## 1. Обнаруженные дефекты и внесённые исправления

### 1.1. Атомарность WAL (Disk-Before-RAM) и восстановление после сбоев (`services/simulation/src/persistence/memory_wal.rs`)
- **Проблема:** Прежняя реализация могла обновлять внутренние структуры (`records`, `known_ids`) до подтверждённой записи и синхронизации на диск, не изолировала этапы отказа I/O и не очищала осиротевшие `.wal.tmp.*` файлы при старте.
- **Исправление:**
  - Введён абстрактный слой `WalFileSystem` с боевой реализацией `RealWalFileSystem` (`Open`, `Write`, `Flush`, `Sync`, `Rename`, `DirSync`, `Compaction`), выполняющей реальный `flush()`, `sync_all()` файла, атомарную перезапись через `.wal.tmp.<uuid>`, `fs::rename()` и `sync_all()` родительской директории.
  - Строгая инварианта **disk-before-RAM** в `record_entries()`, `remove_persisted()` (`mark_committed_ids()`) и `compact()`: `records` и `known_ids` изменяются **только после** успешного завершения дисковой операции. При любой ошибке возвращается типизированный `WalError::Io { stage, message, failed_entries }` с нетронутыми записями и неизменным состоянием в памяти.
  - При открытии WAL выполняется автоматическая очистка осиротевших `.wal.tmp.*` файлов и устойчивое восстановление при повреждённых (битых) строках в середине или хвосте файла, а также при пустом файле WAL.
  - Добавлена телеметрия `WalMetrics` (`accepted_count`, `rejected_count`, `retried_count`, `removed_committed_count`, `corrupt_lines_skipped`, `orphaned_tmp_cleaned`).

### 1.2. Жёсткий лимит WAL без молчаливой потери (`MAX_WAL_ENTRIES_PER_WORLD = 2048`)
- **Проблема:** При переполнении буфера WAL записи могли молча пропускаться (`continue`) или теряться без возврата ошибки вызывающему коду.
- **Исправление:**
  - При достижении `MAX_WAL_ENTRIES_PER_WORLD = 2048` новые записи никогда не отбрасываются молча и не вытесняют неподтверждённые записи: возвращается явная ошибка `Err(WalError::CapacityFull { world_id, limit, rejected })` с полным списком непринятых записей.
  - Удаление из WAL выполняется **исключительно после подтверждённого PostgreSQL `COMMIT`** через `remove_persisted()` / `mark_committed_ids()`. При откате транзакции или сбое пула БД все записи остаются в WAL.

### 1.3. Очередь повторной записи (`Retry Queue`) и явная маршрутизация переполнения (`domain/social.rs`, `simulation/social_engine.rs`, `simulation/tick.rs`, `simulation/engine.rs`)
- **Проблема:** `enqueue_memory_retry()` не возвращал `Result` с `#[must_use]`, а при заполнении локальной очереди (`MAX_PENDING_MEMORY_RETRIES = 64`) переполняющие записи могли теряться или игнорироваться; ошибки записи в WAL в фоне не отражались на состоянии мира.
- **Исправление:**
  - `enqueue_memory_retry()` теперь помечен `#[must_use]` и возвращает `Result<RetryEnqueueOutcome, RetryQueueFullError>`.
  - В `social_engine.rs` добавлен `execute_social_interaction_with_overflow(..., overflow_outbox)`, который явно обрабатывает `Result` для инициатора и получателя и направляет все записи при переполнении локальной очереди (`64`) в `overflow_outbox` с инкрементом `retry_queue_overflow_count`.
  - В `tick.rs` и `engine.rs` все переполненные записи из тиков и социальных взаимодействий маршрутизируются в `spool_overflow_to_wal()` → долговечный WAL.
  - При недоступности WAL `spool_overflow_to_wal()` возвращает явный `Err(WalError)`, инкрементирует `social_state.wal_write_failures` и помечает мир `dirty = true`, не заявляя об успешном сохранении.
  - В `save_world_internal()` при сбое транзакции PostgreSQL выполняется попытка чекпоинта в WAL; если WAL также недоступен, возвращается комбинированная ошибка (PG + WAL), а не молчаливое игнорирование.
  - Статический аудит production-кода (`services/simulation/src/`, вне `#[cfg(test)]`) подтвердил **0** вхождений `.unwrap_or(false)` и **0** проигнорированных `Result` (`let _ =`) на методах записи/повтора/WAL памяти.

---

## 2. Сохранённые лимиты системы памяти

Все архитектурные константы Stage 2.2 сохранены без изменений:
- `SHORT_TERM_CAPACITY = 16`
- `LONG_TERM_CAPACITY = 80`
- `LONG_TERM_HARD_LIMIT = 160`
- `DEFERRED_OVERFLOW_CAPACITY = 32`
- `MAX_PENDING_MEMORY_RETRIES = 64`
- `MAX_MEMORY_RETRIES_PER_TICK = 4`
- `MAX_WAL_ENTRIES_PER_WORLD = 2048`

---

## 3. Результаты реальной верификации

| Проверка | Команда | Результат |
| :--- | :--- | :--- |
| Rust форматирование | `cargo fmt --check` | **PASS** (0 расхождений) |
| Rust статический анализ | `cargo clippy --all-targets --all-features -- -D warnings` | **PASS** (0 warnings, 0 errors) |
| Rust unit-тесты (вкл. WAL 1–15, Retry 16/20, overflow, social, AI) | `cargo test --locked -- --test-threads=1` (`lib`) | **72 passed, 0 failed** |
| Rust интеграционные тесты (чистый PostgreSQL 15.20, миграции 001–006) | `cargo test --locked -- --test-threads=1` (`integration_tests`) | **41 passed, 0 failed** |
| Frontend TypeScript | `npm run typecheck` | **PASS** (`shared-types` + `web`) |
| Frontend ESLint | `npm run lint` | **PASS** (0 warnings, 0 errors) |
| Frontend Vitest | `npm run test` | **10 passed, 0 failed** |
| Frontend Production Build | `npm run build:web` | **PASS** (`vite build`, 845 modules) |
| **Итого тестов** | **Rust Unit + Rust PG Integration + Vitest** | **123 / 123 PASS** |

---

## 4. Покрытие ключевых сценариев надёжности памяти

- **WAL Fault Injection (тесты 1–15 в `persistence/memory_wal.rs`):** инъекция сбоев на этапах `Open`, `Write`, `Flush`, `Sync`, `Rename`, `DirSync`, `Compaction`; проверка неизменности `records`/`known_ids` при ошибке; восстановление при битой последней строке, битой средней строке, пустом файле WAL и осиротевших `.wal.tmp.*`; заполнение до `2048`, явная ошибка `WalError::CapacityFull` на 2049-й важной записи без потери и без вытеснения; удаление только после `COMMIT`; конкурентные записи и компактизация.
- **Retry Queue & Backpressure (`tick.rs`, `integration_tests.rs`):** переполнение локальной очереди (`64`) с маршрутизацией в `overflow_outbox` (`retry_test16_*`); явная ошибка `WalError::Io` + `wal_write_failures` + `dirty` при недоступности WAL и полное восстановление после возврата диска (`stage22_audit_test17_18_*`); сохранение двух разных событий с одинаковым текстом и разными UUID без ложной дедупликации (`retry_test20_*`); неблокирующие тики при полной очереди retry.
- **PostgreSQL Persistence & Restart (`integration_tests.rs`):** очистка WAL строго после `COMMIT` (`stage22_audit_test28_*`); идемпотентное повторное сохранение уже записанных в БД воспоминаний без дубликатов (`stage22_audit_test29_*`); масштабное восстановление после полного перезапуска движка — 10 NPC × 40 новых воспоминаний = 400 (+ 10 стартовых = 410 строк в PostgreSQL) с проверкой всех UUID (`stage22_audit_test30_*`); конкурентное создание воспоминаний + тики + сохранения; аварийный рестарт с восстановлением из WAL; частичный откат транзакции.

---

## 5. Известные эксплуатационные ограничения

- **Персистентный том для WAL:** В контейнерном деплое (Docker/Render/K8s) переменная окружения `MEMORY_WAL_PATH` должна указывать на смонтированный persistent volume; при размещении WAL в эфемерном `/tmp` файл журнала будет утрачен при пересоздании контейнера (но сохраняется при обычном перезапуске процесса).
- **Обратное давление при полном WAL (`2048` записей на мир):** При длительном простое PostgreSQL и исчерпании всех `2048` слотов WAL для одного мира дальнейшие переполняющие записи возвращают `WalError::CapacityFull` и требуют восстановления БД или освобождения слотов после `COMMIT`.
