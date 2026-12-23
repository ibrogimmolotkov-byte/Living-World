import { z } from "zod";

export const SurfaceTypeSchema = z.enum([
  "cobblestone",
  "plaza",
  "grass",
  "dirt",
  "water",
  "wall_base",
  "gate_floor",
  "building_floor",
]);

export type SurfaceType = z.infer<typeof SurfaceTypeSchema>;

export const MapObjectKindSchema = z.enum([
  "wall_maria",
  "wall_tower",
  "outer_gate",
  "inner_gate",
  "house",
  "shop",
  "civic",
  "fountain",
  "market_stall",
  "tree",
  "lamp",
  "bridge",
  "crate",
]);

export type MapObjectKind = z.infer<typeof MapObjectKindSchema>;

export const MapTileSchema = z.object({
  x: z.number().int().nonnegative(),
  y: z.number().int().nonnegative(),
  surface: SurfaceTypeSchema,
  walkable: z.boolean(),
  elevation: z.number().int().default(0),
});

export type MapTile = z.infer<typeof MapTileSchema>;

export const MapObjectSchema = z.object({
  id: z.string(),
  kind: MapObjectKindSchema,
  name: z.string(),
  x: z.number().int().nonnegative(),
  y: z.number().int().nonnegative(),
  width: z.number().int().positive(),
  height: z.number().int().positive(),
  blocksMovement: z.boolean(),
  variant: z.number().int().nonnegative().default(0),
  description: z.string().optional(),
});

export type MapObject = z.infer<typeof MapObjectSchema>;

export const WorldMapSchema = z.object({
  worldId: z.string().uuid(),
  location: z.string(),
  width: z.number().int().positive(),
  height: z.number().int().positive(),
  tileWidth: z.number().int().positive(),
  tileHeight: z.number().int().positive(),
  tiles: z.array(MapTileSchema),
  objects: z.array(MapObjectSchema),
});

export type WorldMap = z.infer<typeof WorldMapSchema>;
