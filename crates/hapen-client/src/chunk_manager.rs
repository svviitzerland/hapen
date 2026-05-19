use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use std::collections::{HashMap, HashSet};
use hapen_common::{ChunkCoord, VIEW_DISTANCE};
use hapen_world::{MeshData, MeshOptions};
use crate::{ActiveBlueprint, WorldGen};
use crate::player::Player;

pub struct ChunkPlugin;

impl Plugin for ChunkPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ChunkRegistry::default())
            .add_systems(Update, (
                update_loaded_chunks,
                spawn_chunk_meshes,
            ).chain());
    }
}

#[derive(Resource, Default)]
struct ChunkRegistry {
    loaded: HashMap<ChunkCoord, Entity>,
    pending: Vec<(ChunkCoord, MeshData)>,
}

#[derive(Component)]
struct ChunkMarker(#[allow(dead_code)] ChunkCoord);

fn update_loaded_chunks(
    world_gen: Res<WorldGen>,
    blueprint: Option<Res<ActiveBlueprint>>,
    player_q: Query<&Transform, With<Player>>,
    mut registry: ResMut<ChunkRegistry>,
    mut commands: Commands,
) {
    let player_transform = match player_q.iter().next() {
        Some(t) => t,
        None => return,
    };

    let player_pos = player_transform.translation;
    let player_chunk = ChunkCoord::from_world_pos(player_pos.x, player_pos.z);

    let mut desired: HashSet<ChunkCoord> = HashSet::new();
    for dz in -VIEW_DISTANCE..=VIEW_DISTANCE {
        for dx in -VIEW_DISTANCE..=VIEW_DISTANCE {
            let coord = ChunkCoord::new(player_chunk.x + dx, player_chunk.z + dz);
            desired.insert(coord);
        }
    }

    let to_remove: Vec<ChunkCoord> = registry
        .loaded
        .keys()
        .filter(|c| !desired.contains(c))
        .copied()
        .collect();

    for coord in to_remove {
        if let Some(entity) = registry.loaded.remove(&coord) {
            commands.entity(entity).despawn_recursive();
        }
    }

    let to_generate: Vec<ChunkCoord> = desired
        .into_iter()
        .filter(|c| !registry.loaded.contains_key(c))
        .collect();

    let mesh_options = MeshOptions {
        custom_colors: blueprint.as_ref().map(|bp| bp.0.terrain.surface_colors.clone()),
        height_scale_override: blueprint.as_ref().map(|bp| bp.0.terrain.height_scale),
    };

    let batch_size = 4;
    for coord in to_generate.into_iter().take(batch_size) {
        let biome = world_gen.biome_map.get_biome(coord.x, coord.z);
        let heightmap = world_gen.terrain.generate_heightmap(coord.x, coord.z, biome);
        let mesh_data = MeshData::from_heightmap_with_options(
            &heightmap, coord.x, coord.z, biome, &mesh_options,
        );
        registry.pending.push((coord, mesh_data));
    }
}

fn spawn_chunk_meshes(
    mut registry: ResMut<ChunkRegistry>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let pending: Vec<_> = registry.pending.drain(..).collect();

    for (coord, mesh_data) in pending {
        if registry.loaded.contains_key(&coord) {
            continue;
        }

        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        );

        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, mesh_data.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, mesh_data.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, mesh_data.colors);
        mesh.insert_indices(Indices::U32(mesh_data.indices));

        let entity = commands
            .spawn((
                PbrBundle {
                    mesh: meshes.add(mesh),
                    material: materials.add(StandardMaterial {
                        base_color: Color::WHITE,
                        perceptual_roughness: 0.9,
                        metallic: 0.0,
                        ..default()
                    }),
                    ..default()
                },
                ChunkMarker(coord),
            ))
            .id();

        registry.loaded.insert(coord, entity);
    }
}
