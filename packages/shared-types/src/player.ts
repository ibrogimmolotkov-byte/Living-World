import { z } from "zod";

export const PositionSchema = z.object({
  x: z.number(),
  y: z.number(),
});

export type Position = z.infer<typeof PositionSchema>;

export const GridCoordSchema = z.object({
  x: z.number().int().nonnegative(),
  y: z.number().int().nonnegative(),
});

export type GridCoord = z.infer<typeof GridCoordSchema>;

export const MovementStateSchema = z.enum(["idle", "walking"]);
export type MovementState = z.infer<typeof MovementStateSchema>;

export const PlayerStateSchema = z.object({
  id: z.string().uuid(),
  worldId: z.string().uuid(),
  name: z.string(),
  position: PositionSchema,
  direction: z.number(),
  movementState: MovementStateSchema,
  path: z.array(GridCoordSchema).optional(),
});

export type PlayerState = z.infer<typeof PlayerStateSchema>;

export const MovePlayerRequestSchema = z.object({
  target: GridCoordSchema,
});

export type MovePlayerRequest = z.infer<typeof MovePlayerRequestSchema>;

export const MovePlayerResponseSchema = z.object({
  accepted: z.boolean(),
  player: PlayerStateSchema,
  path: z.array(GridCoordSchema),
  revision: z.number().int().nonnegative(),
});

export type MovePlayerResponse = z.infer<typeof MovePlayerResponseSchema>;
