use bevy::prelude::*;
use hapen_common::blueprint::ColorRGBA;
use hapen_common::ChunkCoord;
use noise::{NoiseFn, Perlin};
use crate::{ActiveBlueprint, WorldGen};
use crate::player::Player;
use std::collections::HashSet;

pub struct StructurePlugin;

impl Plugin for StructurePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(StructureState::default())
            .add_systems(Update, manage_structure_chunks);
    }
}

#[derive(Resource, Default)]
struct StructureState {
    spawned_chunks: HashSet<ChunkCoord>,
}

#[derive(Component)]
struct StructureChunk(ChunkCoord);

const STRUCTURE_DISTANCE: i32 = 5;

fn manage_structure_chunks(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut state: ResMut<StructureState>,
    blueprint: Option<Res<ActiveBlueprint>>,
    world_gen: Res<WorldGen>,
    player_q: Query<&Transform, With<Player>>,
    chunks: Query<(Entity, &StructureChunk)>,
) {
    let bp = match blueprint {
        Some(ref bp) if !bp.0.structures.is_empty() => bp,
        _ => return,
    };

    let player_pos = match player_q.iter().next() {
        Some(t) => t.translation,
        None => return,
    };

    let player_chunk = ChunkCoord::from_world_pos(player_pos.x, player_pos.z);
    let placement_noise = Perlin::new(99887);

    let mut desired: HashSet<ChunkCoord> = HashSet::new();
    for dz in -STRUCTURE_DISTANCE..=STRUCTURE_DISTANCE {
        for dx in -STRUCTURE_DISTANCE..=STRUCTURE_DISTANCE {
            desired.insert(ChunkCoord::new(player_chunk.x + dx, player_chunk.z + dz));
        }
    }

    for (entity, marker) in chunks.iter() {
        if !desired.contains(&marker.0) {
            commands.entity(entity).despawn_recursive();
            state.spawned_chunks.remove(&marker.0);
        }
    }

    for coord in desired {
        if state.spawned_chunks.contains(&coord) {
            continue;
        }

        let biome = world_gen.biome_map.get_biome(coord.x, coord.z);
        let (origin_x, origin_z) = coord.world_origin();

        let mut children = Vec::new();

        for struct_def in &bp.0.structures {
            let n = placement_noise.get([
                coord.x as f64 * 0.5 + struct_def.name.len() as f64,
                coord.z as f64 * 0.5,
            ]);

            if n < 1.0 - (struct_def.spawn.density as f64 * 2.0).min(1.0) {
                continue;
            }

            let hash = ((coord.x as u64).wrapping_mul(48611))
                ^ ((coord.z as u64).wrapping_mul(37397));
            let lx = ((hash % 1000) as f32 / 1000.0) * hapen_common::CHUNK_SIZE;
            let lz = (((hash >> 12) % 1000) as f32 / 1000.0) * hapen_common::CHUNK_SIZE;
            let wx = origin_x + lx;
            let wz = origin_z + lz;
            let ground_y = world_gen.terrain.sample_height(wx, wz, biome);

            let [sx, sy, sz] = struct_def.size;
            let color = struct_def.color.unwrap_or([0.55, 0.5, 0.45, 1.0]);

            let body = commands.spawn(PbrBundle {
                mesh: meshes.add(Cuboid::new(sx, sy, sz)),
                material: materials.add(StandardMaterial {
                    base_color: Color::srgb(color[0], color[1], color[2]),
                    perceptual_roughness: 0.95,
                    ..default()
                }),
                transform: Transform::from_xyz(wx, ground_y + sy * 0.5, wz),
                ..default()
            }).id();

            let roof_color = darken(&color, 0.7);
            let roof = commands.spawn(PbrBundle {
                mesh: meshes.add(Cuboid::new(sx + 0.6, sy * 0.2, sz + 0.6)),
                material: materials.add(StandardMaterial {
                    base_color: Color::srgb(roof_color[0], roof_color[1], roof_color[2]),
                    perceptual_roughness: 0.9,
                    ..default()
                }),
                transform: Transform::from_xyz(wx, ground_y + sy + sy * 0.1, wz),
                ..default()
            }).id();

            children.push(body);
            children.push(roof);
        }

        if !children.is_empty() {
            let parent = commands.spawn((
                TransformBundle::from_transform(Transform::IDENTITY),
                VisibilityBundle::default(),
                StructureChunk(coord),
            )).id();
            commands.entity(parent).push_children(&children);
        }

        state.spawned_chunks.insert(coord);
    }
}

fn darken(c: &ColorRGBA, factor: f32) -> ColorRGBA {
    [c[0] * factor, c[1] * factor, c[2] * factor, c[3]]
}
