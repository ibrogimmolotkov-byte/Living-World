// Deterministic, server-authoritative expanded Shiganshina-inspired district.
// Existing maps <=128 tiles retain their original generator unchanged.
use uuid::Uuid;

use super::map::{MapObject, MapObjectKind, MapTile, SurfaceType, WorldMap};
use super::player::GridCoord;

pub const EXPANDED_MIN: u32 = 144;
pub const DEFAULT_SIZE: u32 = 160;
pub const LEGACY_SIZE: u32 = 64;

pub fn is_expanded(width: u32, height: u32) -> bool {
    width >= EXPANDED_MIN && height >= EXPANDED_MIN
}

fn bounds(width: u32, height: u32, y: u32) -> Option<(u32, u32)> {
    let top = 8;
    let bottom = height - 9;
    if y < top || y > bottom {
        return None;
    }
    // The district bulges southwards from a straight north wall. The lower
    // two sides step inwards, producing the fortified octagonal silhouette.
    let corner = bottom - 30;
    let inset = y.saturating_sub(corner);
    Some((8 + inset, width - 9 - inset))
}

fn inside(width: u32, height: u32, x: i32, y: i32) -> bool {
    x >= 0
        && y >= 0
        && bounds(width, height, y as u32)
            .is_some_and(|(left, right)| x as u32 >= left && x as u32 <= right)
}

/// The canonical city's residents remain the same people; scaled destination
/// coordinates must be inside the new curved district, not outside its wall.
pub fn resident_anchor(map: &WorldMap, desired: GridCoord) -> GridCoord {
    if !is_expanded(map.width, map.height) {
        return map.nearest_walkable(desired);
    }
    let y = desired.y.clamp(12, map.height - 13);
    let (left, right) = bounds(map.width, map.height, y).unwrap_or((8, map.width - 9));
    map.nearest_walkable(GridCoord {
        x: desired.x.clamp(left + 5, right - 5),
        y,
    })
}

struct City {
    map: WorldMap,
    wall: Vec<bool>,
    used: Vec<bool>,
    next: u32,
}

impl City {
    fn idx(&self, x: u32, y: u32) -> usize {
        self.map.tile_index(x, y)
    }

    fn interior(&self, x: u32, y: u32) -> bool {
        self.map.in_bounds(x, y)
            && inside(self.map.width, self.map.height, x as i32, y as i32)
            && !self.wall[self.idx(x, y)]
    }

    fn paint(&mut self, x: u32, y: u32, surface: SurfaceType, walkable: bool) {
        if let Some(tile) = self.map.get_tile_mut(x, y) {
            tile.elevation = if surface == SurfaceType::Water { -1 } else { 0 };
            tile.surface = surface;
            tile.walkable = walkable;
        }
    }

    fn street(&mut self, x: u32, y: u32) {
        if self.interior(x, y) {
            self.paint(x, y, SurfaceType::Cobblestone, true);
        }
    }

    fn free_rect(&self, x: u32, y: u32, w: u32, h: u32) -> bool {
        x + w <= self.map.width
            && y + h <= self.map.height
            && (y..y + h).all(|yy| (x..x + w).all(|xx| !self.used[self.idx(xx, yy)]))
    }

