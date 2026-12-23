use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Extensible World Generation Engine architecture (Stage 2.0 foundation).
///
/// Scope separation (Audit Remediation #7):
/// 1. Working core (`WorldGenerationEngine`, `ChunkCoord`, `ChunkState`, `WorldChunk`,
///    `ChunkDelta`, `ProceduralObjectSpec`, `ChunkGenerator`): deterministic seed-based chunk
///    generation, in-memory chunk cache, delta tracking (`record_delta`), and distance-based
///    unloading (`unload_distant_chunks`).
/// 2. Prototype generator (`SeededDistrictGenerator`): lightweight seeded placeholder generator
///    for future outer districts and countryside chunks. Canonical Shiganshina District remains
///    handcrafted in `domain/map.rs` and is intentionally untouched.
/// 3. Pending persistence integration: the `world_chunks` PostgreSQL table is provisioned in
///    `migrations/003_stage2_living_world.sql`, while repository read/write streaming for
///    procedural chunks is deferred to a future stage (not active in Stage 2.0 runtime).

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct ChunkCoord {
    pub cx: i32,
    pub cy: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ChunkState {
    Unloaded,
    Generated,
    Loaded,
    Dirty,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProceduralObjectSpec {
    pub local_id: String,
    pub kind: String,
    pub local_x: u32,
    pub local_y: u32,
    pub condition: f32,
    pub style_variant: u8,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChunkDelta {
    pub removed_object_ids: Vec<String>,
    pub added_objects: Vec<ProceduralObjectSpec>,
    pub modified_tags: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldChunk {
    pub coord: ChunkCoord,
    pub seed: u64,
    pub biome: String,
    pub state: ChunkState,
    pub objects: Vec<ProceduralObjectSpec>,
    pub delta: ChunkDelta,
}

pub trait ChunkGenerator: Send + Sync {
    fn generate_chunk(&self, world_seed: u64, coord: ChunkCoord) -> WorldChunk;
}

/// Prototype deterministic seeded generator for future outer districts & countryside chunks.
/// Does not generate new playable districts in Stage 2.0; Shiganshina remains handcrafted.
pub struct SeededDistrictGenerator;

impl ChunkGenerator for SeededDistrictGenerator {
    fn generate_chunk(&self, world_seed: u64, coord: ChunkCoord) -> WorldChunk {
        let mut h = world_seed
            ^ ((coord.cx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            ^ ((coord.cy as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
        let mut next_u64 = || {
            h = h
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            h
        };

        let biome = match next_u64() % 3 {
            0 => "european_meadow",
            1 => "suburban_orchard",
            _ => "canal_outskirts",
        }
        .to_string();

        let object_count = 3 + (next_u64() % 4) as usize;
        let mut objects = Vec::with_capacity(object_count);
        for i in 0..object_count {
            let r = next_u64();
            let kind = match r % 4 {
                0 => "timber_cottage",
                1 => "oak_tree",
                2 => "stone_well",
                _ => "farm_fence",
            }
            .to_string();
            objects.push(ProceduralObjectSpec {
                local_id: format!("chunk_{}_{}_obj_{}", coord.cx, coord.cy, i),
                kind,
                local_x: (r as u32 % 14) + 1,
                local_y: ((r >> 8) as u32 % 14) + 1,
                condition: 0.75 + ((r >> 16) % 25) as f32 / 100.0,
                style_variant: ((r >> 24) % 4) as u8,
                tags: vec!["procedural".to_string(), biome.clone()],
            });
        }

        WorldChunk {
            coord,
            seed: world_seed,
            biome,
            state: ChunkState::Generated,
            objects,
            delta: ChunkDelta::default(),
        }
    }
}

/// Manages in-memory streaming, caching, and delta-tracking of procedural world chunks.
/// PostgreSQL `world_chunks` persistence integration is planned for a subsequent stage.
pub struct WorldGenerationEngine {
    pub world_seed: u64,
    generator: Box<dyn ChunkGenerator>,
    loaded_chunks: HashMap<ChunkCoord, WorldChunk>,
}

impl WorldGenerationEngine {
    pub fn new(world_seed: u64) -> Self {
        Self {
            world_seed,
            generator: Box::new(SeededDistrictGenerator),
            loaded_chunks: HashMap::new(),
        }
    }

    pub fn load_chunk(&mut self, coord: ChunkCoord) -> &WorldChunk {
        self.loaded_chunks.entry(coord).or_insert_with(|| {
            let mut chunk = self.generator.generate_chunk(self.world_seed, coord);
            chunk.state = ChunkState::Loaded;
            chunk
        })
    }

    pub fn record_delta(&mut self, coord: ChunkCoord, added: ProceduralObjectSpec) {
        let chunk = self.loaded_chunks.entry(coord).or_insert_with(|| {
            let mut c = self.generator.generate_chunk(self.world_seed, coord);
            c.state = ChunkState::Loaded;
            c
        });
        chunk.objects.push(added.clone());
        chunk.delta.added_objects.push(added);
        chunk.state = ChunkState::Dirty;
    }

    pub fn unload_distant_chunks(&mut self, center: ChunkCoord, keep_radius: i32) -> usize {
        let before = self.loaded_chunks.len();
        self.loaded_chunks.retain(|coord, _| {
            (coord.cx - center.cx).abs() <= keep_radius
                && (coord.cy - center.cy).abs() <= keep_radius
        });
        before - self.loaded_chunks.len()
    }

    /// Explicitly marks that procedural chunk streaming is a Stage 2.0 foundation prototype
    /// and is NOT wired into the active Shiganshina runtime tick.
    pub const STAGE2_PROTOTYPE_ONLY: bool = true;

    pub fn is_integrated_in_runtime(&self) -> bool {
        false
    }

    pub fn loaded_count(&self) -> usize {
        self.loaded_chunks.len()
    }
}
