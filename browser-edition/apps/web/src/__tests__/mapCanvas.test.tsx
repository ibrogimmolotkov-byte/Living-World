import { act, render } from "@testing-library/react";
import type { WorldMap } from "@living-world/shared-types";
import { describe, expect, it, vi } from "vitest";
import type { GameEngine } from "../engine/GameEngine";
import { MapCanvas } from "../features/map/MapCanvas";
import { useWorldStore } from "../stores/worldStore";

const mock = vi.hoisted(() => ({
  loadMap: vi.fn(),
  syncState: vi.fn(),
  resolveInit: null as null | (() => void),
}));
vi.mock("../engine/GameEngine", () => ({
  GameEngine: class {
    init() { return new Promise<void>((resolve) => {mock.resolveInit = resolve;}) }
    loadMap = mock.loadMap;
    syncState = mock.syncState;
    syncWorldOnly() {}
    syncPlayerOnly() {}
    destroy() {}
  },
}));
const map : WorldMap = {worldId:"00000000-0000-0000-0000-000000000010",location:"Шиганшина",width:2,height:2,tileWidth:64,tileHeight:32,tiles:[],objects:[]};
describe("MapCanvas initialization", () => {
  it("loads pending map only once after renderer init and still loads updated maps", async () => {
    useWorldStore.getState().reset();
    mock.loadMap.mockClear();
    const engineRef = { current: null as GameEngine | null };
    const view=render(<MapCanvas engineRef={engineRef} onMovePlayer={vi.fn()}/>);
    act(() => {useWorldStore.getState().setMap(map)});
    expect(mock.loadMap).not.toHaveBeenCalled();
    await act(async () => {mock.resolveInit?.()});
    expect(mock.loadMap).toHaveBeenCalledTimes(1);
    expect(mock.loadMap).toHaveBeenLastCalledWith(map);
    act(() => {useWorldStore.getState().setMap(map)});
    expect(mock.loadMap).toHaveBeenCalledTimes(1);
    const anotherMap={...map,worldId:"00000000-0000-0000-0000-000000000011"};
    act(() => {useWorldStore.getState().setMap(anotherMap)});
    expect(mock.loadMap).toHaveBeenCalledTimes(2);
    expect(mock.loadMap).toHaveBeenLastCalledWith(anotherMap);
    view.unmount();
    useWorldStore.getState().reset();
  });
});
