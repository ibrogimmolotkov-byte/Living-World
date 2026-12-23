# LIVING WORLD — browser-local playable edition

This edition is separate from the native Rust+PostgreSQL candidate. It contains the original Rust map generator and expanded-city map, pathfinding, clock, domain types, NPC generation, autonomous daily-life scheduler, decision engine, social interactions, relationships, needs, memory and full simulation tick as a compiled WebAssembly target. The original pure modules under services/browser-simulation/src/domain and simulation were copied unchanged; only the new local-world wrapper handles local persistence and API exports.

Build:
```sh
cd services/browser-simulation
rustup target add wasm32-unknown-unknown
cargo build --release --locked --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir ../../apps/web/public/assets --out-name local-world target/wasm32-unknown-unknown/release/living_world_browser_simulation.wasm
```
Requires matching wasm-bindgen CLI 0.2.130.

The React localRuntime adapter uses IndexedDB (separate local store) for manual saves and 30-second autosaves, saves when leaving a world or hiding the page, and runs 10Hz local deltas while active; no HTTP Rust/PostgreSQL backend, external login or native TCP WebSocket is required. Site controls account access. A save is local to a browser/profile/origin; cannot promise cross-device server persistence and browser data clearing removes saves. Page-background simulation is deliberately paused and best-effort save before page closure isn't equivalent to server persistence. Server-only PostgreSQL transactions, independent background world while browser is closed, network concurrency, authentication, durable WAL, external event injection and full transient runtime restoration are not present. The simulated 20 NPCs remain genuine Rust autonomous agents.

Node 24 WebAssembly smoke on actual compiled binary PASS: 160×160, 25,600 tiles, 493 objects, 20 NPCs; valid A* player movement, invalid blocked tile rejection; clock and NPC changes over 100 real simulation steps, paused clock no delta, revision 2 save, exact restored state and regenerated map. Snapshot 338,007 bytes. 100 steps took ~2.4s on shared test cloud Node, not a guarantee of iPhone speed. Direct runtime source smoke: node verify.mjs.
