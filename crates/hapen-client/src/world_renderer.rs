use bevy::prelude::*;
use hapen::protocol::{EntityData, StructureData};
use hapen::ChunkCoord;
use std::collections::HashMap;
use crate::WorldGen;
use crate::player::Player;

pub struct WorldRendererPlugin;

impl Plugin for WorldRendererPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<WorldEvent>()
            .insert_resource(EntityRegistry::default())
            .insert_resource(StructureRegistry::default())
            .add_systems(Startup, init_meshes)
            .add_systems(Update, (
                process_world_events,
                interpolate_entities,
                animate_walking,
                detect_nearby_npc,
            ).chain());
    }
}

#[derive(Event)]
pub enum WorldEvent {
    SpawnEntity(EntityData),
    MoveEntity(u64, f32, f32, f32),
    DespawnEntity(u64),
    SpawnStructure(StructureData),
    DespawnStructure(u64),
}

#[derive(Resource, Default)]
struct EntityRegistry {
    map: HashMap<u64, Entity>,
}

#[derive(Resource, Default)]
struct StructureRegistry {
    map: HashMap<u64, Entity>,
}

#[derive(Resource)]
struct SharedMeshes {
    cube: Handle<Mesh>,
    head: Handle<Mesh>,
    marker: Handle<Mesh>,
}

#[derive(Component)]
pub struct NpcMarker {
    pub server_id: u64,
    pub name: String,
}

#[derive(Component)]
struct ServerEntity(u64);

#[derive(Component)]
struct MoveTarget {
    target: Vec3,
    speed: f32,
}

#[derive(Component)]
struct WalkAnim {
    phase: f32,
    left_leg_pivot: Entity,
    right_leg_pivot: Entity,
    left_arm_pivot: Entity,
    right_arm_pivot: Entity,
}

#[derive(Resource)]
pub struct NearbyNpc {
    pub entity: Entity,
    pub server_id: u64,
    pub name: String,
}

const INTERACT_RANGE: f32 = 5.0;
const MOVE_SPEED: f32 = 3.0;
const WALK_FREQ: f32 = 7.0;
const LEG_SWING_ANGLE: f32 = 0.7;
const ARM_SWING_ANGLE: f32 = 0.5;

fn init_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(SharedMeshes {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        head: meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap()),
        marker: meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap()),
    });
}

fn process_world_events(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    shared: Res<SharedMeshes>,
    mut events: EventReader<WorldEvent>,
    mut entities: ResMut<EntityRegistry>,
    mut structures: ResMut<StructureRegistry>,
    world_gen: Option<Res<WorldGen>>,
    mut target_q: Query<&mut MoveTarget>,
) {
    for event in events.read() {
        match event {
            WorldEvent::SpawnEntity(data) => {
                if entities.map.contains_key(&data.id) { continue; }
                let ground_y = sample_ground(&world_gen, data.x, data.z);
                let e = spawn_entity(&mut commands, &mut materials, &shared, data, ground_y);
                entities.map.insert(data.id, e);
            }

            WorldEvent::MoveEntity(id, x, _y, z) => {
                if let Some(&bevy_entity) = entities.map.get(id) {
                    let ground_y = sample_ground(&world_gen, *x, *z);
                    if let Ok(mut target) = target_q.get_mut(bevy_entity) {
                        target.target = Vec3::new(*x, ground_y, *z);
                    }
                }
            }

            WorldEvent::DespawnEntity(id) => {
                if let Some(bevy_entity) = entities.map.remove(id) {
                    commands.entity(bevy_entity).despawn_recursive();
                }
            }

            WorldEvent::SpawnStructure(data) => {
                if structures.map.contains_key(&data.id) { continue; }
                let ground_y = sample_ground(&world_gen, data.x, data.z);
                let e = spawn_structure(&mut commands, &mut materials, &shared, data, ground_y);
                structures.map.insert(data.id, e);
            }

            WorldEvent::DespawnStructure(id) => {
                if let Some(bevy_entity) = structures.map.remove(id) {
                    commands.entity(bevy_entity).despawn_recursive();
                }
            }
        }
    }
}

fn interpolate_entities(
    time: Res<Time>,
    mut query: Query<(&mut Transform, &MoveTarget)>,
) {
    let dt = time.delta_seconds();
    for (mut transform, target) in query.iter_mut() {
        let diff = target.target - transform.translation;
        let dist = diff.length();

        if dist < 0.05 {
            transform.translation = target.target;
            continue;
        }

        let step = target.speed * dt;
        if step >= dist {
            transform.translation = target.target;
        } else {
            transform.translation += diff.normalize() * step;
        }

        let forward = Vec3::new(diff.x, 0.0, diff.z);
        if forward.length_squared() > 0.01 {
            let target_rot = Transform::default().looking_at(-forward, Vec3::Y).rotation;
            transform.rotation = transform.rotation.slerp(target_rot, 5.0 * dt);
        }
    }
}

