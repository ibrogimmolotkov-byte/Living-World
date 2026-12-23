import { z } from "zod";
import { WorldClockSchema } from "./clock.js";
import { PlayerStateSchema } from "./player.js";
import { NpcStateSchema, WorldStateSchema } from "./world.js";

export const WorldSnapshotEventSchema = z.object({
  type: z.literal("world.snapshot"),
  payload: WorldStateSchema,
});

export const WorldDeltaEventSchema = z.object({
  type: z.literal("world.delta"),
  payload: z.object({
    worldId: z.string().uuid(),
    clock: WorldClockSchema,
    player: PlayerStateSchema.nullable().optional(),
    npcs: z.array(NpcStateSchema),
    revision: z.number().int().nonnegative(),
  }),
});

export const ClockUpdatedEventSchema = z.object({
  type: z.literal("clock.updated"),
  payload: z.object({
    worldId: z.string().uuid(),
    clock: WorldClockSchema,
    revision: z.number().int().nonnegative(),
  }),
});

export const PlayerMovedEventSchema = z.object({
  type: z.literal("player.moved"),
  payload: z.object({
    worldId: z.string().uuid(),
    player: PlayerStateSchema,
    revision: z.number().int().nonnegative(),
  }),
});

export const NpcUpdatedEventSchema = z.object({
  type: z.literal("npc.updated"),
  payload: z.object({
    worldId: z.string().uuid(),
    npcs: z.array(NpcStateSchema),
    revision: z.number().int().nonnegative(),
  }),
});

export const SaveCompletedEventSchema = z.object({
  type: z.literal("save.completed"),
  payload: z.object({
    worldId: z.string().uuid(),
    snapshotId: z.string().uuid(),
    revision: z.number().int().nonnegative(),
    savedAt: z.string(),
  }),
});

export const ServerErrorEventSchema = z.object({
  type: z.literal("error"),
  payload: z.object({
    code: z.string(),
    message: z.string(),
  }),
});

export const WorldStreamEventSchema = z.discriminatedUnion("type", [
  WorldSnapshotEventSchema,
  WorldDeltaEventSchema,
  ClockUpdatedEventSchema,
  PlayerMovedEventSchema,
  NpcUpdatedEventSchema,
  SaveCompletedEventSchema,
  ServerErrorEventSchema,
]);

export type WorldStreamEvent = z.infer<typeof WorldStreamEventSchema>;
