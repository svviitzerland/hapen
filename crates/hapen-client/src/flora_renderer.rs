use bevy::prelude::*;
use hapen_common::blueprint::FloraDef;
use hapen_common::ChunkCoord;
use noise::{NoiseFn, Perlin};
use crate::{ActiveBlueprint, WorldGen};
use crate::player::Player;
use std::collections::HashSet;

pub struct FloraPlugin;

impl Plugin for FloraPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(FloraState::default())
            .add_systems(Startup, init_flora_meshes)
            .add_systems(Update, manage_flora_chunks);
    }
}

#[derive(Resource, Default)]
struct FloraState {
    spawned_chunks: HashSet<ChunkCoord>,
}

#[derive(Resource)]
struct FloraHandles {
    trunk_mesh: Handle<Mesh>,
    canopy_round: Handle<Mesh>,
    canopy_cone: Handle<Mesh>,
    grass_mesh: Handle<Mesh>,
    flower_mesh: Handle<Mesh>,
}

#[derive(Component)]
struct FloraChunk(ChunkCoord);

const FLORA_DISTANCE: i32 = 5;

fn init_flora_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(FloraHandles {
        trunk_mesh: meshes.add(Cylinder::new(0.15, 1.0)),
        canopy_round: meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap()),
        canopy_cone: meshes.add(Cone { radius: 1.0, height: 2.0 }),
        grass_mesh: meshes.add(Cuboid::new(0.08, 0.5, 0.08)),
        flower_mesh: meshes.add(Sphere::new(0.1).mesh().ico(1).unwrap()),
    });
}

fn manage_flora_chunks(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut state: ResMut<FloraState>,
    handles: Res<FloraHandles>,
    blueprint: Option<Res<ActiveBlueprint>>,
    world_gen: Res<WorldGen>,
    player_q: Query<&Transform, With<Player>>,
    flora_chunks: Query<(Entity, &FloraChunk)>,
) {
    let bp = match blueprint {
        Some(ref bp) if !bp.0.flora.is_empty() => bp,
        _ => return,
    };

    let player_pos = match player_q.iter().next() {
        Some(t) => t.translation,
        None => return,
    };

    let player_chunk = ChunkCoord::from_world_pos(player_pos.x, player_pos.z);

    let mut desired: HashSet<ChunkCoord> = HashSet::new();
    for dz in -FLORA_DISTANCE..=FLORA_DISTANCE {
        for dx in -FLORA_DISTANCE..=FLORA_DISTANCE {
            desired.insert(ChunkCoord::new(player_chunk.x + dx, player_chunk.z + dz));
        }
    }

    for (entity, marker) in flora_chunks.iter() {
        if !desired.contains(&marker.0) {
            commands.entity(entity).despawn_recursive();
            state.spawned_chunks.remove(&marker.0);
        }
    }

    let placement_noise = Perlin::new(12345);

    for coord in desired {
        if state.spawned_chunks.contains(&coord) {
            continue;
        }

        let biome = world_gen.biome_map.get_biome(coord.x, coord.z);
        let (origin_x, origin_z) = coord.world_origin();

        let parent = commands.spawn((
            TransformBundle::from_transform(Transform::IDENTITY),
            VisibilityBundle::default(),
            FloraChunk(coord),
        )).id();

        for flora_def in &bp.0.flora {
            let count = (flora_def.spawn.density * 4.0) as u32;

            for i in 0..count {
                let hash = ((coord.x as u64).wrapping_mul(73856093))
                    ^ ((coord.z as u64).wrapping_mul(19349663))
                    ^ (i as u64 * 83492791);

                let lx = ((hash % 1000) as f32 / 1000.0) * hapen_common::CHUNK_SIZE;
                let lz = (((hash >> 10) % 1000) as f32 / 1000.0) * hapen_common::CHUNK_SIZE;
                let wx = origin_x + lx;
                let wz = origin_z + lz;

                let noise_val = placement_noise.get([wx as f64 * 0.1, wz as f64 * 0.1]);
                if noise_val < -0.3 {
                    continue;
                }

                let ground_y = world_gen.terrain.sample_height(wx, wz, biome);
                let scale_var = 0.7 + ((hash % 100) as f32 / 100.0) * 0.6;

                match flora_def.kind.as_str() {
                    "tree" => spawn_tree(&mut commands, parent, &handles, &mut materials, flora_def, wx, ground_y, wz, scale_var),
                    "grass" => spawn_grass(&mut commands, parent, &handles, &mut materials, flora_def, wx, ground_y, wz, scale_var),
                    "flower" => spawn_flower(&mut commands, parent, &handles, &mut materials, flora_def, wx, ground_y, wz, scale_var),
                    _ => spawn_tree(&mut commands, parent, &handles, &mut materials, flora_def, wx, ground_y, wz, scale_var),
                }
            }
        }

        state.spawned_chunks.insert(coord);
    }
}

