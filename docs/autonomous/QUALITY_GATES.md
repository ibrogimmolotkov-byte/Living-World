# LIVING WORLD — Обязательные критерии приёмки (QUALITY_GATES)

Ни один подэтап и ни одна стадия не могут получить статус `COMPLETED` / `VERIFIED` в `ROADMAP_STATE.md`, пока **все** пункты ниже не подтверждены реальным запуском команд в текущей сессии.

---

## Gate 1 — Сборка и статический анализ (Backend Rust)
- `cargo fmt --check` — код выхода `0`, 0 расхождений форматирования.
- `cargo clippy --all-targets --all-features -- -D warnings` — код выхода `0`, **0 предупреждений**.
- Статический аудит критических путей памяти/WAL/БД (`services/simulation/src/`, вне `#[cfg(test)]`):
  - `0` вхождений `.unwrap_or(false)` на операциях записи памяти, retry или WAL.
  - `0` проигнорированных `Result` (`let _ =`) на `record_rich`, `push_long_term`, `retry_push_long_term`, `enqueue_memory_retry`, `record_entries`, `remove_persisted`, `spool_overflow_to_wal`.

## Gate 2 — Реальные автоматические тесты на чистом PostgreSQL
- Поднять свежий кластер PostgreSQL (`15.20` или совместимый), применить все миграции `001`..`N` с нуля.
- Выполнить `cargo test --locked -- --test-threads=1`.
- Все unit-тесты (`src/lib.rs`) и все интеграционные тесты (`tests/integration_tests.rs`) — **100% PASS, 0 failed, 0 ignored**.
- Обязательно должны пройти новые целевые тесты текущего подэтапа + полная регрессия Stage 1, Stage 2.0, Stage 2.1, Stage 2.2 (включая перезапуск сервера и обратную совместимость старых сохранений).

## Gate 3 — Frontend (TypeScript, React, PixiJS)
- `npm run typecheck` (`@living-world/shared-types` + `@living-world/web`) — **PASS**.
- `npm run lint` (`eslint src`) — **PASS** (0 ошибок, 0 предупреждений).
- `npm run test` (Vitest) — **100% PASS**.
- `npm run build:web` (`vite build`) — успешная production-сборка.

## Gate 4 — Независимый аудит (до закрытия этапа)
- Проверка diff и затронутых подсистем на:
  - скрытые гонки (race conditions), потерю данных при откатах/паниках/частичной записи;
  - деградацию производительности (бенчмарки 20/100/500/1000 NPC);
  - нарушения безопасности (auth, CSRF, rate-limit, SQL-инъекции, утечка секретов/путей).
- Все найденные замечания исправляются с полным повторным прогоном Gate 1–3.

## Gate 5 — Резервное копирование и целостность артефакта
- Собрать версионированный ZIP-архив (например, `living-world-stage2.2.4-verified-YYYYMMDD-HHMM.zip`) без `node_modules/`, `target/`, `dist/`, `.env`, `.git/`, `*.log`, `*.jsonl`, `*.wal.tmp.*`.
- Проверить архив через `zipfile.ZipFile.testzip() is None` и убедиться в отсутствии запрещённых файлов.
- Загрузить новый архив в Google Drive (`LIVING WORLD — Autonomous Control/Backups/`) **без удаления и без перезаписи предыдущей подтверждённой версии**.
- Обновить `ROADMAP_STATE.md`, `DECISION_LOG.md` (если были архитектурные решения) и `NEXT_TASK.md` как локально, так и в Google Drive (`Governance/`).

---

## Правило при провале любого Gate
- Статус этапа остаётся `IN_PROGRESS` или переводится в `BLOCKED` (если требуется решение пользователя).
- Переход к следующему подэтапу / стадии **категорически запрещён**.
