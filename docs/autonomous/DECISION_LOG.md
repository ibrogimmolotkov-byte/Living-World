# LIVING WORLD — Журнал архитектурных решений (DECISION_LOG)

Формат записей: `ADR-NNN | Дата | Статус | Суть решения и обоснование`.

---

### ADR-001 | 2026-12-18 | ACCEPTED — Серверно-авторитетная симуляция на Rust + PostgreSQL + PixiJS
- **Решение:** Вся логика времени, NPC, потребностей, памяти, отношений и сохранений выполняется на сервере (Rust / Axum / Tokio / SQLx / PostgreSQL). Клиент (React / TypeScript / PixiJS) отвечает только за визуализацию, ввод и синхронизацию через REST + WebSocket (`world.snapshot` / `world.delta`).
- **Обоснование:** Исключает рассинхронизацию, потерю прогресса на мобильном Safari и подделку состояния на клиенте.

### ADR-002 | 2026-12-20 | ACCEPTED — Точечная пометка сохранённых воспоминаний (`mark_persisted_ids`)
- **Решение:** После `COMMIT` транзакции PostgreSQL помечаются `persisted = true` только те `Uuid` воспоминаний, которые реально попали в снимок транзакции. Вызов `mark_all_persisted()` запрещён.
- **Обоснование:** Исключает потерю воспоминаний, добавленных параллельно во время выполнения транзакции сохранения.

### ADR-003 | 2026-12-20 | ACCEPTED — Жёсткие границы памяти и двухуровневое переполнение
- **Решение:** Сохранены фиксированные константы: `SHORT_TERM_CAPACITY = 16`, `LONG_TERM_CAPACITY = 80`, `LONG_TERM_HARD_LIMIT = 160`, `DEFERRED_OVERFLOW_CAPACITY = 32`, `MAX_PENDING_MEMORY_RETRIES = 64`, `MAX_MEMORY_RETRIES_PER_TICK = 4`, `MAX_WAL_ENTRIES_PER_WORLD = 2048`. Важные (`importance >= 0.75`) и несохранённые записи не вытесняются.
- **Обоснование:** Предотвращает неограниченный рост RAM и гарантирует сохранность критической памяти NPC.

### ADR-004 | 2026-12-20 | ACCEPTED — Атомарность WAL (disk-before-RAM) и явное обратное давление
- **Решение:** `MemoryRetrySpool` обновляет внутренние структуры только после подтверждённого `flush()` + `sync_all()` / атомарного `rename()` + `sync_all()` родительской директории. При достижении `2048` возвращается `WalError::CapacityFull`; `enqueue_memory_retry()` возвращает `#[must_use] Result<RetryEnqueueOutcome, RetryQueueFullError>`.
- **Обоснование:** Исключает расхождение между RAM-индексом WAL и диском и устраняет молчаливые потери записей.

### ADR-005 | 2026-12-20 | ACCEPTED — Закрытие WAL-01, WAL-02 и WAL-03 (Stage 2.2.4)
- **Решение:**
  1. `RealWalFileSystem::append_lines_durable` формирует единый буфер строк с фреймингом `v1:<crc32_ieee>|<json>` (с обратной совместимостью для legacy JSONL) и при любой ошибке `write_all`/`flush`/`sync_all` откатывает файл к `original_len` (`set_len` + `sync_all`).
  2. `WorldSocialState::wal_retry_outbox` + `SimulationEngine::flush_overflow_to_wal_background()` сохраняют все неподтверждённые записи при `WalError::Io`, `WalError::CapacityFull` и `JoinError` (паника/отмена `spawn_blocking`), а также при сбое spill-back после `COMMIT`, автоматически повторяя запись на следующих тиках и при `save_world`.
  3. `AppConfig::memory_wal_path` обязателен и не может указывать в `temp_dir()` в `APP_ENV=production`; `SimulationEngine::try_new()` / `try_with_memory_wal_path()` завершаются явной ошибкой без тихого fallback на `/tmp`.
