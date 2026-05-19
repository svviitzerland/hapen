use hapen_common::{Biome, CHUNK_RESOLUTION, CHUNK_SIZE};
use noise::{NoiseFn, Perlin};

pub struct TerrainGenerator {
    height_noise: Perlin,
    _detail_noise: Perlin,
    mountain_noise: Perlin,
}

impl TerrainGenerator {
    pub fn new(seed: u32) -> Self {
        Self {
            height_noise: Perlin::new(seed),
            _detail_noise: Perlin::new(seed.wrapping_add(1)),
            mountain_noise: Perlin::new(seed.wrapping_add(2)),
        }
    }

    pub fn sample_height(&self, world_x: f32, world_z: f32, biome: Biome) -> f32 {
        let x = world_x as f64;
        let z = world_z as f64;

        let base = self.layered_noise(x, z, 0.002, 6, 0.5, 2.0);

        let detail = self.layered_noise(x, z, 0.01, 4, 0.4, 2.5);

        let ridged = {
            let v = self.mountain_noise.get([x * 0.003, z * 0.003]);
            1.0 - (v.abs() * 2.0).min(1.0)
        };

        let combined = match biome {
            Biome::Mountains => {
                base * 0.3 + ridged * 0.6 + detail * 0.1
            }
            Biome::Plains => {
                base * 0.7 + detail * 0.3
            }
            Biome::Desert => {
                let dunes = (x * 0.008 + z * 0.005).sin() * 0.3;
                base * 0.5 + detail * 0.2 + dunes
            }
            Biome::Forest => {
                base * 0.5 + detail * 0.4 + ridged * 0.1
            }
            Biome::Ocean => {
                let waves = (x * 0.02).sin() * 0.05 + (z * 0.015).cos() * 0.03;
                base * 0.3 + waves
            }
            Biome::Tundra => {
                base * 0.6 + detail * 0.3 + ridged * 0.1
            }
        };

        biome.base_height() + combined as f32 * biome.height_scale()
    }

    pub fn generate_heightmap(&self, chunk_x: i32, chunk_z: i32, biome: Biome) -> Vec<f32> {
        let res = CHUNK_RESOLUTION + 1;
        let step = CHUNK_SIZE / CHUNK_RESOLUTION as f32;
        let origin_x = chunk_x as f32 * CHUNK_SIZE;
        let origin_z = chunk_z as f32 * CHUNK_SIZE;

        let mut heights = Vec::with_capacity((res * res) as usize);

        for z in 0..res {
            for x in 0..res {
                let wx = origin_x + x as f32 * step;
                let wz = origin_z + z as f32 * step;
                heights.push(self.sample_height(wx, wz, biome));
            }
        }

        heights
    }

    fn layered_noise(
        &self,
        x: f64,
        z: f64,
        base_freq: f64,
        octaves: u32,
        persistence: f64,
        lacunarity: f64,
    ) -> f64 {
        let mut value = 0.0;
        let mut amplitude = 1.0;
        let mut frequency = base_freq;
        let mut max_amp = 0.0;

        for _ in 0..octaves {
            value += self.height_noise.get([x * frequency, z * frequency]) * amplitude;
            max_amp += amplitude;
            amplitude *= persistence;
            frequency *= lacunarity;
        }

        value / max_amp
    }
}
