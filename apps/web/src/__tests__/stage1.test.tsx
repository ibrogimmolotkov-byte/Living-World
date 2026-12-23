import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type {
  ClockSpeed,
  NpcState,
  PlayerState,
  WorldClock,
  WorldMap,
} from "@living-world/shared-types";

import { NpcStateSchema, WorldStreamEventSchema } from "@living-world/shared-types";
import { ClockControls } from "../components/ClockControls/ClockControls";
import { EntityInspector } from "../features/player/EntityInspector";
import { useUiStore } from "../stores/uiStore";
import { GameHUD } from "../components/GameHUD/GameHUD";
import { Camera } from "../engine/Camera";
import { GameEngine } from "../engine/GameEngine";
import { IsometricGrid } from "../engine/IsometricGrid";
import { ApiHttpError, api } from "../services/api";
import { saveService } from "../services/saveService";
import { usePlayerStore } from "../stores/playerStore";
import { useWorldStore } from "../stores/worldStore";

function makeSampleMap(): WorldMap {
  const tiles = [];
  for (let y = 0; y < 16; y++) {
    for (let x = 0; x < 16; x++) {
      tiles.push({
        x,
        y,
        surface: "cobblestone" as const,
        walkable: true,
        elevation: 0,
      });
    }
  }
  return {
    worldId: "00000000-0000-0000-0000-000000000001",
    location: "Shiganshina District",
    width: 16,
    height: 16,
    tileWidth: 64,
    tileHeight: 32,
    tiles,
    objects: [],
  };
}

function makeSampleNpcs(count = 20): NpcState[] {
  return Array.from({ length: count }, (_, i) => ({
    id: `00000000-0000-0000-0000-${String(i + 1).padStart(12, "0")}`,
    name: `Resident ${i + 1}`,
    role: "Townsfolk",
    positionX: 4 + (i % 6),
    positionY: 4 + Math.floor(i / 6),
    currentActivity: "Walking" as const,
    destinationX: 8,
    destinationY: 8,
    appearanceSeed: i + 1,
  }));
}

