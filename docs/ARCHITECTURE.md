# LIVING WORLD — Architecture (Stage 1.1)

## Принцип авторитетного сервера и безопасность

Backend (`services/simulation`) — единственный источник истины для:
- авторизации и изоляции сессий (`POST /api/v1/auth/login`, HMAC-SHA256 `HttpOnly` cookie `lw_session`, CSRF-защита и изоляция миров по `owner_session_id` в миграции `002_session_isolation.sql`);
- игрового времени (`SimulationClock` с накопителем `delta time`, независимым от FPS браузера, и пропорциональным масштабированием скорости перемещения и пауз до `×10`);
- карты, проходимости и проверки маршрутов (`A*` в `simulation/movement.rs`);
- состояния и расписания 20 жителей (`simulation/npc_scheduler.rs`, включая защиту от пустых слотов и восстановление при недостижимых маршрутах);
- транзакционных сохранений в PostgreSQL (`persistence/save_repository.rs`) с оптимистичной блокировкой по `world_revision` (включая внутренние автосохранения и паузу).

Frontend (`apps/web`) не содержит секретов доступа, не вычисляет окончательное состояние симуляции: он отправляет команды через REST API с `credentials: "include"` и получает инкрементальные дельты (`world.delta`, `clock.updated`, `player.moved`, `npc.updated`, `save.completed`) по WebSocket (с проверкой `Origin` и cookie на сервере), выполняя плавную визуальную интерполяцию в PixiJS 8.

## Разделение слоёв

1. **Графический движок (`apps/web/src/engine/`)**:
   - `IsometricGrid.ts` — точное прямое и обратное преобразование координат `tile <-> screen` и ключ сортировки глубины.
   - `Camera.ts` — панорамирование, масштабирование относительно точки касания/курсора, центрирование.
   - `AssetManager.ts` — реестр палитр и точка подключения художественных спрайт-листов в `public/assets/`.
   - `Renderer.ts` — единая сцена PixiJS 8 со слоями (`groundLayer`, `overlayLayer`, `entityLayer` с `sortableChildren`, `atmosphereOverlay` с кэшированием по времени суток/viewport и кэшированием `pathGraphics`).
   - `GameEngine.ts` — управление жизненным циклом, ограничение `devicePixelRatio <= 2`, жесты iPhone (1 палец — панорама, 2 пальца — зум, блокировка системного `gesturestart`/`gesturechange` в iOS Safari), обработка `webglcontextlost`/`webglcontextrestored` и строгое снятие слушателей.
2. **Состояние и UI (`apps/web/src/stores`, `components`, `features`)**:
   - `MapCanvas.tsx` подписывается на `worldStore` и `playerStore` раздельно вне цикла рендера React, а `worldStore.applyDelta` сохраняет ссылку на `clock`, пока не меняются отображаемые поля.
   - `saveService.ts` при `409 Conflict` пересинхронизирует состояние мира с сервера и повторяет сохранение с актуальной ревизией.
3. **Расширяемость под будущие этапы**:
   - `NpcAgent` в `services/simulation/src/domain/npc.rs` отделяет персистентный срез `NpcState` от поведенческого агента, что позволяет без ломки API и БД добавлять личность, потребности, память, отношения, семьи, профессии, экономику, военные организации, титанов и исторические события.
   - Размеры карты (`MAP_WIDTH`, `MAP_HEIGHT`) и условная начальная дата (`WORLD_START_DATE`) вынесены в конфигурацию.