- **Обоснование:** Полностью закрывает риски частичной записи, потери данных при панике фоновых задач и скрытой деградации WAL к эфемерному хранилищу.

### ADR-006 | 2026-12-20 | ACCEPTED — Google Drive как внешнее постоянное хранилище состояния автономной разработки
- **Решение:** Управляющие документы (`Governance/`) и неизменяемые версионированные ZIP-снимки (`Backups/`) хранятся в папке Google Drive `LIVING WORLD — Autonomous Control`, с зеркалированием в `docs/autonomous/` внутри проекта.
- **Обоснование:** Обеспечивает надёжное восстановление между независимыми запусками задач без перезаписи прошлых версий.

### ADR-007 | 2026-12-20 | ACCEPTED — Безопасное восстановление мьютекса WAL после паники (`lock_inner`)
- **Решение:** В `MemoryRetrySpool` все 6 вызовов `.lock().expect(...)` заменены на `lock_inner()` с восстановлением `poisoned.into_inner()` и предупреждением в лог.
- **Обоснование:** Обнаружено в ходе реального теста `JoinError` в Stage 2.2.4: паника внутри `spawn_blocking` отравляла `std::sync::Mutex`, блокируя дальнейшую работу WAL. Благодаря инварианту disk-before-RAM состояние `records`/`known_ids` при панике ввода-вывода остаётся полностью консистентным, поэтому восстановление безопасно.


## Cycle #2 — Stage 2.3.1 (2026-12-21)

- **ADR-2.3.1-01 (Модуль `domain/daily_life.rs`)**: Выделен независимый доменный модуль с `ProfessionKind` (14 категорий, покрывающих всех 20 канонических жителей Сигансины), `WorkShift` (с безопасной поддержкой ночных смен и защитой от нулевой длительности), `WorkplaceProfile`, `SkillProgress` (`SkillMasteryTier` от `Novice` до `Master`), `WorkDuty` и `DailyWorkProfile`.
- **ADR-2.3.1-02 (Идемпотентная миграция `007_stage2_3_autonomous_daily_life.sql`)**: Созданы 3 нормализованные таблицы (`npc_work_profiles`, `npc_work_skills`, `npc_work_duties`) с внешними ключами `ON DELETE CASCADE` и индексами по `world_id`/`npc_id`. Загрузка из старых схем (Stage 1–2.2) защищена через `is_legacy_schema_error`, а недостающие профили детерминированно восстанавливаются в `hydrate_npcs_from_states_with_daily_life` с пометкой `dirty.work_profile = true`.
- **ADR-2.3.1-03 (Защита от конкурентных сохранений и `NaN`/`Infinity`)**: Все мутации `work_profile` вызывают `mark_work_profile_dirty()`, увеличивая `mutation_generation`, благодаря чему конкурентные сохранения никогда не сбрасывают новые изменения. По итогам независимого аудита (Gate 4) добавлен `finite_clamp` и проверка `is_finite()` во все расчёты прогресса обязанностей, XP и усталости.
- **ADR-2.3.1-04 (Обратная совместимость JSON-снимков)**: В `NpcState` добавлено поле `#[serde(default)] pub work_summary: Option<WorkProfileSummary>`, что гарантирует 100% совместимость со снимками Stage 1–2.2 и фронтендом без нарушения контрактов.


## Cycle #3 — Stage 2.3.2 (2026-12-22)

