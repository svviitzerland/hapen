use hapen_common::{ChunkCoord, ChunkDescriptor};
use hapen_world::BiomeMap;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

#[derive(Default)]
struct WorldRegistry {
    chunks: HashMap<ChunkCoord, ChunkDescriptor>,
}

impl WorldRegistry {
    fn register_chunk(&mut self, descriptor: ChunkDescriptor) {
        self.chunks.insert(descriptor.coord, descriptor);
    }

    fn get_chunk(&self, coord: &ChunkCoord) -> Option<&ChunkDescriptor> {
        self.chunks.get(coord)
    }

    fn chunks_in_range(&self, center: ChunkCoord, radius: i32) -> Vec<&ChunkDescriptor> {
        self.chunks
            .values()
            .filter(|c| c.coord.distance_to(&center) <= radius)
            .collect()
    }
}

#[tokio::main]
async fn main() {
    println!("Hapen Server starting...");

    let registry = Arc::new(RwLock::new(WorldRegistry::default()));
    let biome_map = BiomeMap::new(hapen_common::WORLD_SEED);

    println!("World registry initialized with seed {}", hapen_common::WORLD_SEED);
    println!("Server ready. Waiting for connections...");

    // TODO: TCP/WebSocket listener for client connections
    // TODO: Handle chunk registration from clients
    // TODO: Broadcast chunk updates to nearby players

    tokio::signal::ctrl_c().await.ok();
    println!("Server shutting down.");
}
