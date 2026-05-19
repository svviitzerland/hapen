use hapen_common::Biome;
use noise::{NoiseFn, Perlin};

pub struct BiomeMap {
    temperature: Perlin,
    humidity: Perlin,
}

impl BiomeMap {
    pub fn new(seed: u32) -> Self {
        Self {
            temperature: Perlin::new(seed.wrapping_add(100)),
            humidity: Perlin::new(seed.wrapping_add(200)),
        }
    }

    pub fn get_biome(&self, chunk_x: i32, chunk_z: i32) -> Biome {
        let scale = 0.01;
        let x = chunk_x as f64 * scale;
        let z = chunk_z as f64 * scale;

        let temp = self.temperature.get([x, z]);
        let humid = self.humidity.get([x, z]);

        match (temp, humid) {
            (t, _) if t < -0.5 => Biome::Tundra,
            (t, h) if t < -0.1 && h > 0.0 => Biome::Forest,
            (t, h) if t > 0.3 && h < -0.2 => Biome::Desert,
            (_, h) if h < -0.5 => Biome::Ocean,
            (t, h) if t > 0.0 && h > 0.2 => Biome::Mountains,
            _ => Biome::Plains,
        }
    }
}
