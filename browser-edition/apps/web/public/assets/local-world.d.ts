/* tslint:disable */
/* eslint-disable */

export class LocalWorld {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    static create(body: string, now: string): LocalWorld;
    map(): string;
    mark_persisted(): void;
    metadata(): string;
    move_player(x: number, y: number): string;
    static restore(snapshot: string): LocalWorld;
    save(now: string): string;
    set_clock(speed: number): string;
    snapshot(): string;
    state(): string;
    step(delta: number): string;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_localworld_free: (a: number, b: number) => void;
    readonly localworld_create: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly localworld_map: (a: number) => [number, number, number, number];
    readonly localworld_mark_persisted: (a: number) => void;
    readonly localworld_metadata: (a: number) => [number, number, number, number];
    readonly localworld_move_player: (a: number, b: number, c: number) => [number, number, number, number];
    readonly localworld_restore: (a: number, b: number) => [number, number, number];
    readonly localworld_save: (a: number, b: number, c: number) => [number, number, number, number];
    readonly localworld_set_clock: (a: number, b: number) => [number, number, number, number];
    readonly localworld_snapshot: (a: number) => [number, number, number, number];
    readonly localworld_state: (a: number) => [number, number, number, number];
    readonly localworld_step: (a: number, b: number) => [number, number, number, number];
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
