use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::player::GridCoord;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceType {
    Cobblestone,
    Plaza,
    Grass,
    Dirt,
    Water,
    WallBase,
    GateFloor,
    BuildingFloor,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MapObjectKind {
    WallMaria,
    WallTower,
    OuterGate,
    InnerGate,
    House,
    Shop,
    Civic,
    Fountain,
    MarketStall,
    Tree,
    Lamp,
    Bridge,
    Crate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapTile {
    pub x: u32,
    pub y: u32,
    pub surface: SurfaceType,
    pub walkable: bool,
    pub elevation: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapObject {
    pub id: String,
    pub kind: MapObjectKind,
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub blocks_movement: bool,
    pub variant: u32,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldMap {
    pub world_id: Uuid,
    pub location: String,
    pub width: u32,
    pub height: u32,
    pub tile_width: u32,
    pub tile_height: u32,
    pub tiles: Vec<MapTile>,
    pub objects: Vec<MapObject>,
}

impl WorldMap {
    pub fn in_bounds(&self, x: u32, y: u32) -> bool {
        x < self.width && y < self.height
    }

    pub fn tile_index(&self, x: u32, y: u32) -> usize {
        (y * self.width + x) as usize
    }

    pub fn get_tile(&self, x: u32, y: u32) -> Option<&MapTile> {
        if self.in_bounds(x, y) {
            self.tiles.get(self.tile_index(x, y))
        } else {
            None
        }
    }

    pub fn get_tile_mut(&mut self, x: u32, y: u32) -> Option<&mut MapTile> {
        if self.in_bounds(x, y) {
            let idx = self.tile_index(x, y);
            self.tiles.get_mut(idx)
        } else {
            None
        }
    }

    pub fn is_walkable(&self, x: u32, y: u32) -> bool {
        self.get_tile(x, y).map(|t| t.walkable).unwrap_or(false)
    }

    /// Finds the nearest walkable tile to a desired coordinate (for safe spawn / destination snapping).
    pub fn nearest_walkable(&self, target: GridCoord) -> GridCoord {
        if self.is_walkable(target.x, target.y) {
            return target;
        }
        for radius in 1..=12i32 {
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let nx = target.x as i32 + dx;
                    let ny = target.y as i32 + dy;
                    if nx >= 0 && ny >= 0 && self.is_walkable(nx as u32, ny as u32) {
                        return GridCoord {
                            x: nx as u32,
                            y: ny as u32,
                        };
                    }
                }
            }
        }
        GridCoord {
            x: self.width / 2,
            y: self.height / 2,
        }
    }

    /// Generates the Shiganshina District (pre-fall of Wall Maria) isometric map.
    /// Supports configurable width and height without rewriting the engine.
    pub fn generate_shiganshina(world_id: Uuid, width: u32, height: u32) -> Self {
        if super::expanded_map::is_expanded(width, height) {
            return super::expanded_map::generate(world_id, width, height);
        }
        let w = width.max(24);
        let h = height.max(24);
        let mut tiles = Vec::with_capacity((w * h) as usize);

        for y in 0..h {
            for x in 0..w {
                tiles.push(MapTile {
                    x,
                    y,
                    surface: SurfaceType::Grass,
                    walkable: true,
                    elevation: 0,
                });
            }
        }

        let mut map = Self {
            world_id,
            location: "Shiganshina District".to_string(),
            width: w,
            height: h,
            tile_width: 64,
            tile_height: 32,
            tiles,
            objects: Vec::new(),
        };

        let cx = w / 2;
        let cy = h / 2;

        // 1. Wall Maria along the northern/southern/western/eastern perimeter
        // Northern Wall Maria (massive 50m wall visible at top of isometric view)
        for x in 0..w {
            for wy in 0..3 {
                if let Some(t) = map.get_tile_mut(x, wy) {
                    t.surface = SurfaceType::WallBase;
                    t.walkable = false;
                    t.elevation = 3;
                }
            }
            // Southern inner district wall
            if let Some(t) = map.get_tile_mut(x, h - 1) {
                t.surface = SurfaceType::WallBase;
                t.walkable = false;
                t.elevation = 2;
            }
        }
        for y in 0..h {
            if let Some(t) = map.get_tile_mut(0, y) {
                t.surface = SurfaceType::WallBase;
                t.walkable = false;
                t.elevation = 2;
            }
            if let Some(t) = map.get_tile_mut(w - 1, y) {
                t.surface = SurfaceType::WallBase;
                t.walkable = false;
                t.elevation = 2;
            }
        }

        // Wall Maria segments and watchtowers
        let mut obj_counter = 0u32;
        let mut next_id = |prefix: &str| {
            obj_counter += 1;
            format!("{prefix}_{obj_counter}")
        };

        // Place northern Wall Maria segments leaving room for the Outer Gate at cx-2..=cx+2
        let gate_start = cx.saturating_sub(2);
        let gate_end = (cx + 2).min(w - 3);
        let mut wx = 1;
        while wx < w - 1 {
            if wx >= gate_start && wx <= gate_end {
                wx += 1;
                continue;
            }
            let seg_w = if wx < gate_start {
                (gate_start - wx).min(6)
            } else {
                (w - 1 - wx).min(6)
            };
            map.objects.push(MapObject {
                id: next_id("wall_maria"),
                kind: MapObjectKind::WallMaria,
                name: "Wall Maria".to_string(),
                x: wx,
                y: 0,
                width: seg_w,
                height: 3,
                blocks_movement: true,
                variant: (wx % 2),
                description: Some(
                    "The towering 50-meter outer wall protecting Shiganshina District.".to_string(),
                ),
            });
            wx += seg_w;
        }

        // Outer Gate (Shiganshina Main Gate)
        for gx in gate_start..=gate_end {
            for gy in 1..=3 {
                if let Some(t) = map.get_tile_mut(gx, gy) {
                    t.surface = SurfaceType::GateFloor;
                    t.walkable = gy >= 2;
                    t.elevation = 0;
                }
            }
        }
        map.objects.push(MapObject {
            id: next_id("outer_gate"),
            kind: MapObjectKind::OuterGate,
            name: "Shiganshina Outer Gate".to_string(),
            x: gate_start,
            y: 0,
            width: gate_end - gate_start + 1,
            height: 2,
            blocks_movement: true,
            variant: 0,
            description: Some(
                "Heavily reinforced iron-and-stone gate facing the outer territories.".to_string(),
            ),
        });

        // Inner Gate at southern edge
        for gx in gate_start..=gate_end {
            if let Some(t) = map.get_tile_mut(gx, h - 1) {
                t.surface = SurfaceType::GateFloor;
                t.walkable = false;
            }
            if let Some(t) = map.get_tile_mut(gx, h - 2) {
                t.surface = SurfaceType::GateFloor;
                t.walkable = true;
            }
        }
        map.objects.push(MapObject {
            id: next_id("inner_gate"),
            kind: MapObjectKind::InnerGate,
            name: "Inner District Gate".to_string(),
            x: gate_start,
            y: h - 1,
            width: gate_end - gate_start + 1,
            height: 1,
            blocks_movement: true,
            variant: 0,
            description: Some(
                "Passage connecting Shiganshina to the interior of Wall Maria.".to_string(),
            ),
        });

        // Watchtowers on Wall Maria
        for tx in [
            4,
            gate_start.saturating_sub(3),
            (gate_end + 2).min(w - 5),
            w - 6,
        ] {
            if tx > 1 && tx < w - 2 {
                map.objects.push(MapObject {
                    id: next_id("tower"),
                    kind: MapObjectKind::WallTower,
                    name: "Garrison Watchtower".to_string(),
                    x: tx,
                    y: 0,
                    width: 2,
                    height: 3,
                    blocks_movement: true,
                    variant: 0,
                    description: Some(
                        "Elevated cannon & lookout tower manned by the Garrison.".to_string(),
                    ),
                });
            }
        }

        // 2. Shiganshina Canal (iconic river running east-west in the southern third)
        let canal_y = (h * 3) / 4;
        for x in 1..(w - 1) {
            for dy in 0..2 {
                let y = canal_y + dy;
                if y < h - 2 {
                    if let Some(t) = map.get_tile_mut(x, y) {
                        t.surface = SurfaceType::Water;
                        t.walkable = false;
                        t.elevation = -1;
                    }
                }
            }
        }

        // 3. Main Streets & Side Avenues (Cobblestone)
        // North-South Grand Avenue connecting Outer Gate -> Central Plaza -> Bridge -> Inner Gate
        for y in 3..(h - 1) {
            for dx in -2i32..=2 {
                let x = (cx as i32 + dx) as u32;
                if let Some(t) = map.get_tile_mut(x, y) {
                    t.surface = SurfaceType::Cobblestone;
                    t.walkable = true;
                    t.elevation = 0;
                }
            }
        }

        // East-West Market Boulevard through Central Plaza
        for x in 2..(w - 2) {
            for dy in -2i32..=2 {
                let y = (cy as i32 + dy) as u32;
                if let Some(t) = map.get_tile_mut(x, y) {
                    t.surface = SurfaceType::Cobblestone;
                    t.walkable = true;
                    t.elevation = 0;
                }
            }
        }

        // Secondary residential streets
        let north_street_y = (cy / 2).max(10);
        let south_street_y = ((cy + canal_y) / 2).min(canal_y.saturating_sub(3));
        let west_street_x = (cx / 2).max(10);
        let east_street_x = ((cx + w) / 2).min(w - 10);

        for x in 4..(w - 4) {
            for &sy in &[north_street_y, south_street_y] {
                for dy in 0..2 {
                    if let Some(t) = map.get_tile_mut(x, sy + dy) {
                        t.surface = SurfaceType::Cobblestone;
                        t.walkable = true;
                    }
                }
            }
        }
        for y in 6..(h - 4) {
            for &sx in &[west_street_x, east_street_x] {
                for dx in 0..2 {
                    if let Some(t) = map.get_tile_mut(sx + dx, y) {
                        // Bridges across the canal
                        t.surface = SurfaceType::Cobblestone;
                        t.walkable = true;
                        t.elevation = 0;
                    }
                }
            }
        }

        // Bridges over canal
        for &bx in &[west_street_x, cx - 2, east_street_x] {
            let bw = if bx == cx - 2 { 5 } else { 2 };
            map.objects.push(MapObject {
                id: next_id("bridge"),
                kind: MapObjectKind::Bridge,
                name: "Stone Canal Bridge".to_string(),
                x: bx,
                y: canal_y,
                width: bw,
                height: 2,
                blocks_movement: false,
                variant: 0,
                description: Some(
                    "Arched stone bridge crossing the Shiganshina canal.".to_string(),
                ),
            });
        }

        // 4. Central Plaza
        let plaza_r = 6i32;
        for dy in -plaza_r..=plaza_r {
            for dx in -plaza_r..=plaza_r {
                let px = (cx as i32 + dx) as u32;
                let py = (cy as i32 + dy) as u32;
                if let Some(t) = map.get_tile_mut(px, py) {
                    t.surface = SurfaceType::Plaza;
                    t.walkable = true;
                }
            }
        }

        // Central Fountain
        map.place_object(MapObject {
            id: next_id("fountain"),
            kind: MapObjectKind::Fountain,
            name: "Central Plaza Fountain".to_string(),
            x: cx - 1,
            y: cy - 1,
            width: 2,
            height: 2,
            blocks_movement: true,
            variant: 0,
            description: Some(
                "Gathering spot in the heart of Shiganshina's market square.".to_string(),
            ),
        });

        // Market Stalls around Plaza corners
        let stall_positions = [
            (cx - 5, cy - 5, "Produce Stall"),
            (cx + 4, cy - 5, "Spice & Tea Stall"),
            (cx - 5, cy + 4, "Cloth Merchant"),
            (cx + 4, cy + 4, "Flower Stand"),
        ];
        for (i, &(sx, sy, sname)) in stall_positions.iter().enumerate() {
            map.place_object(MapObject {
                id: next_id("stall"),
                kind: MapObjectKind::MarketStall,
                name: sname.to_string(),
                x: sx,
                y: sy,
                width: 2,
                height: 1,
                blocks_movement: true,
                variant: i as u32,
                description: Some("Open-air wooden market stall with striped awning.".to_string()),
            });
        }

        // 5. Civic Buildings & Shops (only if map is large enough)
        let landmark_specs: Vec<(u32, u32, u32, u32, MapObjectKind, &str, &str)> = vec![
            (
                cx - 11,
                cy - 9,
                4,
                3,
                MapObjectKind::Shop,
                "Shiganshina Bakery",
                "Warm aroma of fresh rye and wheat loaves every morning.",
            ),
            (
                cx + 7,
                cy - 9,
                4,
                3,
                MapObjectKind::Shop,
                "Keller's Blacksmith",
                "Forges tools, horseshoes, and iron gate fittings.",
            ),
            (
                cx - 11,
                cy + 6,
                4,
                3,
                MapObjectKind::Shop,
                "Old Town Tavern",
                "Lively meeting place for off-duty guards and townsfolk.",
            ),
            (
                cx + 7,
                cy + 6,
                4,
                3,
                MapObjectKind::Shop,
                "Apothecary & General Store",
                "Herbs, lanterns, rope, and household provisions.",
            ),
            (
                cx - 12,
                north_street_y.saturating_sub(5),
                5,
                3,
                MapObjectKind::Civic,
                "Garrison Outpost",
                "District headquarters for the Wall Maria Garrison regiment.",
            ),
            (
                cx + 7,
                north_street_y.saturating_sub(5),
                5,
                3,
                MapObjectKind::Civic,
                "Shiganshina Town Hall",
                "Civic registry, tax office, and council chamber.",
            ),
            (
                west_street_x.saturating_sub(6),
                cy - 8,
                4,
                3,
                MapObjectKind::Civic,
                "District Clinic",
                "Local physician's practice serving the western quarter.",
            ),
            (
                east_street_x + 3,
                cy - 8,
                4,
                3,
                MapObjectKind::Civic,
                "Shiganshina Schoolhouse",
                "Neighborhood classroom for district children.",
            ),
        ];

        for (i, (bx, by, bw, bh, kind, name, desc)) in landmark_specs.into_iter().enumerate() {
            if bx >= 2 && by >= 4 && bx + bw < w - 2 && by + bh < canal_y {
                map.place_object(MapObject {
                    id: next_id("building"),
                    kind,
                    name: name.to_string(),
                    x: bx,
                    y: by,
                    width: bw,
                    height: bh,
                    blocks_movement: true,
                    variant: (i % 4) as u32,
                    description: Some(desc.to_string()),
                });
            }
        }

        // 6. Residential Quarter Houses (half-timbered anime-style houses)
        let house_candidates = [
            // Northwest quarter
            (5, 6),
            (10, 6),
            (5, north_street_y + 3),
            (10, north_street_y + 3),
            (west_street_x + 3, north_street_y + 3),
            // Northeast quarter
            (w - 11, 6),
            (w - 16, 6),
            (east_street_x + 3, north_street_y + 3),
            (w - 11, north_street_y + 3),
            (cx + 8, north_street_y + 3),
            // Southwest quarter
            (5, cy + 4),
            (10, cy + 4),
            (5, south_street_y + 3),
            (west_street_x + 3, south_street_y + 3),
            // Southeast quarter
            (east_street_x + 3, cy + 4),
            (w - 11, cy + 4),
            (cx + 8, south_street_y + 3),
            (w - 11, south_street_y + 3),
            // South of canal
            (6, canal_y + 4),
            (12, canal_y + 4),
            (cx - 10, canal_y + 4),
            (cx + 6, canal_y + 4),
            (w - 14, canal_y + 4),
            (w - 8, canal_y + 4),
        ];

        for (idx, &(hx, hy)) in house_candidates.iter().enumerate() {
            if map.can_place_rect(hx, hy, 3, 3) {
                map.place_object(MapObject {
                    id: next_id("house"),
                    kind: MapObjectKind::House,
                    name: format!("Townhouse #{}", idx + 1),
                    x: hx,
                    y: hy,
                    width: 3,
                    height: 3,
                    blocks_movement: true,
                    variant: (idx % 4) as u32,
                    description: Some(
                        "Half-timbered stone-and-plaster Shiganshina residence.".to_string(),
                    ),
                });
            }
        }

        // 7. Street Lamps & Trees for atmospheric detail
        let lamp_positions = [
            (cx - 3, cy - 7),
            (cx + 3, cy - 7),
            (cx - 3, cy + 7),
            (cx + 3, cy + 7),
            (cx - 7, cy - 3),
            (cx + 7, cy - 3),
            (cx - 7, cy + 3),
            (cx + 7, cy + 3),
            (cx - 3, north_street_y.saturating_sub(1)),
            (cx + 3, north_street_y.saturating_sub(1)),
            (cx - 3, canal_y.saturating_sub(1)),
            (cx + 3, canal_y.saturating_sub(1)),
        ];
        for &(lx, ly) in &lamp_positions {
            if map.is_walkable(lx, ly) && !map.has_object_at(lx, ly) {
                map.place_object(MapObject {
                    id: next_id("lamp"),
                    kind: MapObjectKind::Lamp,
                    name: "Iron Street Lantern".to_string(),
                    x: lx,
                    y: ly,
                    width: 1,
                    height: 1,
                    blocks_movement: true,
                    variant: 0,
                    description: Some(
                        "Oil lantern illuminating the cobblestones after dusk.".to_string(),
                    ),
                });
            }
        }

        let tree_positions = [
            (3, 5),
            (3, 14),
            (3, cy - 4),
            (3, cy + 8),
            (3, canal_y + 3),
            (w - 4, 5),
            (w - 4, 14),
            (w - 4, cy - 4),
            (w - 4, cy + 8),
            (w - 4, canal_y + 3),
            (cx - 8, 5),
            (cx + 8, 5),
            (cx - 6, canal_y - 2),
            (cx + 6, canal_y - 2),
            (cx - 5, h - 4),
            (cx + 5, h - 4),
        ];
        for (i, &(tx, ty)) in tree_positions.iter().enumerate() {
            if map.can_place_rect(tx, ty, 1, 1) {
                map.place_object(MapObject {
                    id: next_id("tree"),
                    kind: MapObjectKind::Tree,
                    name: "District Oak".to_string(),
                    x: tx,
                    y: ty,
                    width: 1,
                    height: 1,
                    blocks_movement: true,
                    variant: (i % 3) as u32,
                    description: Some(
                        "Leafy shade tree lining the outer district paths.".to_string(),
                    ),
                });
            }
        }

        map
    }

    fn has_object_at(&self, x: u32, y: u32) -> bool {
        self.objects
            .iter()
            .any(|o| x >= o.x && x < o.x + o.width && y >= o.y && y < o.y + o.height)
    }

    fn can_place_rect(&self, x: u32, y: u32, w: u32, h: u32) -> bool {
        if x < 2 || y < 4 || x + w >= self.width - 1 || y + h >= self.height - 2 {
            return false;
        }
        for dy in 0..h {
            for dx in 0..w {
                let tx = x + dx;
                let ty = y + dy;
                let Some(tile) = self.get_tile(tx, ty) else {
                    return false;
                };
                if tile.surface != SurfaceType::Grass
                    || !tile.walkable
                    || self.has_object_at(tx, ty)
                {
                    return false;
                }
            }
        }
        true
    }

    fn place_object(&mut self, obj: MapObject) {
        if obj.blocks_movement {
            for dy in 0..obj.height {
                for dx in 0..obj.width {
                    if let Some(t) = self.get_tile_mut(obj.x + dx, obj.y + dy) {
                        t.walkable = false;
                        if matches!(
                            obj.kind,
                            MapObjectKind::House | MapObjectKind::Shop | MapObjectKind::Civic
                        ) {
                            t.surface = SurfaceType::BuildingFloor;
                        }
                    }
                }
            }
        }
        self.objects.push(obj);
    }
}