fn spawn_tree(
    commands: &mut Commands, parent: Entity, handles: &FloraHandles,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    def: &FloraDef, x: f32, ground_y: f32, z: f32, scale_var: f32,
) {
    let trunk_h = def.shape.height * 0.5 * scale_var;
    let crown_r = def.shape.radius * scale_var;

    let trunk = commands.spawn(PbrBundle {
        mesh: handles.trunk_mesh.clone(),
        material: materials.add(StandardMaterial {
            base_color: rgba_to_color(&def.colors.trunk),
            perceptual_roughness: def.colors.trunk_roughness,
            ..default()
        }),
        transform: Transform::from_xyz(x, ground_y + trunk_h * 0.5, z)
            .with_scale(Vec3::new(scale_var, trunk_h, scale_var)),
        ..default()
    }).id();

    let canopy_mesh = if def.shape.form.contains("cone") {
        handles.canopy_cone.clone()
    } else {
        handles.canopy_round.clone()
    };

    let canopy = commands.spawn(PbrBundle {
        mesh: canopy_mesh,
        material: materials.add(StandardMaterial {
            base_color: rgba_to_color(&def.colors.leaves),
            perceptual_roughness: def.colors.leaves_roughness,
            ..default()
        }),
        transform: Transform::from_xyz(x, ground_y + trunk_h + crown_r * 0.6, z)
            .with_scale(Vec3::splat(crown_r)),
        ..default()
    }).id();

    commands.entity(parent).push_children(&[trunk, canopy]);
}

fn spawn_grass(
    commands: &mut Commands, parent: Entity, handles: &FloraHandles,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    def: &FloraDef, x: f32, ground_y: f32, z: f32, scale_var: f32,
) {
    let h = def.shape.height * scale_var;

    let blade = commands.spawn(PbrBundle {
        mesh: handles.grass_mesh.clone(),
        material: materials.add(StandardMaterial {
            base_color: rgba_to_color(&def.colors.leaves),
            perceptual_roughness: def.colors.leaves_roughness,
            ..default()
        }),
        transform: Transform::from_xyz(x, ground_y + h * 0.5, z)
            .with_scale(Vec3::new(scale_var, h, scale_var)),
        ..default()
    }).id();

    commands.entity(parent).push_children(&[blade]);
}

fn spawn_flower(
    commands: &mut Commands, parent: Entity, handles: &FloraHandles,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    def: &FloraDef, x: f32, ground_y: f32, z: f32, scale_var: f32,
) {
    let h = def.shape.height * scale_var;

    let stem = commands.spawn(PbrBundle {
        mesh: handles.grass_mesh.clone(),
        material: materials.add(StandardMaterial {
            base_color: rgba_to_color(&def.colors.leaves),
            perceptual_roughness: def.colors.leaves_roughness,
            ..default()
        }),
        transform: Transform::from_xyz(x, ground_y + h * 0.5, z)
            .with_scale(Vec3::new(0.5, h, 0.5)),
        ..default()
    }).id();

    let bloom = commands.spawn(PbrBundle {
        mesh: handles.flower_mesh.clone(),
        material: materials.add(StandardMaterial {
            base_color: rgba_to_color(&def.colors.flower),
            perceptual_roughness: def.colors.flower_roughness,
            ..default()
        }),
        transform: Transform::from_xyz(x, ground_y + h + 0.05, z)
            .with_scale(Vec3::splat(def.shape.radius * scale_var * 2.0)),
        ..default()
    }).id();

    commands.entity(parent).push_children(&[stem, bloom]);
}

fn rgba_to_color(c: &[f32; 4]) -> Color {
    Color::srgb(c[0], c[1], c[2])
}