describe("LIVING WORLD — Stage 1.1 Frontend Verification", () => {
  beforeEach(() => {
    useWorldStore.getState().reset();
    usePlayerStore.getState().reset();
    vi.restoreAllMocks();
  });

  it("1. initializes PixiJS GameEngine cleanly and mounts canvas", async () => {
    const host = document.createElement("div");
    document.body.appendChild(host);
    const engine = new GameEngine({
      onTapTile: vi.fn(),
      onSelectPlayer: vi.fn(),
      onSelectNpc: vi.fn(),
      onSelectObject: vi.fn(),
    });

    await engine.init(host);
    expect(host.querySelector("canvas")).not.toBeNull();
    engine.destroy();
    host.remove();
  });

  it("2 & 3. converts isometric tile <-> screen coordinates accurately", () => {
    const grid = new IsometricGrid(64, 32);
    const samples = [
      { x: 0, y: 0 },
      { x: 10, y: 5 },
      { x: 32, y: 32 },
      { x: 63, y: 12 },
    ];
    for (const s of samples) {
      const screenPt = grid.tileToScreen(s.x, s.y);
      const back = grid.screenToTile(screenPt.x, screenPt.y);
      expect(back.x).toBeCloseTo(s.x, 5);
      expect(back.y).toBeCloseTo(s.y, 5);
    }
  });

  it("4 & 5. pans, centers, and zooms Camera with clamped bounds", () => {
    const cam = new Camera(0.45, 2.4);
    cam.centerOn(100, 50, 390, 844);
    expect(cam.x).toBeCloseTo(95);
    expect(cam.y).toBeCloseTo(372);

    cam.pan(25, -15);
    expect(cam.x).toBeCloseTo(120);
    expect(cam.y).toBeCloseTo(357);

    cam.zoomBy(1.5, 195, 422);
    expect(cam.zoom).toBeCloseTo(1.5);

    cam.setZoom(10, 195, 422);
    expect(cam.zoom).toBe(2.4);

    cam.setZoom(0.1, 195, 422);
    expect(cam.zoom).toBe(0.45);
  });

  it("6 & 10. handles touch pan, Safari gesturestart, WebGL context restore, and tap-to-move", async () => {
    const host = document.createElement("div");
    document.body.appendChild(host);
    const onTapTile = vi.fn();
    const engine = new GameEngine({
      onTapTile,
      onSelectPlayer: vi.fn(),
      onSelectNpc: vi.fn(),
      onSelectObject: vi.fn(),
    });

    await engine.init(host);
    const map = makeSampleMap();
    engine.loadMap(map);

    const canvas = host.querySelector("canvas")!;
    // Safari gesturestart must call preventDefault()
    const gestureEv = new Event("gesturestart", { cancelable: true });
    canvas.dispatchEvent(gestureEv);
    expect(gestureEv.defaultPrevented).toBe(true);

    // WebGL context lost & restored must not throw and must preventDefault on lost
    const lostEv = new Event("webglcontextlost", { cancelable: true });
    canvas.dispatchEvent(lostEv);
    expect(lostEv.defaultPrevented).toBe(true);
    canvas.dispatchEvent(new Event("webglcontextrestored"));

    const player: PlayerState = {
      id: "00000000-0000-0000-0000-000000000099",
      worldId: map.worldId,
      name: "Странник",
      position: { x: 2, y: 2 },
      direction: 0,
      movementState: "idle",
    };
    engine.syncState(player, [], [], null);

    const worldPt = engine.renderer.getGrid().tileToScreen(10, 10);
    const screenPt = engine.camera.worldToScreen(worldPt.x, worldPt.y);
    engine.handleTap(screenPt.x, screenPt.y);

    expect(onTapTile).toHaveBeenCalledWith({ x: 10, y: 10 });
    engine.destroy();
    host.remove();
  });

  it("7 & 8. renders world clock and triggers all speed modes (Pause, x1, x2, x5, x10)", () => {
    const clock: WorldClock = {
      currentDate: "0844-04-01",
      currentTime: "09:15",
      isoTimestamp: "0844-04-01T09:15:00",
      speed: 1,
      paused: false,
    };
    useWorldStore.getState().setClock(clock, 1);

    const onSelectSpeed = vi.fn();
    render(
      <GameHUD
        onSelectSpeed={onSelectSpeed}
        onCenterPlayer={vi.fn()}
        onSaveNow={vi.fn()}
      />
    );

    expect(screen.getByTestId("world-clock-display")).toHaveTextContent("09:15");
    expect(screen.getByTestId("world-clock-display")).toHaveTextContent(
      "1 апр 844"
    );

    const expectedSpeeds: { label: string; speed: ClockSpeed }[] = [
      { label: "Пауза", speed: 0 },
      { label: "Скорость 1x", speed: 1 },
      { label: "Скорость 2x", speed: 2 },
      { label: "Скорость 5x", speed: 5 },
      { label: "Скорость 10x", speed: 10 },
    ];

    for (const item of expectedSpeeds) {
      fireEvent.click(screen.getByRole("button", { name: item.label }));
      expect(onSelectSpeed).toHaveBeenCalledWith(item.speed);
    }
  });

  it("9. memoizes clock in worldStore.applyDelta and caches Renderer.updateAtmosphere", async () => {
    const npcs = makeSampleNpcs(20);
    const clock1: WorldClock = {
      currentDate: "0844-04-01",
      currentTime: "10:00",
      isoTimestamp: "0844-04-01T10:00:00",
      speed: 2,
      paused: false,
    };
    useWorldStore.getState().applyDelta({ clock: clock1, npcs, revision: 2 });
    const storedClockRef = useWorldStore.getState().clock;

    // Next 10Hz delta with identical displayed clock fields must preserve object reference
    useWorldStore.getState().applyDelta({
      clock: { ...clock1, isoTimestamp: "0844-04-01T10:00:12" },
      npcs: [npcs[0]],
      revision: 2,
    });
    expect(useWorldStore.getState().clock).toBe(storedClockRef);
    expect(useWorldStore.getState().npcs).toHaveLength(20);

    render(<ClockControls onSelectSpeed={vi.fn()} />);
    expect(
      screen.getByRole("button", { name: "Скорость 2x" })
    ).toHaveAttribute("aria-pressed", "true");

    // Renderer.updateAtmosphere must not redraw when time & size are unchanged
    const host = document.createElement("div");
    const engine = new GameEngine({
      onTapTile: vi.fn(),
      onSelectPlayer: vi.fn(),
      onSelectNpc: vi.fn(),
      onSelectObject: vi.fn(),
    });
    await engine.init(host);
    const overlay = engine.renderer.getAtmosphereOverlay() as unknown as {
      clearCount: number;
    };
    engine.renderer.updateAtmosphere(clock1, 390, 844);
    const afterFirst = overlay.clearCount;
    engine.renderer.updateAtmosphere(clock1, 390, 844);
    engine.renderer.updateAtmosphere(clock1, 390, 844);
    expect(overlay.clearCount).toBe(afterFirst);
    engine.destroy();
  });

  it("11. saveService resyncs state and retries once on 409 Conflict", async () => {
    const worldId = "00000000-0000-0000-0000-000000000001";
    useWorldStore.getState().setSaveResult(2, "2026-12-18T00:00:00Z");

    const saveSpy = vi
      .spyOn(api, "saveWorld")
      .mockRejectedValueOnce(
        new ApiHttpError(409, "REVISION_CONFLICT", "stale revision")
      )
      .mockResolvedValueOnce({
        snapshotId: "00000000-0000-0000-0000-000000000077",
        worldId,
        revision: 4,
        savedAt: "2026-12-18T00:01:00Z",
      });

    vi.spyOn(api, "getWorldState").mockResolvedValueOnce({
      worldId,
      clock: {
        currentDate: "0844-04-01",
        currentTime: "10:05",
        isoTimestamp: "0844-04-01T10:05:00",
        speed: 1,
        paused: false,
      },
      player: {
        id: "00000000-0000-0000-0000-000000000099",
        worldId,
        name: "Странник",
        position: { x: 32, y: 35 },
        direction: 0,
        movementState: "idle",
      },
      npcs: [],
      revision: 3,
      lastSavedAt: "2026-12-18T00:00:30Z",
    });

    const res = await saveService.saveNow(worldId);
    expect(saveSpy).toHaveBeenCalledTimes(2);
    expect(res.revision).toBe(4);
    expect(useWorldStore.getState().revision).toBe(4);
  });

  it("12. Stage 2.0 WebSocket world.delta updates needs, memories, relationships, and schedule live in EntityInspector", () => {
    const npcId = "00000000-0000-0000-0000-000000000101";
    const friendId = "00000000-0000-0000-0000-000000000102";
    const initialNpc: NpcState = {
      id: npcId,
      name: "Lukas Meyer",
      role: "Baker",
      positionX: 22,
      positionY: 26,
      currentActivity: "Working",
      destinationX: null,
      destinationY: null,
      appearanceSeed: 1,
      firstName: "Lukas",
      lastName: "Meyer",
      age: 42,
      gender: "male",
      biography: "Потомственный пекарь Сигансины.",
      homeName: "Дом Мейеров",
      workplaceName: "Пекарня Сигансины",
      personality: {
        sociability: 0.72,
        bravery: 0.45,
        kindness: 0.85,
        aggression: 0.12,
        responsibility: 0.9,
        curiosity: 0.4,
        trustfulness: 0.74,
        diligence: 0.92,
      },
      needs: {
        hunger: 80,
        thirst: 80,
        sleep: 85,
        rest: 80,
        safety: 90,
        social: 70,
        belonging: 75,
      },
      currentGoal: "Утренняя смена",
      mood: 0.6,
      recentMemories: [],
      relationships: [],
      schedule: [
        {
          startHour: 6,
          endHour: 16,
          target: { x: 22, y: 26 },
          activity: "Working",
          label: "Работа: Пекарня Сигансины",
        },
      ],
    };

    const parsedDelta = WorldStreamEventSchema.parse({
      type: "world.delta",
      payload: {
        worldId: "00000000-0000-0000-0000-000000000001",
        clock: {
          currentDate: "0844-04-01",
          currentTime: "11:30",
          isoTimestamp: "0844-04-01T11:30:00",
          speed: 2,
          paused: false,
        },
        player: null,
        npcs: [
          {
            ...initialNpc,
            needs: { ...initialNpc.needs!, hunger: 41 },
            currentGoal: "Пообедать у таверны",
            recentMemories: [
              {
                id: "00000000-0000-0000-0000-000000000501",
                worldTime: "0844-04-01T11:15:00",
                category: "Help",
                summary: "Передал свежий хлеб стражникам у ворот",
                otherNpcId: friendId,
                importance: 0.82,
                emotionalImpact: 0.55,
                persisted: true,
              },
            ],
            relationships: [
              {
                targetNpcId: friendId,
                targetName: "Hannah Weber",
                affinity: 52,
                trust: 60,
                familiarity: 65,
                kind: "Colleague",
                lastInteractionTime: "0844-04-01T11:15:00",
              },
            ],
          },
        ],
        revision: 7,
      },
    });

    expect(parsedDelta.type).toBe("world.delta");
    if (parsedDelta.type === "world.delta") {
      useWorldStore.getState().applyDelta({
        clock: parsedDelta.payload.clock,
        npcs: parsedDelta.payload.npcs,
        revision: parsedDelta.payload.revision,
      });
    }

    // Also verify npc.updated without clock does not crash or erase clock
    useWorldStore.getState().applyDelta({
      clock: null,
      npcs: useWorldStore.getState().npcs,
      revision: 8,
    });
    expect(useWorldStore.getState().clock?.currentTime).toBe("11:30");

    useUiStore.getState().setSelected({ kind: "npc", npc: initialNpc });
    render(<EntityInspector />);
    expect(screen.getByText(/Пообедать у таверны/)).toBeTruthy();
    expect(screen.getByText("41%")).toBeTruthy();
    expect(screen.getByText(/06:00–16:00/)).toBeTruthy();
    expect(screen.getByText("Распорядок дня")).toBeTruthy();
    expect(screen.getAllByText(/Работа: Пекарня Сигансины/).length).toBeGreaterThanOrEqual(2);

    fireEvent.click(screen.getByRole("button", { name: "Память и связи" }));
    expect(screen.getByText(/Передал свежий хлеб стражникам у ворот/)).toBeTruthy();
    expect(screen.getByText(/Hannah Weber/)).toBeTruthy();
  });

  it("13. worldStore ignores stale out-of-order WebSocket deltas with older revision", () => {
    const newerClock: WorldClock = {
      currentDate: "0844-04-01",
      currentTime: "15:00",
      isoTimestamp: "0844-04-01T15:00:00",
      speed: 2,
      paused: false,
    };
    const staleClock: WorldClock = {
      currentDate: "0844-04-01",
      currentTime: "14:45",
      isoTimestamp: "0844-04-01T14:45:00",
      speed: 1,
      paused: false,
    };

    useWorldStore.getState().applyDelta({
      clock: newerClock,
      npcs: makeSampleNpcs(2),
      revision: 12,
    });
    useWorldStore.getState().applyDelta({
      clock: staleClock,
      npcs: [],
      revision: 11,
    });
    useWorldStore.getState().setClock(staleClock, 10);

    expect(useWorldStore.getState().revision).toBe(12);
    expect(useWorldStore.getState().clock?.currentTime).toBe("15:00");
  });

  it("14. EntityInspector renders Stage 2.2 tabs (Отношения, Соц. жизнь, Слухи и инфо, Репутация)", () => {
    const npc = {
      ...makeSampleNpcs(1)[0],
      needs: {
        hunger: 75,
        thirst: 70,
        sleep: 80,
        rest: 72,
        safety: 85,
        social: 65,
        belonging: 68,
      },
      relationships: [
        {
          targetNpcId: "00000000-0000-4000-8000-000000000099",
          targetName: "Hannah Weber",
          affinity: 52,
          trust: 48,
          familiarity: 65,
          kind: "Friend",
          metrics: { friendship: 62, gratitude: 44, respect: 58 },
          history: [
            {
              worldTime: "0844-04-01T10:00:00",
              summary: "Помощь в пекарне",
              trustDelta: 6,
              friendshipDelta: 5,
            },
          ],
        },
      ],
      socialGroups: [
        {
          groupId: "00000000-0000-4000-8000-000000000777",
          groupName: "Торгово-ремесленный круг площади",
          kind: "professionalCircle",
          isLeader: true,
          leaderName: "Lukas Meyer",
          memberCount: 4,
          cohesion: 74,
          sharedInterests: ["ремесло и служба"],
        },
      ],
      recentInteractions: [
        {
          id: "int-1",
          initiatorId: makeSampleNpcs(1)[0].id,
          initiatorName: "Lukas Meyer",
          recipientId: "00000000-0000-4000-8000-000000000099",
          recipientName: "Hannah Weber",
          kind: "offeringHelp",
          reason: "стремление помочь",
          context: "Пекарня",
          worldTime: "0844-04-01T10:00:00",
          locationName: "Пекарня",
          outcome: "positive",
          summary: "Lukas Meyer -> Hannah Weber: Помощь (доброжелательно)",
        },
      ],
      knownInformation: [
        {
          id: "info-1",
          npcId: makeSampleNpcs(1)[0].id,
          topic: "PublicConflict",
          content: "Спор на рыночной площади",
          sourceKind: "rumor",
          receivedFromName: "Friedrich Wolf",
          receivedAt: "0844-04-01T11:30:00",
          reliability: 0.64,
          verificationStatus: "doubtful",
          isEyewitness: false,
        },
      ],
      reputation: {
        personalReputation: 48,
        acquaintanceReputation: 42,
        professionalReputation: 68,
        publicReputation: 22,
        knownDeeds: ["Помог Hannah Weber"],
      },
    };
    useWorldStore.setState({ npcs: [npc] });
    useUiStore.getState().setSelected({ kind: "npc", npc });
    render(<EntityInspector />);

    fireEvent.click(screen.getByRole("button", { name: "Отношения" }));
    expect(screen.getByText(/Дружба: 62/)).toBeTruthy();
    expect(screen.getByText(/Благодарность: 44/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Соц. жизнь" }));
    expect(screen.getByText(/Торгово-ремесленный круг площади/)).toBeTruthy();
    expect(screen.getByText(/Lukas Meyer -> Hannah Weber/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Слухи и инфо" }));
    expect(screen.getByText(/Спор на рыночной площади/)).toBeTruthy();
    expect(screen.getByText(/Надёжность: 64%/)).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Репутация" }));
    expect(screen.getByText(/Профессиональная/)).toBeTruthy();
    expect(screen.getByText(/Помог Hannah Weber/)).toBeTruthy();
  });
});

describe("Stage 2.3.4 daily-life DTO compatibility", () => {
  it("retains server summaries and accepts legacy absent/null summaries", () => {
    const npc = makeSampleNpcs(1)[0];
    expect(NpcStateSchema.parse(npc)).toEqual(npc);
    expect(NpcStateSchema.parse({ ...npc, workSummary: null, dailyPlanSummary: null }))
      .toMatchObject({ workSummary: null, dailyPlanSummary: null });

    const workSummary = {
      profession: "baker",
      roleTitle: "Пекарь",
      workplaceName: "Пекарня",
      workplaceDistrict: "Сигансина",
      shiftLabel: "Утренняя смена",
      shiftStartHour: 6,
      shiftEndHour: 14,
      workFatigue: 23,
      dutiesCompletedToday: 1,
      dutiesTotalToday: 3,
      shiftsCompletedTotal: 5,
      activeDutyTitle: null,
      primarySkillName: "Выпечка",
      primarySkillLevel: 41,
      primarySkillTier: "journeyman",
    };
    const dailyPlanSummary = {
      planDate: "0844-04-01",
      focusTheme: "Работа и отдых",
      totalBlocks: 5,
      completedBlocks: 2,
      rebuiltCount: 1,
      activeBlockKind: "meaningfulLeisure",
      activeBlockTitle: "Прогулка",
      nextBlockTitle: null,
      nextBlockHour: null,
      adaptationCount: 2,
      lastAdaptationReason: "Дождь",
      preferredLeisureStyle: "scenicWalk",
    };
    const parsed = NpcStateSchema.parse({ ...npc, workSummary, dailyPlanSummary });
    expect(parsed.workSummary).toEqual(workSummary);
    expect(parsed.dailyPlanSummary).toEqual(dailyPlanSummary);
    expect(NpcStateSchema.safeParse({ ...npc, dailyPlanSummary: { ...dailyPlanSummary, adaptationCount: 7 } }).success).toBe(false);
  });
});
