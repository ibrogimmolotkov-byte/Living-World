# LIVING WORLD — browser single-player edition

This edition runs the same original anime React/Pixi game with the Rust simulation compiled to WebAssembly instead of the native Rust HTTP/PostgreSQL server. It is a separate build, not a migration or modification to existing server saves.

- Build: `VITE_BROWSER_EDITION=true npm run build:web`. The generated wasm-bindgen module and its `.wasm` artifact must be present under `apps/web/public/assets/` before deployment.
- Serve `apps/web/dist/` using a static HTTPS site. No server credentials, remote API, external paid AI calls, or WebSocket are needed in browser mode. The hosting site's privacy gate controls who may access it.
- Start a new world, or Continue an existing browser-local save. The IndexedDB database is `living-world-local-v1`; saves live only at that site origin in the current browser. Clearing browser website data, changing devices or changing origins does not carry saves over.
- Movement, map, clock, NPC state, and save controls use the real local Rust/WASM runtime. The clock is paused when the page is hidden, and browser storage is saved periodically, on manual save, and on visibility/page transitions. There is no simulation while the browser is closed.
- This is not a replacement for native server PostgreSQL deployment, cross-device persistence, or server-side background simulation. To keep the native edition, build with the browser flag omitted.
