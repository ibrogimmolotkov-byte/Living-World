import type { MapObjectKind, SurfaceType } from "@living-world/shared-types";

export interface SurfacePalette {
  fill: number;
  stroke: number;
  accent?: number;
}

export interface BuildingPalette {
  roof: number;
  roofShade: number;
  wallLight: number;
  wallShade: number;
  trim: number;
}

/**
 * Central asset & palette registry.
 * Stage 1 uses original anime-inspired procedural palettes and vector geometry,
 * with clean hooks to load custom sprite sheets from /public/assets/ in future stages.
 */
export class AssetManager {
  private readonly surfacePalettes: Record<SurfaceType, SurfacePalette> = {
    cobblestone: { fill: 0x8f887d, stroke: 0x766f65, accent: 0xa49d91 },
    plaza: { fill: 0xb5aa96, stroke: 0x998e7b, accent: 0xc9beaa },
    grass: { fill: 0x5c7c4a, stroke: 0x4e6c3f, accent: 0x6c8f56 },
    dirt: { fill: 0x8c7355, stroke: 0x765f44 },
    water: { fill: 0x3b7699, stroke: 0x2f6282, accent: 0x62a4c7 },
    wall_base: { fill: 0x7a7672, stroke: 0x5e5a56 },
    gate_floor: { fill: 0x6f6860, stroke: 0x575049 },
    building_floor: { fill: 0x6b6258, stroke: 0x585047 },
  };

  private readonly houseRoofColors = [0xa84735, 0x8f3f33, 0xb5593b, 0x7d4638];

  private readonly npcCloakColors = [
    0x3b6e52,
    0x5a4c7a,
    0x8c563a,
    0x3f627d,
    0x7d4444,
    0x6b7042,
    0x4a5d6e,
    0x8a6d3b,
  ];

  private readonly npcHairColors = [
    0x3a2c24,
    0x6b4b32,
    0xc49c56,
    0x262328,
    0x854935,
    0x59524c,
  ];

  getSurfacePalette(surface: SurfaceType): SurfacePalette {
    return this.surfacePalettes[surface] ?? this.surfacePalettes.grass;
  }

  getBuildingPalette(kind: MapObjectKind, variant: number): BuildingPalette {
    switch (kind) {
      case "shop":
        return {
          roof: 0x9e3d36,
          roofShade: 0x752b26,
          wallLight: 0xe6dac4,
          wallShade: 0xc4b59b,
          trim: 0x523929,
        };
      case "civic":
        return {
          roof: 0x3f546b,
          roofShade: 0x2c3c4f,
          wallLight: 0xd9d4c7,
          wallShade: 0xb5afa0,
          trim: 0x4a453f,
        };
      case "house":
      default: {
        const roof = this.houseRoofColors[variant % this.houseRoofColors.length];
        return {
          roof,
          roofShade: Math.max(0, roof - 0x201510),
          wallLight: 0xebe0cc,
          wallShade: 0xc9bca4,
          trim: 0x5c402c,
        };
      }
    }
  }

  getNpcColors(seed: number): { tunic: number; hair: number; skin: number } {
    return {
      tunic: this.npcCloakColors[seed % this.npcCloakColors.length],
      hair: this.npcHairColors[(seed * 3) % this.npcHairColors.length],
      skin: 0xf1d0b3,
    };
  }
}
