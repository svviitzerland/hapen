use hapen_common::blueprint::SurfaceColors;
use hapen_common::{Biome, CHUNK_RESOLUTION, CHUNK_SIZE};

pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

pub struct MeshOptions {
    pub custom_colors: Option<SurfaceColors>,
    pub height_scale_override: Option<f32>,
}

impl Default for MeshOptions {
    fn default() -> Self {
        Self {
            custom_colors: None,
            height_scale_override: None,
        }
    }
}

impl MeshData {
    pub fn from_heightmap(
        heightmap: &[f32],
        chunk_x: i32,
        chunk_z: i32,
        biome: Biome,
    ) -> Self {
        Self::from_heightmap_with_options(heightmap, chunk_x, chunk_z, biome, &MeshOptions::default())
    }

    pub fn from_heightmap_with_options(
        heightmap: &[f32],
        chunk_x: i32,
        chunk_z: i32,
        biome: Biome,
        options: &MeshOptions,
    ) -> Self {
        let res = CHUNK_RESOLUTION + 1;
        let step = CHUNK_SIZE / CHUNK_RESOLUTION as f32;
        let origin_x = chunk_x as f32 * CHUNK_SIZE;
        let origin_z = chunk_z as f32 * CHUNK_SIZE;
        let vertex_count = (res * res) as usize;

        let mut positions = Vec::with_capacity(vertex_count);
        let mut normals = Vec::with_capacity(vertex_count);
        let mut colors = Vec::with_capacity(vertex_count);

        let height_min = heightmap.iter().cloned().fold(f32::INFINITY, f32::min);
        let height_max = heightmap.iter().cloned().fold(f32::NEG_INFINITY, f32::max);

        for z in 0..res {
            for x in 0..res {
                let idx = (z * res + x) as usize;
                let wx = origin_x + x as f32 * step;
                let wz = origin_z + z as f32 * step;
                let wy = heightmap[idx];

                positions.push([wx, wy, wz]);

                let normal = compute_normal(heightmap, x, z, res, step);
                normals.push(normal);

                let color = match &options.custom_colors {
                    Some(sc) if sc.has_any() => {
                        custom_height_color(wy, height_min, height_max, sc)
                    }
                    _ => biome_height_color(wy, biome),
                };
                colors.push(color);
            }
        }

        let mut indices = Vec::with_capacity((CHUNK_RESOLUTION * CHUNK_RESOLUTION * 6) as usize);
        for z in 0..CHUNK_RESOLUTION {
            for x in 0..CHUNK_RESOLUTION {
                let tl = z * res + x;
                let tr = tl + 1;
                let bl = (z + 1) * res + x;
                let br = bl + 1;

                indices.push(tl);
                indices.push(bl);
                indices.push(tr);

                indices.push(tr);
                indices.push(bl);
                indices.push(br);
            }
        }

        Self {
            positions,
            normals,
            colors,
            indices,
        }
    }
}

fn lerp_color(a: &[f32; 4], b: &[f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

fn custom_height_color(
    height: f32,
    height_min: f32,
    height_max: f32,
    colors: &SurfaceColors,
) -> [f32; 4] {
    let range = (height_max - height_min).max(1.0);
    let t = (height - height_min) / range;

    let default_low = [0.2, 0.3, 0.6, 1.0];
    let default_mid = [0.3, 0.6, 0.2, 1.0];
    let default_high = [0.5, 0.45, 0.4, 1.0];
    let default_peak = [0.9, 0.9, 0.95, 1.0];

    let low = colors.low.as_ref().unwrap_or(&default_low);
    let mid = colors.mid.as_ref().unwrap_or(&default_mid);
    let high = colors.high.as_ref().unwrap_or(&default_high);
    let peak = colors.peak.as_ref().unwrap_or(&default_peak);

    if t < 0.25 {
        let water = colors.water.as_ref().unwrap_or(low);
        lerp_color(water, low, t / 0.25)
    } else if t < 0.5 {
        lerp_color(low, mid, (t - 0.25) / 0.25)
    } else if t < 0.75 {
        lerp_color(mid, high, (t - 0.5) / 0.25)
    } else {
        lerp_color(high, peak, (t - 0.75) / 0.25)
    }
}

fn compute_normal(heightmap: &[f32], x: u32, z: u32, res: u32, step: f32) -> [f32; 3] {
    let idx = |x: u32, z: u32| -> f32 {
        heightmap[(z * res + x) as usize]
    };

    let hx_left = if x > 0 { idx(x - 1, z) } else { idx(x, z) };
    let hx_right = if x < res - 1 { idx(x + 1, z) } else { idx(x, z) };
    let hz_up = if z > 0 { idx(x, z - 1) } else { idx(x, z) };
    let hz_down = if z < res - 1 { idx(x, z + 1) } else { idx(x, z) };

    let dx = hx_right - hx_left;
    let dz = hz_down - hz_up;

    let scale = if x == 0 || x == res - 1 { step } else { step * 2.0 };
    let scale_z = if z == 0 || z == res - 1 { step } else { step * 2.0 };

    let nx = -dx / scale;
    let ny = 1.0;
    let nz = -dz / scale_z;

    let len = (nx * nx + ny * ny + nz * nz).sqrt();
    [nx / len, ny / len, nz / len]
}

fn biome_height_color(height: f32, biome: Biome) -> [f32; 4] {
    match biome {
        Biome::Plains => {
            if height < 0.0 {
                [0.2, 0.3, 0.6, 1.0]
            } else if height < 3.0 {
                [0.76, 0.7, 0.5, 1.0]
            } else if height < 15.0 {
                [0.3, 0.6, 0.2, 1.0]
            } else {
                [0.35, 0.65, 0.25, 1.0]
            }
        }
        Biome::Mountains => {
            if height < 10.0 {
                [0.3, 0.5, 0.2, 1.0]
            } else if height < 40.0 {
                [0.45, 0.4, 0.35, 1.0]
            } else if height < 65.0 {
                [0.55, 0.5, 0.45, 1.0]
            } else {
                [0.9, 0.9, 0.95, 1.0]
            }
        }
        Biome::Desert => {
            if height < 2.0 {
                [0.85, 0.75, 0.5, 1.0]
            } else if height < 10.0 {
                [0.9, 0.8, 0.55, 1.0]
            } else {
                [0.95, 0.85, 0.6, 1.0]
            }
        }
        Biome::Forest => {
            if height < 2.0 {
                [0.3, 0.4, 0.2, 1.0]
            } else if height < 15.0 {
                [0.15, 0.4, 0.1, 1.0]
            } else {
                [0.2, 0.35, 0.15, 1.0]
            }
        }
        Biome::Ocean => {
            if height < -15.0 {
                [0.1, 0.15, 0.4, 1.0]
            } else if height < -5.0 {
                [0.15, 0.25, 0.5, 1.0]
            } else if height < 0.0 {
                [0.2, 0.35, 0.55, 1.0]
            } else {
                [0.7, 0.65, 0.5, 1.0]
            }
        }
        Biome::Tundra => {
            if height < 5.0 {
                [0.6, 0.65, 0.6, 1.0]
            } else if height < 15.0 {
                [0.7, 0.75, 0.7, 1.0]
            } else {
                [0.85, 0.88, 0.9, 1.0]
            }
        }
    }
}