- **ADR-2.3.2-01 (Индивидуальный план дня `DailyPlan` / `PlannedBlock`)**: В `domain/daily_life.rs` добавлены `PlanBlockKind` (8 типов блоков: `MorningRoutine`, `WorkShift`, `WorkBreak`, `PersonalErrand`, `SocialMeeting`, `MeaningfulLeisure`, `EveningRest`, `NightSleep`), `PlanBlockStatus` (`Pending`, `Active`, `Completed`, `Skipped`), `PlannedBlock`, `DailyPlan` и компактный `DailyPlanSummary`. Детерминированный билдер `build_daily_plan_for_npc()` формирует 24-часовой непересекающийся план с учётом профессии и смены (`DailyWorkProfile`), характера и привычек (`Personality`, `NpcIdentity`), потребностей и усталости (`NpcNeeds`, `work_fatigue`) и лучших позитивных социальных связей (`RelationshipBook`).
- **ADR-2.3.2-02 (Мягкая интеграция с Utility AI без регрессии выживания)**: В `decision_engine.rs` активный блок плана даёт мягкий бонус (`+0.08..+0.18`) только в спокойной обстановке (`WorldEventKind::Calm`) и при отсутствии срочных физиологических/защитных потребностей (`hunger >= 40`, `thirst >= 40`, `sleep >= 30`, `rest >= 30`, `safety >= 50`), не перезаписывая персонализированные цели общения с близкими жителями и избегание соперников. По итогам Gate 4 усилена защита от `NaN` в `block.priority` перед расчётом бонуса.
- **ADR-2.3.2-03 (Автоматическая перестройка плана и идемпотентная миграция `008`)**: В `npc_scheduler.rs` при наступлении нового игрового дня (`plan_date != work_date`) план перестраивается автоматически с инкрементом `rebuilt_count`, а прогресс блоков отслеживается в `sync_progress_for_hour()`. Добавлена миграция `008_stage2_3_2_daily_plans.sql` (`npc_daily_plans`, `npc_daily_plan_blocks`), транзакционное сохранение/загрузка с `is_legacy_schema_error` и детерминированный backfill для сохранений Stage 1–2.3.1.

## ADR-009 (2026-12-23, Cycle #4 — Stage 2.3.3): Ограниченная динамическая адаптация планов и дифференцированный отдых
- **Контекст**: В Stage 2.3.2 каждый NPC получил индивидуальный `DailyPlan`, но план не перестраивался внутри дня при сильной усталости, стрессе/конфликтах или мировых событиях, а отдых восстанавливал показатели однородно.
- **Решение**:
  1. Ввести `DailyPlan::adapt_to_context(...)` с 6 детерминированными триггерами (`GateAlarm`, `SevereFatigue`, `EmotionalDistress`, `SuddenRain`, `MarketBell`, `SocialSupport`), жёстким лимитом `MAX_DAILY_PLAN_ADAPTATIONS = 6` на игровой день и per-hour/per-day cooldown-защитой от дребезга (thrashing).
  2. Ввести `LeisureStyle::{SocialTavern, ScenicWalk, QuietSolitude}` и `compute_meaningful_rest_effect(...)`, дифференцирующий восстановление `work_fatigue`, `rest`, `social`, `belonging`, `stress`, `loneliness`, `joy` и `contentment` с защитой от `NaN`/`Infinity`.
  3. Добавить идемпотентную миграцию `009_stage2_3_3_plan_adaptations.sql` (расширение `npc_daily_plans` + таблица `npc_daily_plan_adaptations`) с двухступенчатым legacy-fallback в `WorldRepository::load_world_full` (100% совместимость со Stage 1–2.3.2).
- **Последствия**: Планы NPC живо реагируют на события и внутреннее состояние без осцилляций, данные полностью переживают рестарт PostgreSQL, 149/149 автотестов пройдены без регрессий.


## Stage 2.3.4 — Рабочий кандидат (2026-12-23, не VERIFIED)
- ADR-2.3.4-01: миграция 010 сохраняет действительный стиль отдыха и использует legacy-снимок, если старой записи не хватает поля. Изменение стиля без нового события отмечает план dirty.
- ADR-2.3.4-02: схемы TypeScript/Zod сохраняют серверные workSummary и dailyPlanSummary; отсутствующие/nullable сводки допустимы для старых сохранений.
- ADR-2.3.4-03: HUD переделан по отдельному запросу пользователя без добавления фиктивной экономики, инвентаря, боевых действий или диалогов.
- Критерии верификации остаются неизменными; не ослаблять старые тайминги для получения зелёного результата.

- ADR-2.3.4-04: MapCanvas откладывает первичную загрузку до готовности рендерера и проверяет идентичность карты, чтобы повторный эффект не создавал карту дважды; загрузка нового мира сохраняется.
