# LIVING WORLD — ROADMAP STATE

Обновлено: `2026-12-23` (кандидат Stage 2.3.4 — IN_PROGRESS; релиз 2.3.3 остаётся последним VERIFIED)

## Актуальный статус стадий

| Стадия / Подэтап | Статус | Подтверждённый релиз | Примечание |
| :--- | :--- | :--- | :--- |
| Stage 1 — Core World & Isometric Engine | COMPLETED | baseline | 20 канонических жителей, карта 64×64, WebGL/PixiJS, auth/WS/PG |
| Stage 2.0 — Needs, Personality & Utility AI | COMPLETED | baseline | 7 потребностей, 8 черт характера, расписания, память |
| Stage 2.1 — Deep Identity, Emotions & Autobiography | COMPLETED | baseline | Профиль, эмоции, слои памяти, эволюция характера |
| Stage 2.2 — Social World, Rumors, Reputation & Groups | COMPLETED | `living-world-stage2.2.3-baseline-20261220.zip` | 14D отношения, слухи, репутация, группы, миграция 006 |
| Stage 2.2.4 — WAL Hardening (WAL-01/02/03) | COMPLETED | `living-world-stage2.2.4-verified-20261220.zip` | CRC32, rollback, запрет silent temp WAL; 127/127 PASS |
| Stage 2.3.1 — Professions, Shifts, Workplaces & Duties | COMPLETED | `living-world-stage2.3.1-verified-20261221.zip` | 14 профессий, смены, навыки, обязанности, миграция 007; 135/135 PASS |
| Stage 2.3.2 — Individual DailyPlan & PlannedBlock | COMPLETED | `living-world-stage2.3.2-verified-20261222.zip` | Индивидуальные дневные планы, 8 типов блоков, миграция 008; 142/142 PASS |
| **Stage 2.3.3 — Dynamic Plan Adaptation & Meaningful Rest** | **COMPLETED** | **`living-world-stage2.3.3-verified-20261223.zip`** | **Адаптация планов (6 триггеров, лимит 6/день + cooldown), 3 стиля осмысленного отдыха, миграция 009; 149/149 PASS** |
| **Stage 2.3.4 — Daily Life Persistence Audit, Regression & Load (20–1000 NPC)** | **IN_PROGRESS** | — | Кандидат с исправленной персистентностью и HUD; старые пороги латентности не подтверждены |
| Stage 2.4 — Society & Economy | PLANNED | — | Экономика, производство, торговля, ресурсы и экономические связи |
| Stage 2.5 — Families & Generations | PLANNED | — | Семьи, дети, взросление, родственные связи и поколения |

## Метрики последнего подтверждённого релиза (`Stage 2.3.3`)
- **Quality Gate 1 (`cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`)**: PASS (0 warnings, 0 errors)
- **Quality Gate 2 (`cargo test --locked -- --test-threads=1` на PostgreSQL 15.20)**: PASS — **84/84** unit + **55/55** PostgreSQL integration (**139/139** Rust)
- **Quality Gate 3 (`npm run typecheck`, `lint`, `test`, `build:web`)**: PASS — **10/10** Vitest, чистая production-сборка Vite
- **Quality Gate 4 (Static & Safety Audit)**: PASS — 0 `unwrap`/`expect`/`panic!` в изменённом production-коде, идемпотентная миграция `009`, `NaN`/`Infinity`-безопасность, строгий лимит `MAX_DAILY_PLAN_ADAPTATIONS = 6`
- **Итого автотестов**: **149 / 149 PASS**


## Кандидат Stage 2.3.4 (не VERIFIED)
- Реальный PostgreSQL 15.20: 57/58 при полном прогоне; единственный сбой HTTP-прокси устранён настройкой тестового окружения, отдельный повтор 1/1 PASS.
- Rust unit: 81/84; три старых теста порогов latency не пройдены. Все 3 новых целевых теста PASS.
- Новый интерфейс: TypeScript, ESLint, Vitest 14/14, production build PASS.
- Полная информация в `STAGE_2_3_4_AUDIT_REPORT.md`. Следующая задача остаётся Stage 2.3.4.
