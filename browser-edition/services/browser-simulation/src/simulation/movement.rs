use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use crate::domain::map::WorldMap;
use crate::domain::player::{GridCoord, Position};

#[derive(Copy, Clone, Eq, PartialEq)]
struct Node {
    f_score: u32,
    g_score: u32,
    coord: GridCoord,
}

impl Ord for Node {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f_score
            .cmp(&self.f_score)
            .then_with(|| other.g_score.cmp(&self.g_score))
            .then_with(|| self.coord.x.cmp(&other.coord.x))
            .then_with(|| self.coord.y.cmp(&other.coord.y))
    }
}

impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn heuristic(a: GridCoord, b: GridCoord) -> u32 {
    let dx = a.x.abs_diff(b.x);
    let dy = a.y.abs_diff(b.y);
    // Octile distance scaled by 10 (orthogonal = 10, diagonal = 14)
    let min = dx.min(dy);
    let max = dx.max(dy);
    min * 14 + (max - min) * 10
}

/// Computes a shortest walkable path from `start` to `goal` using A*.
/// Returns `None` if `goal` is out of bounds, non-walkable, or unreachable.
pub fn find_path(map: &WorldMap, start: GridCoord, goal: GridCoord) -> Option<Vec<GridCoord>> {
    if !map.in_bounds(start.x, start.y) || !map.in_bounds(goal.x, goal.y) {
        return None;
    }
    if !map.is_walkable(goal.x, goal.y) {
        return None;
    }
    if start == goal {
        return Some(vec![goal]);
    }

    let mut open = BinaryHeap::new();
    let mut came_from: HashMap<GridCoord, GridCoord> = HashMap::new();
    let mut g_scores: HashMap<GridCoord, u32> = HashMap::new();

    g_scores.insert(start, 0);
    open.push(Node {
        f_score: heuristic(start, goal),
        g_score: 0,
        coord: start,
    });

    const DIRS: [(i32, i32, u32); 8] = [
        (0, -1, 10),
        (1, 0, 10),
        (0, 1, 10),
        (-1, 0, 10),
        (1, -1, 14),
        (1, 1, 14),
        (-1, 1, 14),
        (-1, -1, 14),
    ];

    while let Some(current) = open.pop() {
        if current.coord == goal {
            let mut path = vec![goal];
            let mut cur = goal;
            while let Some(&prev) = came_from.get(&cur) {
                if prev == start {
                    break;
                }
                path.push(prev);
                cur = prev;
            }
            path.reverse();
            return Some(path);
        }

        if let Some(&best_g) = g_scores.get(&current.coord) {
            if current.g_score > best_g {
                continue;
            }
        }

        for &(dx, dy, step_cost) in &DIRS {
            let nx = current.coord.x as i32 + dx;
            let ny = current.coord.y as i32 + dy;
            if nx < 0 || ny < 0 {
                continue;
            }
            let nx_u = nx as u32;
            let ny_u = ny as u32;
            if !map.is_walkable(nx_u, ny_u) {
                continue;
            }
            // Prevent diagonal corner cutting through walls/buildings
            if dx != 0 && dy != 0 {
                let adj1 = map.is_walkable((current.coord.x as i32 + dx) as u32, current.coord.y);
                let adj2 = map.is_walkable(current.coord.x, (current.coord.y as i32 + dy) as u32);
                if !adj1 || !adj2 {
                    continue;
                }
            }

            let neighbor = GridCoord { x: nx_u, y: ny_u };
            let tentative_g = current.g_score + step_cost;
            let is_better = g_scores
                .get(&neighbor)
                .map(|&g| tentative_g < g)
                .unwrap_or(true);

            if is_better {
                came_from.insert(neighbor, current.coord);
                g_scores.insert(neighbor, tentative_g);
                open.push(Node {
                    f_score: tentative_g + heuristic(neighbor, goal),
                    g_score: tentative_g,
                    coord: neighbor,
                });
            }
        }
    }

    None
}

/// Advances a position along a waypoint path by `max_distance` tiles.
/// Returns `(moved, new_direction_radians)`.
pub fn step_along_path(
    pos: &mut Position,
    path: &mut Vec<GridCoord>,
    max_distance: f32,
) -> (bool, f32) {
    if path.is_empty() || max_distance <= 0.0 {
        return (false, 0.0);
    }

    let mut remaining = max_distance;
    let mut moved = false;
    let mut direction = 0.0f32;

    while remaining > 0.0 && !path.is_empty() {
        let target = path[0];
        let tx = target.x as f32;
        let ty = target.y as f32;
        let dx = tx - pos.x;
        let dy = ty - pos.y;
        let dist = (dx * dx + dy * dy).sqrt();

        if dist <= 0.001 {
            pos.x = tx;
            pos.y = ty;
            path.remove(0);
            continue;
        }

        direction = dy.atan2(dx);
        moved = true;

        if dist <= remaining {
            pos.x = tx;
            pos.y = ty;
            remaining -= dist;
            path.remove(0);
        } else {
            let ratio = remaining / dist;
            pos.x += dx * ratio;
            pos.y += dy * ratio;
            remaining = 0.0;
        }
    }

    (moved, direction)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn astar_finds_path_around_fountain() {
        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let start = GridCoord { x: 29, y: 31 };
        let goal = GridCoord { x: 34, y: 31 };
        let path = find_path(&map, start, goal).expect("should find path around fountain");
        assert!(!path.is_empty());
        assert_eq!(*path.last().unwrap(), goal);
        for step in &path {
            assert!(map.is_walkable(step.x, step.y));
        }
    }

    #[test]
    fn astar_rejects_wall_maria_target() {
        let map = WorldMap::generate_shiganshina(Uuid::new_v4(), 64, 64);
        let start = GridCoord { x: 32, y: 32 };
        let wall_tile = GridCoord { x: 10, y: 0 };
        assert!(!map.is_walkable(wall_tile.x, wall_tile.y));
        assert!(find_path(&map, start, wall_tile).is_none());
    }
}
