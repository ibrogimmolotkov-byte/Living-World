# LIVING WORLD — API Specification (`/api/v1`)

Все эндпоинты (кроме `/health` и `/api/v1/auth/*`) защищены серверной cookie-сессией (`lw_session`, подписанной HMAC-SHA256 с флагами `HttpOnly`, `SameSite=Lax`, и `Secure` при `COOKIE_SECURE=true`).
Изменяющие состояние запросы (`POST`, `PUT`, `PATCH`, `DELETE`) дополнительно защищены проверкой CSRF (`Sec-Fetch-Site`, `Origin`/`Referer`).
Каждый мир привязан к `owner_session_id`: доступ к чужим мирам и их изменение возвращают `403 Forbidden`.

## Health

- `GET /health`
  - `200 OK`: `{ "status": "ok", "database": "connected", "version": "1.1.0" }`
  - `503 Service Unavailable`: `{ "status": "degraded", "database": "disconnected", "version": "1.1.0" }`

## Авторизация и сессия

- `POST /api/v1/auth/login`
  - Тело: `{ "accessCode": "<APP_ACCESS_CODE>" }`
  - Сравнивает код доступа с серверным `APP_ACCESS_CODE` в постоянном времени (`subtle::ConstantTimeEq`).
  - При успехе выставляет подписанную `HttpOnly` cookie `lw_session` и возвращает `200 OK`: `{ "authenticated": true }`.
  - При неверном коде возвращает `401 Unauthorized`.
- `GET /api/v1/auth/me`
  - Возвращает `{ "authenticated": true | false }` по текущей cookie-сессии.
- `POST /api/v1/auth/logout`
  - Сбрасывает cookie `lw_session` (`Max-Age=0`).

## Миры и состояние

- `GET /api/v1/worlds` — список последних миров текущей сессии (с реальными размерами карты `mapWidth`, `mapHeight` из последнего снимка).
- `POST /api/v1/worlds` — создание нового мира Шиганшины (транзакционно создаёт запись в `worlds` с `owner_session_id`, `player_states`, 20 записей в `npc_states` и снимок ревизии `#1` в `world_snapshots`).
- `GET /api/v1/worlds/:worldId` — метаданные мира (только для владельца сессии).
- `GET /api/v1/worlds/:worldId/state` — актуальные часы, состояние игрока, 20 NPC, `revision`, `lastSavedAt`.
- `GET /api/v1/worlds/:worldId/map` — геометрия карты (`width`, `height`, `tileWidth`, `tileHeight`, `tiles`, `objects`).

## Управление временем и игроком

- `POST /api/v1/worlds/:worldId/clock`
  - Тело: `{ "speed": 0 | 1 | 2 | 5 | 10 }` (`0` = пауза, инициирует автосохранение с проверкой `expectedRevision`).
  - Некорректное значение скорости возвращает `400 Bad Request`.
- `POST /api/v1/worlds/:worldId/player/move`
  - Тело: `{ "target": { "x": 32, "y": 38 } }`
  - Сервер проверяет границы, проходимость и строит маршрут `A*`. Непроходимая клетка возвращает `400 Bad Request`.

## Сохранения

- `POST /api/v1/worlds/:worldId/save`
  - Тело (опционально): `{ "expectedRevision": 2 }`
  - Выполняет транзакционный снимок. При несовпадении `expectedRevision` возвращает `409 Conflict` (клиент автоматически пересинхронизирует состояние и повторяет попытку).

## WebSocket

- `GET /api/v1/worlds/:worldId/stream`
  - Авторизуется по `HttpOnly` cookie `lw_session` (без передачи секретов в URL) и проверяет заголовок `Origin` на соответствие `CORS_ALLOWED_ORIGINS` (или same-origin `Host`) и принадлежность `worldId` текущей сессии.
  - При подключении/переподключении отправляет `world.snapshot`.
  - Далее стримит только изменения: `world.delta`, `clock.updated`, `player.moved`, `npc.updated`, `save.completed`, `error`.


### Расширенный район
- `POST /api/v1/worlds` по умолчанию создаёт карту 160 × 160; явные размеры ограничены 24–160. При обеих осях от 144 используется новая детерминированная укреплённая планировка. Все существующие карты до 128 × 128 продолжают восстанавливаться по прежнему алгоритму.
- `GET /api/v1/worlds/:worldId/map` возвращает все авторитетные клетки и объекты (для 160 × 160 — 25 600 клеток и 493 объекта). Имена видов объектов и форматы DTO не менялись.