    fn grass_lot(&self, x: u32, y: u32, w: u32, h: u32) -> bool {
        self.free_rect(x, y, w, h)
            && (y..y + h).all(|yy| {
                (x..x + w).all(|xx| {
                    self.interior(xx, yy)
                        && self.map.tiles[self.idx(xx, yy)].surface == SurfaceType::Grass
                })
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn place(
        &mut self,
        kind: MapObjectKind,
        name: impl Into<String>,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        blocks: bool,
        variant: u32,
        description: &str,
    ) {
        if !self.free_rect(x, y, width, height) {
            return;
        }
        self.next += 1;
        for yy in y..y + height {
            for xx in x..x + width {
                let i = self.idx(xx, yy);
                self.used[i] = true;
                if blocks {
                    self.map.tiles[i].walkable = false;
                }
                if matches!(
                    kind,
                    MapObjectKind::House | MapObjectKind::Shop | MapObjectKind::Civic
                ) {
                    self.map.tiles[i].surface = SurfaceType::BuildingFloor;
                }
            }
        }
        self.map.objects.push(MapObject {
            id: format!("expanded_{}", self.next),
            kind,
            name: name.into(),
            x,
            y,
            width,
            height,
            blocks_movement: blocks,
            variant,
            description: Some(description.to_string()),
        });
    }

    fn plaza(&mut self, cx: u32, cy: u32, radius_x: u32, radius_y: u32) {
        for y in cy - radius_y..=cy + radius_y {
            for x in cx - radius_x..=cx + radius_x {
                if self.interior(x, y) {
                    self.paint(x, y, SurfaceType::Plaza, true);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn landmark(
        &mut self,
        kind: MapObjectKind,
        name: &str,
        bx: u32,
        by: u32,
        bw: u32,
        bh: u32,
        var: u32,
        desc: &str,
    ) {
        // A building sits beside the intended landmark coordinate, never on
        // a reserved street, courtyard, moat, or another object footprint.
        for radius in 0..=9i32 {
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if dx.abs().max(dy.abs()) != radius {
                        continue;
                    }
                    let x = bx as i32 + dx;
                    let y = by as i32 + dy;
                    if x < 0 || y < 0 {
                        continue;
                    }
                    if self.grass_lot(x as u32, y as u32, bw, bh) {
                        self.place(kind, name, x as u32, y as u32, bw, bh, true, var, desc);
                        return;
                    }
                }
            }
        }
    }
}

pub fn generate(world_id: Uuid, w: u32, h: u32) -> WorldMap {
    let top = 8;
    let bottom = h - 9;
    let cx = w / 2;
    let cy = h / 2;
    let canal_y = h * 7 / 10;
    let canal_height = 4;
    let mut c = City {
        map: WorldMap {
            world_id,
            location: "Shiganshina District".into(),
            width: w,
            height: h,
            tile_width: 64,
            tile_height: 32,
            tiles: Vec::with_capacity((w * h) as usize),
            objects: Vec::new(),
        },
        wall: vec![false; (w * h) as usize],
        used: vec![false; (w * h) as usize],
        next: 0,
    };
    for y in 0..h {
        for x in 0..w {
            // Three-thick defensive curtain, including the stepped diagonals.
            let wall = inside(w, h, x as i32, y as i32)
                && [(-2, 0), (2, 0), (0, -2), (0, 2), (0, -3), (0, 3)]
                    .iter()
                    .any(|(dx, dy)| !inside(w, h, x as i32 + dx, y as i32 + dy));
            let gate = x >= cx - 4 && x <= cx + 4 && (y <= top + 2 || y >= bottom - 2);
            let wall = wall && !gate;
            let i = c.idx(x, y);
            c.wall[i] = wall;
            c.map.tiles.push(MapTile {
                x,
                y,
                surface: if wall {
                    SurfaceType::WallBase
                } else {
                    SurfaceType::Grass
                },
                walkable: !wall,
                elevation: if wall { 3 } else { 0 },
            });
        }
    }

    // Primary axial boulevard extends outside both gates. Other streets always
    // stop at the district wall. The north gate opens inward to Wall Maria;
    // the south gate opens toward the outer territory.
    for y in 0..h {
        for x in cx - 3..=cx + 3 {
            if !c.wall[c.idx(x, y)] {
                c.paint(x, y, SurfaceType::Cobblestone, true);
            }
        }
    }
    for y in top..=top + 2 {
        for x in cx - 4..=cx + 4 {
            c.paint(x, y, SurfaceType::GateFloor, true);
        }
    }
    for y in bottom - 2..=bottom {
        for x in cx - 4..=cx + 4 {
            c.paint(x, y, SurfaceType::GateFloor, true);
        }
    }
    c.place(
        MapObjectKind::InnerGate,
        "Wall Maria Inner Gate",
        cx - 4,
        top,
        9,
        3,
        false,
        0,
        "Northern connection into the protected territory of Wall Maria.",
    );
    c.place(
        MapObjectKind::OuterGate,
        "Shiganshina Outer Gate",
        cx - 4,
        bottom - 2,
        9,
        3,
        false,
        0,
        "Southern outer gate of the fortified border district.",
    );

    // Towers replace sections of the curtain rather than overlapping them.
    for x in [22, cx - 14, cx + 12, w - 25] {
        if (top..top + 3).all(|yy| (x..x + 3).all(|xx| c.wall[c.idx(xx, yy)])) {
            c.place(
                MapObjectKind::WallTower,
                "Garrison Watchtower",
                x,
                top,
                3,
                3,
                true,
                0,
                "Watchtower integrated into the northern wall.",
            );
        }
    }
    for x in [8, w - 10] {
        for y in [22, 48, 74, 100] {
            if (y..y + 3).all(|yy| (x..x + 2).all(|xx| c.wall[c.idx(xx, yy)])) {
                c.place(
                    MapObjectKind::WallTower,
                    "Curtain Watchtower",
                    x,
                    y,
                    2,
                    3,
                    true,
                    1,
                    "Watchtower integrated into the curtain wall.",
                );
            }
        }
    }
    // Pack the remaining exact wall mask into nonoverlapping short rectangular
    // pieces. Both horizontal and vertical runs retain real tile footprints.
    for y in top..=bottom {
        for x in 0..w {
            if !c.wall[c.idx(x, y)] || c.used[c.idx(x, y)] {
                continue;
            }
            let mut bw = 1;
            while bw < 7 && x + bw < w && c.wall[c.idx(x + bw, y)] && !c.used[c.idx(x + bw, y)] {
                bw += 1;
            }
            let mut bh = 1;
            while bh < 7
                && y + bh < h
                && (x..x + bw).all(|xx| c.wall[c.idx(xx, y + bh)] && !c.used[c.idx(xx, y + bh)])
            {
                bh += 1;
            }
            c.place(
                MapObjectKind::WallMaria,
                "Wall Maria",
                x,
                y,
                bw,
                bh,
                true,
                u32::from(bh > bw),
                "Massive defensive curtain wall enclosing the district.",
            );
        }
    }

    // Main/secondary street mesh. The varied widths and lots divide a compact
    // medieval city into distinct neighborhoods, not one oversized central square.
    let avenues = [
        cx - 50,
        cx - 38,
        cx - 25,
        cx - 13,
        cx + 12,
        cx + 24,
        cx + 37,
        cx + 49,
    ];
    for x in avenues {
        for y in top + 3..bottom - 2 {
            for dx in 0..2 {
                c.street(x + dx, y);
            }
        }
    }
    let cross_streets = [
        top + 12,
        top + 27,
        top + 42,
        cy - 11,
        cy,
        cy + 14,
        canal_y - 5,
        canal_y + 8,
        bottom - 13,
    ];
    for y in cross_streets {
        for x in 9..w - 9 {
            for dy in 0..2 {
                c.street(x, y + dy);
            }
        }
    }

    // Canal connects the southern commercial quarter. All crossings have a
    // matching authoritative bridge footprint and no accidental road crossing.
    for y in canal_y..canal_y + canal_height {
        for x in 0..w {
            if c.interior(x, y) {
                c.paint(x, y, SurfaceType::Water, false);
            }
        }
    }
    for (bx, bw) in [
        (cx - 50, 3),
        (cx - 25, 3),
        (cx - 3, 7),
        (cx + 24, 3),
        (cx + 49, 3),
    ] {
        for y in canal_y..canal_y + canal_height {
            for x in bx..bx + bw {
                c.paint(x, y, SurfaceType::Cobblestone, true);
            }
        }
        c.place(
            MapObjectKind::Bridge,
            "Stone Canal Bridge",
            bx,
            canal_y,
            bw,
            canal_height,
            false,
            0,
            "Masonry crossing between the north town and dock quarter.",
        );
    }
    for y in [canal_y - 1, canal_y + canal_height] {
        for x in 0..w {
            c.street(x, y);
        }
    }

    // City squares: market center, small west/east civic squares, north gate court.
    c.plaza(cx, cy, 10, 8);
    c.plaza(cx - 39, cy - 16, 5, 4);
    c.plaza(cx + 37, cy + 15, 5, 4);
    c.plaza(cx, top + 11, 10, 5);
    c.place(
        MapObjectKind::Fountain,
        "Central Plaza Fountain",
        cx - 1,
        cy - 1,
        3,
        3,
        true,
        0,
        "Central public fountain at the marketplace.",
    );
    for (i, (x, y, name)) in [
        (cx - 8, cy - 6, "Produce Stall"),
        (cx - 8, cy + 5, "Cloth Merchant"),
        (cx + 6, cy - 6, "Spice & Tea Stall"),
        (cx + 6, cy + 5, "Flower Stand"),
        (cx - 42, cy - 18, "Western Market Stall"),
        (cx + 34, cy + 17, "Dock Market Stall"),
    ]
    .into_iter()
    .enumerate()
    {
        c.place(
            MapObjectKind::MarketStall,
            name,
            x,
            y,
            2,
            1,
            true,
            i as u32 % 4,
            "Open-air trading stall.",
        );
    }

    // Named workplaces correspond to the original canonical resident districts.
    for (i, (x, y, bw, bh, kind, name, desc)) in [
        (
            cx - 26,
            cy - 16,
            4,
            3,
            MapObjectKind::Shop,
            "Shiganshina Bakery",
            "Bakery serving the central market.",
        ),
        (
            cx + 20,
            cy - 16,
            4,
            3,
            MapObjectKind::Shop,
            "Keller's Blacksmith",
            "Blacksmith and iron workshop.",
        ),
        (
            cx - 25,
            canal_y - 13,
            5,
            4,
            MapObjectKind::Shop,
            "Old Town Tavern",
            "Busy tavern of the southern commercial quarter.",
        ),
        (
            cx + 20,
            canal_y - 13,
            4,
            3,
            MapObjectKind::Shop,
            "Apothecary & General Store",
            "Herbs, medicines and provisions.",
        ),
        (
            cx - 25,
            top + 27,
            6,
            4,
            MapObjectKind::Civic,
            "Garrison Outpost",
            "Garrison quarters inside Wall Maria.",
        ),
        (
            cx + 23,
            top + 27,
            6,
            4,
            MapObjectKind::Civic,
            "Shiganshina Town Hall",
            "Civic registry and council chamber.",
        ),
        (
            cx - 47,
            cy - 10,
            4,
            4,
            MapObjectKind::Civic,
            "District Clinic",
            "Western district physician.",
        ),
        (
            cx + 45,
            cy - 11,
            5,
            4,
            MapObjectKind::Civic,
            "Shiganshina Schoolhouse",
            "Local school and gathering hall.",
        ),
        (
            cx + 16,
            canal_y + 9,
            6,
            4,
            MapObjectKind::Shop,
            "Canal Warehouses",
            "Merchant warehouses at the dockside.",
        ),
        (
            cx - 15,
            canal_y + 9,
            5,
            4,
            MapObjectKind::Shop,
            "Canal Fish Market",
            "Fishmongers and boatmen.",
        ),
        (
            cx + 10,
            top + 18,
            4,
            4,
            MapObjectKind::Civic,
            "Inner Gate Registry",
            "Records passage to the interior.",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        c.landmark(kind, name, x, y, bw, bh, i as u32 % 4, desc);
    }

    // Inside the lower-west bulge, two market gardens retain cultivated strips
    // rather than filling every neighborhood with identical roof blocks.
    for y in canal_y + 12..bottom - 10 {
        for x in cx - 48..cx - 26 {
            if c.interior(x, y)
                && c.map.tiles[c.idx(x, y)].surface == SurfaceType::Grass
                && (x + 1) % 4 <= 1
            {
                c.paint(x, y, SurfaceType::Dirt, true);
            }
        }
    }

    // Dense residential lots with narrow alleys and variation in roof footprints.
    // Every lot fits in unoccupied grass between real streets; no overlap or
    // invented sprite-only buildings. A deterministic coordinate hash creates
    // local asymmetry without changing saved maps across server restarts.
    let mut house_no = 0;
    for y0 in (top + 5..bottom - 4).step_by(5) {
        for x0 in (11..w - 11).step_by(5) {
            let hash = x0.wrapping_mul(97_531) ^ y0.wrapping_mul(61_267);
            let x = x0 + u32::from(hash.is_multiple_of(5));
            let y = y0 + u32::from(hash.is_multiple_of(7));
            let garden = y >= canal_y + 12 && x > cx - 48 && x < cx - 26 && y < bottom - 10;
            if garden && !hash.is_multiple_of(3) {
                continue;
            }
            let bw = 3 + u32::from(hash.is_multiple_of(4));
            let bh = 3 + u32::from(hash.is_multiple_of(6));
            let size = if c.grass_lot(x, y, bw, bh) {
                Some((bw, bh))
            } else if c.grass_lot(x, y, 3, 3) {
                Some((3, 3))
            } else {
                None
            };
            let Some((bw, bh)) = size else { continue };
            // Avoid attached footprints: one-tile alleys remain between lots.
            if !c.free_rect(x - 1, y - 1, bw + 2, bh + 2) {
                continue;
            }
            house_no += 1;
            let market = y.abs_diff(cy) < 12 && x.abs_diff(cx) < 48;
            let industrial = y > canal_y + 5 && x > cx + 12;
            let is_shop =
                (market && hash.is_multiple_of(3)) || (industrial && hash.is_multiple_of(2));
            let (kind, name, desc) = if is_shop {
                (
                    MapObjectKind::Shop,
                    if industrial {
                        format!("Quayside Workshop {house_no}")
                    } else {
                        format!("Market Street Shop {house_no}")
                    },
                    "Working or commercial frontage in the town district.",
                )
            } else {
                (MapObjectKind::House, format!("{} Townhouse {house_no}", if y < cy { if x < cx { "Northwest" } else { "Northeast" } } else if x < cx { "Southwest" } else { "Southeast" }), "Close-packed medieval half-timbered household with a narrow lane to the street.")
            };
            c.place(kind, name, x, y, bw, bh, true, hash % 8, desc);
        }
    }

    // Trees in remaining green yards and orchards, plus small, passable lamp
    // footprints on the main boulevard margins. Never block a bridge/gate.
    for y in (top + 8..bottom - 6).step_by(6) {
        for x in (13..w - 12).step_by(7) {
            if c.grass_lot(x, y, 1, 1)
                && (x.wrapping_mul(13) + y.wrapping_mul(31)).is_multiple_of(4)
            {
                c.place(
                    MapObjectKind::Tree,
                    "District Oak",
                    x,
                    y,
                    1,
                    1,
                    true,
                    (x + y) % 3,
                    "Tree in a small town courtyard.",
                );
            }
        }
    }
    for y in (top + 18..bottom - 7).step_by(8) {
        if y >= canal_y - 1 && y <= canal_y + canal_height {
            continue;
        }
        for x in [cx - 4, cx + 4] {
            if c.interior(x, y) && c.free_rect(x, y, 1, 1) && c.map.is_walkable(x, y) {
                c.place(
                    MapObjectKind::Lamp,
                    "Iron Street Lantern",
                    x,
                    y,
                    1,
                    1,
                    false,
                    0,
                    "Oil lamp along a public street.",
                );
            }
        }
    }
    c.map
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulation::movement::find_path;
    use crate::simulation::npc_scheduler::create_initial_npcs;
    use std::collections::VecDeque;
    use std::time::Instant;

    fn reachable(map: &WorldMap, start: GridCoord) -> Vec<bool> {
        let mut seen = vec![false; map.tiles.len()];
        let mut queue = VecDeque::from([start]);
        seen[map.tile_index(start.x, start.y)] = true;
        while let Some(cell) = queue.pop_front() {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let x = cell.x as i32 + dx;
                let y = cell.y as i32 + dy;
                if x < 0 || y < 0 || !map.is_walkable(x as u32, y as u32) {
                    continue;
                }
                let next = GridCoord {
                    x: x as u32,
                    y: y as u32,
                };
                let idx = map.tile_index(next.x, next.y);
                if !seen[idx] {
                    seen[idx] = true;
                    queue.push_back(next);
                }
            }
        }
        seen
    }

    #[test]
    fn expanded_city_is_dense_deterministic_nonoverlapping_and_connected() {
        let id = Uuid::from_u128(160);
        let now = Instant::now();
        let map = WorldMap::generate_shiganshina(id, DEFAULT_SIZE, DEFAULT_SIZE);
        let generation_ms = now.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(map.tiles.len(), 25_600);
        let repeat = WorldMap::generate_shiganshina(id, DEFAULT_SIZE, DEFAULT_SIZE);
        assert_eq!(
            serde_json::to_value(&repeat).unwrap(),
            serde_json::to_value(&map).unwrap()
        );
        let mut occupied = vec![false; map.tiles.len()];
        for object in &map.objects {
            assert!(object.width > 0 && object.height > 0);
            assert!(object.x + object.width <= map.width && object.y + object.height <= map.height);
            for y in object.y..object.y + object.height {
                for x in object.x..object.x + object.width {
                    let index = map.tile_index(x, y);
                    assert!(!occupied[index], "overlap: {} at ({x},{y})", object.name);
                    occupied[index] = true;
                    if object.blocks_movement {
                        assert!(
                            !map.is_walkable(x, y),
                            "blocking object {} is walkable",
                            object.name
                        );
                    }
                    if matches!(
                        object.kind,
                        MapObjectKind::Bridge | MapObjectKind::OuterGate | MapObjectKind::InnerGate
                    ) {
                        assert!(map.is_walkable(x, y), "crossing {} is blocked", object.name);
                    }
                }
            }
        }
        for tile in &map.tiles {
            if tile.surface == SurfaceType::WallBase {
                assert!(
                    occupied[map.tile_index(tile.x, tile.y)] && !tile.walkable,
                    "wall has gap or no rendered object"
                );
            }
        }
        let count = |kind| map.objects.iter().filter(|obj| obj.kind == kind).count();
        let houses = count(MapObjectKind::House);
        let shops = count(MapObjectKind::Shop);
        let civics = count(MapObjectKind::Civic);
        assert!(
            houses >= 180,
            "need a real dense town, found {houses} houses"
        );
        assert!(shops >= 20 && civics >= 5);
        assert_eq!(count(MapObjectKind::Bridge), 5);
        assert_eq!(count(MapObjectKind::OuterGate), 1);
        assert_eq!(count(MapObjectKind::InnerGate), 1);
        assert!(count(MapObjectKind::WallTower) >= 4);
        let center = GridCoord {
            x: map.width / 2,
            y: map.height / 2 + 3,
        };
        assert!(map.is_walkable(center.x, center.y));
        let seen = reachable(&map, center);
        for object in map.objects.iter().filter(|o| {
            matches!(
                o.kind,
                MapObjectKind::Bridge | MapObjectKind::InnerGate | MapObjectKind::OuterGate
            )
        }) {
            assert!(
                seen[map.tile_index(object.x, object.y)],
                "{} disconnected",
                object.name
            );
        }
        let mut inaccessible = 0;
        for t in &map.tiles {
            if t.walkable
                && inside(map.width, map.height, t.x as i32, t.y as i32)
                && !seen[map.tile_index(t.x, t.y)]
            {
                inaccessible += 1;
            }
        }
        assert_eq!(
            inaccessible, 0,
            "walkable interior islands are not acceptable"
        );
        // Check a long actual A* route through the gates and the whole district.
        let path_start = Instant::now();
        let north = GridCoord { x: center.x, y: 1 };
        let south = GridCoord {
            x: center.x,
            y: map.height - 2,
        };
        let path = find_path(&map, north, south).expect("both gates & canal crossings connect");
        let path_ms = path_start.elapsed().as_secs_f64() * 1000.0;
        assert!(path.len() >= 150);
        assert!(path.iter().all(|p| map.is_walkable(p.x, p.y)));
        let npcs = create_initial_npcs(&map);
        assert_eq!(npcs.len(), 20);
        for npc in &npcs {
            for p in [
                npc.home_tile,
                npc.work_tile,
                npc.leisure_tile,
                npc.food_tile,
            ] {
                assert!(
                    map.is_walkable(p.x, p.y) && seen[map.tile_index(p.x, p.y)],
                    "unreachable NPC anchor: {}",
                    npc.state.name
                );
                assert!(
                    inside(map.width, map.height, p.x as i32, p.y as i32),
                    "NPC anchor outside district"
                );
            }
        }
        let payload = serde_json::to_vec(&map).unwrap().len();
        println!("EXPANDED_CITY tiles={} objects={} houses={} shops={} civics={} wall_pieces={} towers={} bridges={} payload_bytes={} generate_ms={generation_ms:.3} gate_path_tiles={} path_ms={path_ms:.3}", map.tiles.len(), map.objects.len(), houses, shops, civics, count(MapObjectKind::WallMaria), count(MapObjectKind::WallTower), count(MapObjectKind::Bridge), payload, path.len());
    }

    #[test]
    fn legacy_dimensions_keep_original_ids_and_gate_locations() {
        let id = Uuid::from_u128(64);
        for size in [24, 64, 128] {
            let map = WorldMap::generate_shiganshina(id, size, size);
            assert_eq!(map.tiles.len(), (size * size) as usize);
            assert!(map
                .objects
                .iter()
                .all(|obj| !obj.id.starts_with("expanded_")));
            assert_eq!(
                map.objects
                    .iter()
                    .find(|o| o.kind == MapObjectKind::OuterGate)
                    .unwrap()
                    .y,
                0
            );
        }
    }
}