fn animate_walking(
    time: Res<Time>,
    mut npc_q: Query<(&Transform, &MoveTarget, &mut WalkAnim)>,
    mut pivot_q: Query<&mut Transform, Without<MoveTarget>>,
) {
    let dt = time.delta_seconds();
    for (transform, target, mut anim) in npc_q.iter_mut() {
        let dist = (target.target - transform.translation).length();
        let walking = dist > 0.15;

        if walking {
            anim.phase += WALK_FREQ * dt;
        } else {
            anim.phase *= (1.0 - 6.0 * dt).max(0.0);
        }

        let swing = anim.phase.sin();

        let leg_angle = swing * LEG_SWING_ANGLE;
        if let Ok(mut t) = pivot_q.get_mut(anim.left_leg_pivot) {
            t.rotation = Quat::from_rotation_x(leg_angle);
        }
        if let Ok(mut t) = pivot_q.get_mut(anim.right_leg_pivot) {
            t.rotation = Quat::from_rotation_x(-leg_angle);
        }

        let arm_angle = swing * ARM_SWING_ANGLE;
        if let Ok(mut t) = pivot_q.get_mut(anim.left_arm_pivot) {
            t.rotation = Quat::from_rotation_x(-arm_angle);
        }
        if let Ok(mut t) = pivot_q.get_mut(anim.right_arm_pivot) {
            t.rotation = Quat::from_rotation_x(arm_angle);
        }
    }
}

fn spawn_entity(
    commands: &mut Commands,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    meshes: &SharedMeshes,
    data: &EntityData,
    ground_y: f32,
) -> Entity {
    let bh = data.body_height;
    let bw = data.body_width;

    let leg_h = bh * 0.38;
    let torso_h = bh * 0.35;
    let hip_y = leg_h;
    let torso_y = hip_y + torso_h * 0.5;
    let shoulder_y = hip_y + torso_h;
    let head_y = shoulder_y + 0.2;
    let arm_h = torso_h * 0.9;
    let arm_w = bw * 0.15;
    let leg_w = bw * 0.18;
    let leg_gap = bw * 0.14;
    let arm_gap = bw * 0.35;

    let shirt_mat = materials.add(StandardMaterial {
        base_color: c4(&data.shirt_color),
        perceptual_roughness: 0.6,
        ..default()
    });
    let pants_mat = materials.add(StandardMaterial {
        base_color: c4(&data.pants_color),
        perceptual_roughness: 0.6,
        ..default()
    });
    let skin_mat = materials.add(StandardMaterial {
        base_color: c4(&data.skin_color),
        perceptual_roughness: 0.4,
        ..default()
    });

    let torso = commands.spawn(PbrBundle {
        mesh: meshes.cube.clone(),
        material: shirt_mat.clone(),
        transform: Transform::from_xyz(0.0, torso_y, 0.0)
            .with_scale(Vec3::new(bw * 0.5, torso_h, bw * 0.3)),
        ..default()
    }).id();

    let left_leg_mesh = commands.spawn(PbrBundle {
        mesh: meshes.cube.clone(),
        material: pants_mat.clone(),
        transform: Transform::from_xyz(0.0, -leg_h * 0.5, 0.0)
            .with_scale(Vec3::new(leg_w, leg_h, leg_w)),
        ..default()
    }).id();

    let left_leg_pivot = commands.spawn((
        TransformBundle::from_transform(Transform::from_xyz(-leg_gap, hip_y, 0.0)),
        VisibilityBundle::default(),
    )).id();
    commands.entity(left_leg_pivot).push_children(&[left_leg_mesh]);

    let right_leg_mesh = commands.spawn(PbrBundle {
        mesh: meshes.cube.clone(),
        material: pants_mat,
        transform: Transform::from_xyz(0.0, -leg_h * 0.5, 0.0)
            .with_scale(Vec3::new(leg_w, leg_h, leg_w)),
        ..default()
    }).id();

    let right_leg_pivot = commands.spawn((
        TransformBundle::from_transform(Transform::from_xyz(leg_gap, hip_y, 0.0)),
        VisibilityBundle::default(),
    )).id();
    commands.entity(right_leg_pivot).push_children(&[right_leg_mesh]);

    let left_arm_mesh = commands.spawn(PbrBundle {
        mesh: meshes.cube.clone(),
        material: shirt_mat.clone(),
        transform: Transform::from_xyz(0.0, -arm_h * 0.5, 0.0)
            .with_scale(Vec3::new(arm_w, arm_h, arm_w)),
        ..default()
    }).id();

    let left_arm_pivot = commands.spawn((
        TransformBundle::from_transform(Transform::from_xyz(-arm_gap, shoulder_y, 0.0)),
        VisibilityBundle::default(),
    )).id();
    commands.entity(left_arm_pivot).push_children(&[left_arm_mesh]);

    let right_arm_mesh = commands.spawn(PbrBundle {
        mesh: meshes.cube.clone(),
        material: shirt_mat,
        transform: Transform::from_xyz(0.0, -arm_h * 0.5, 0.0)
            .with_scale(Vec3::new(arm_w, arm_h, arm_w)),
        ..default()
    }).id();

    let right_arm_pivot = commands.spawn((
        TransformBundle::from_transform(Transform::from_xyz(arm_gap, shoulder_y, 0.0)),
        VisibilityBundle::default(),
    )).id();
    commands.entity(right_arm_pivot).push_children(&[right_arm_mesh]);

    let head = commands.spawn(PbrBundle {
        mesh: meshes.head.clone(),
        material: skin_mat,
        transform: Transform::from_xyz(0.0, head_y, 0.0)
            .with_scale(Vec3::splat(data.head_size)),
        ..default()
    }).id();

    let marker_entity = commands.spawn(PbrBundle {
        mesh: meshes.marker.clone(),
        material: materials.add(StandardMaterial {
            base_color: c4(&data.marker_color),
            emissive: LinearRgba::new(
                data.marker_color[0], data.marker_color[1], data.marker_color[2], 1.0,
            ),
            ..default()
        }),
        transform: Transform::from_xyz(0.0, head_y + 0.5, 0.0)
            .with_scale(Vec3::splat(0.12)),
        ..default()
    }).id();

    let pos = Vec3::new(data.x, ground_y, data.z);
    let parent = commands.spawn((
        TransformBundle::from_transform(Transform::from_xyz(data.x, ground_y, data.z)),
        VisibilityBundle::default(),
        ServerEntity(data.id),
        NpcMarker { server_id: data.id, name: data.name.clone() },
        MoveTarget { target: pos, speed: MOVE_SPEED },
        WalkAnim {
            phase: 0.0,
            left_leg_pivot,
            right_leg_pivot,
            left_arm_pivot,
            right_arm_pivot,
        },
    )).id();

    commands.entity(parent).push_children(&[
        torso, left_leg_pivot, right_leg_pivot,
        left_arm_pivot, right_arm_pivot,
        head, marker_entity,
    ]);

    parent
}

