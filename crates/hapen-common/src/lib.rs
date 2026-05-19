pub mod blueprint;
pub mod pack;

pub use blueprint::WorldBlueprint;
pub use pack::load_world_pack;
use serde::{Deserialize, Serialize};

pub const CHUNK_SIZE: f32 = 64.0;
pub const CHUNK_RESOLUTION: u32 = 64;
pub const VIEW_DISTANCE: i32 = 8;
pub const WORLD_SEED: u32 = 42;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

impl ChunkCoord {
    pub fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    pub fn world_origin(&self) -> (f32, f32) {
        (self.x as f32 * CHUNK_SIZE, self.z as f32 * CHUNK_SIZE)
    }

    pub fn from_world_pos(wx: f32, wz: f32) -> Self {
        Self {
            x: (wx / CHUNK_SIZE).floor() as i32,
            z: (wz / CHUNK_SIZE).floor() as i32,
        }
    }

    pub fn distance_to(&self, other: &ChunkCoord) -> i32 {
        (self.x - other.x).abs().max((self.z - other.z).abs())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Biome {
    Plains,
    Mountains,
    Desert,
    Forest,
    Ocean,
    Tundra,
}

impl Biome {
    pub fn height_scale(&self) -> f32 {
        match self {
            Biome::Plains => 8.0,
            Biome::Mountains => 80.0,
            Biome::Desert => 12.0,
            Biome::Forest => 20.0,
            Biome::Ocean => 5.0,
            Biome::Tundra => 15.0,
        }
    }

    pub fn base_height(&self) -> f32 {
        match self {
            Biome::Plains => 2.0,
            Biome::Mountains => 30.0,
            Biome::Desert => 5.0,
            Biome::Forest => 8.0,
            Biome::Ocean => -20.0,
            Biome::Tundra => 10.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkDescriptor {
    pub coord: ChunkCoord,
    pub seed: u32,
    pub biome: Biome,
    pub owner: Option<String>,
    pub ai_prompt: Option<String>,
}
