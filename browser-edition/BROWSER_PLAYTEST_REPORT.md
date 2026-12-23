# Actual browser-only runtime verification

Static HTTP production build, 390×844 mobile touch viewport, no native server or database. Results:

- Production Vite build browser edition: PASS.
- TypeScript, ESLint: PASS.
- Vitest: 31/31 across 7 files; local entry tests 3/3.
- Rust WASM release build and real Node WASM smoke: PASS (original 160×160 map generator, 493 objects, 25,600 cells, 20 NPCs, movement and clock, blocked route rejection, save and restore).
- In Chromium mobile browser: Start from entry menu opened local Rust WASM game; all 24 original anime art resources loaded HTTP 200; 20 real NPCs.
- x10 clock advanced 08:03→08:11; pause stopped the clock.
- Actual touchscreen walk moved player from (80,83) to (82,84).
- Overview showed 160×160, 265 buildings, 134 wall/tower sections and 25,600 cells.
- Manual save showed success and actual IndexedDB stored a 299,821-byte Rust snapshot with the same world id and map dimensions.
- Browser reload and Continue restored exact same world and player (82,84).
- Observed 0 remote API HTTP requests, 0 WebSocket connections, 0 page errors.
- This validates static browser gameplay in a mobile viewport, not pro hardware iPhone performance or the hosted Site wrapper. Browser-local storage has no cross-device sync.

Source and server edition remain separate. No original server database or Google Drive file modified.