fn spawn_structure(
    commands: &mut Commands,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    meshes: &SharedMeshes,
    data: &StructureData,
    ground_y: f32,
) -> Entity {
    let [sx, sy, sz] = data.size;

    let body = commands.spawn(PbrBundle {
        mesh: meshes.cube.clone(),
        material: materials.add(StandardMaterial {
            base_color: c4(&data.color),
            perceptual_roughness: 0.7,
            ..default()
        }),
        transform: Transform::from_xyz(0.0, sy * 0.5, 0.0)
            .with_scale(Vec3::new(sx, sy, sz)),
        ..default()
    }).id();

    let roof = commands.spawn(PbrBundle {
        mesh: meshes.cube.clone(),
        material: materials.add(StandardMaterial {
            base_color: c4(&data.roof_color),
            perceptual_roughness: 0.6,
            ..default()
        }),
        transform: Transform::from_xyz(0.0, sy + sy * 0.1, 0.0)
            .with_scale(Vec3::new(sx + 0.6, sy * 0.2, sz + 0.6)),
        ..default()
    }).id();

    let parent = commands.spawn((
        TransformBundle::from_transform(Transform::from_xyz(data.x, ground_y, data.z)),
        VisibilityBundle::default(),
        ServerEntity(data.id),
    )).id();

    commands.entity(parent).push_children(&[body, roof]);
    parent
}

fn detect_nearby_npc(
    mut commands: Commands,
    player_q: Query<&Transform, With<Player>>,
    npc_q: Query<(Entity, &GlobalTransform, &NpcMarker)>,
    chat_active: Res<crate::network::ChatInputActive>,
) {
    if chat_active.0 { return; }

    let player_pos = match player_q.iter().next() {
        Some(t) => t.translation,
        None => {
            commands.remove_resource::<NearbyNpc>();
            return;
        }
    };

    let mut closest: Option<(Entity, u64, String, f32)> = None;
    for (entity, global, npc) in npc_q.iter() {
        let dist = player_pos.distance(global.translation());
        if dist < INTERACT_RANGE {
            if closest.is_none() || dist < closest.as_ref().unwrap().3 {
                closest = Some((entity, npc.server_id, npc.name.clone(), dist));
            }
        }
    }

    match closest {
        Some((entity, server_id, name, _)) => {
            commands.insert_resource(NearbyNpc { entity, server_id, name });
        }
        None => {
            commands.remove_resource::<NearbyNpc>();
        }
    }
}

fn sample_ground(world_gen: &Option<Res<WorldGen>>, x: f32, z: f32) -> f32 {
    match world_gen {
        Some(wg) => {
            let coord = ChunkCoord::from_world_pos(x, z);
            let biome = wg.biome_map.get_biome(coord.x, coord.z);
            wg.terrain.sample_height(x, z, biome)
        }
        None => 0.0,
    }
}

fn c4(c: &[f32; 4]) -> Color {
    Color::srgb(c[0], c[1], c[2])
}
