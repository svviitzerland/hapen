use bevy::prelude::*;
use bevy::gltf::Gltf;
use hapen::protocol::{EntityData, StructureData};
use hapen::ChunkCoord;
use std::collections::HashMap;
use crate::WorldGen;
use crate::player::Player;
use crate::procedural_anim::{NpcAnimState, AnimKind};

pub struct WorldRendererPlugin;

impl Plugin for WorldRendererPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<WorldEvent>()
            .insert_resource(EntityRegistry::default())
            .insert_resource(StructureRegistry::default())
            .add_systems(Startup, (init_meshes, load_character_model))
            .add_systems(Update, (
                track_character_model,
                process_world_events,
                upgrade_cuboid_npcs,
                interpolate_entities,
                face_player_when_talking,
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
    marker: Handle<Mesh>,
}

#[derive(Resource)]
pub struct CharacterModel {
    gltf_handle: Handle<Gltf>,
    pub scene: Option<Handle<Scene>>,
    pub clips: HashMap<String, Handle<AnimationClip>>,
    pub ready: bool,
}

#[derive(Component)]
pub struct NpcMarker {
    pub server_id: u64,
    pub name: String,
}

#[derive(Component)]
struct ServerEntity(u64);

#[derive(Component)]
struct CuboidNpc(Entity);

#[derive(Component)]
pub struct MoveTarget {
    pub target: Vec3,
    pub speed: f32,
}

#[derive(Resource)]
pub struct NearbyNpc {
    pub entity: Entity,
    pub server_id: u64,
    pub name: String,
}

#[derive(Resource)]
pub struct NpcTalking(pub Option<u64>);

const INTERACT_RANGE: f32 = 5.0;
const MOVE_SPEED: f32 = 3.0;
const NPC_SCALE: f32 = 0.7;

fn init_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(SharedMeshes {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        marker: meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap()),
    });
    commands.insert_resource(NpcTalking(None));
}

fn load_character_model(mut commands: Commands, asset_server: Res<AssetServer>) {
    let handle = asset_server.load("models/character.glb");
    commands.insert_resource(CharacterModel {
        gltf_handle: handle,
        scene: None,
        clips: HashMap::new(),
        ready: false,
    });
}

fn track_character_model(
    mut model: ResMut<CharacterModel>,
    gltf_assets: Res<Assets<Gltf>>,
) {
    if model.ready { return; }
    let gltf = match gltf_assets.get(&model.gltf_handle) {
        Some(g) => g,
        None => return,
    };

    model.scene = gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned());
    for (name, handle) in &gltf.named_animations {
        model.clips.insert(name.to_string(), handle.clone());
    }
    model.ready = true;
    println!("[Client] Character model loaded — {} clip(s)", model.clips.len());
}

fn upgrade_cuboid_npcs(
    mut commands: Commands,
    char_model: Res<CharacterModel>,
    cuboid_q: Query<(Entity, &CuboidNpc)>,
) {
    let scene = match &char_model.scene {
        Some(s) => s,
        None => return,
    };

    for (parent, cuboid) in cuboid_q.iter() {
        commands.entity(cuboid.0).despawn_recursive();

        let model = commands.spawn(SceneBundle {
            scene: scene.clone(),
            transform: Transform::from_scale(Vec3::splat(NPC_SCALE)),
            ..default()
        }).id();

        commands.entity(parent).add_child(model);
        commands.entity(parent).remove::<CuboidNpc>();
    }
}

fn process_world_events(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    shared: Res<SharedMeshes>,
    char_model: Res<CharacterModel>,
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
                let e = spawn_entity(&mut commands, &mut materials, &shared, &char_model, data, ground_y);
                entities.map.insert(data.id, e);
            }

            WorldEvent::MoveEntity(id, x, _y, z) => {
                if let Some(&bevy_entity) = entities.map.get(id) {
                    let ground_y = sample_ground(&world_gen, *x, *z);
                    if let Ok(mut target) = target_q.get_mut(bevy_entity) {
                        target.target = Vec3::new(*x, ground_y, *z);
                    }
                } else {
                    println!("[Client] MoveEntity {id} — entity not found in registry");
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

fn face_player_when_talking(
    time: Res<Time>,
    talking: Res<NpcTalking>,
    player_q: Query<&Transform, With<Player>>,
    mut npc_q: Query<(&mut Transform, &NpcMarker), Without<Player>>,
) {
    let npc_id = match talking.0 {
        Some(id) => id,
        None => return,
    };

    let player_pos = match player_q.iter().next() {
        Some(t) => t.translation,
        None => return,
    };

    let dt = time.delta_seconds();

    for (mut transform, marker) in npc_q.iter_mut() {
        if marker.server_id != npc_id { continue; }

        let dir = player_pos - transform.translation;
        let forward = Vec3::new(dir.x, 0.0, dir.z);
        if forward.length_squared() < 0.01 { return; }

        let target_rot = Transform::default().looking_at(-forward, Vec3::Y).rotation;
        transform.rotation = transform.rotation.slerp(target_rot, 5.0 * dt);
    }
}

fn spawn_entity(
    commands: &mut Commands,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    meshes: &SharedMeshes,
    char_model: &CharacterModel,
    data: &EntityData,
    ground_y: f32,
) -> Entity {
    let pos = Vec3::new(data.x, ground_y, data.z);

    let marker_entity = commands.spawn(PbrBundle {
        mesh: meshes.marker.clone(),
        material: materials.add(StandardMaterial {
            base_color: c4(&data.marker_color),
            emissive: LinearRgba::new(
                data.marker_color[0], data.marker_color[1], data.marker_color[2], 1.0,
            ),
            ..default()
        }),
        transform: Transform::from_xyz(0.0, 2.2, 0.0).with_scale(Vec3::splat(0.12)),
        ..default()
    }).id();

    let parent = commands.spawn((
        TransformBundle::from_transform(Transform::from_xyz(data.x, ground_y, data.z)),
        VisibilityBundle::default(),
        ServerEntity(data.id),
        NpcMarker { server_id: data.id, name: data.name.clone() },
        MoveTarget { target: pos, speed: MOVE_SPEED },
        NpcAnimState {
            anim_entity: None,
            current: AnimKind::Idle,
            node_indices: HashMap::new(),
            head_bone: None,
            neck_bone: None,
            head_rest: Quat::IDENTITY,
            neck_rest: Quat::IDENTITY,
            bones_found: false,
        },
    )).id();

    if let Some(scene) = &char_model.scene {
        let model = commands.spawn((
            SceneBundle {
                scene: scene.clone(),
                transform: Transform::from_scale(Vec3::splat(NPC_SCALE)),
                ..default()
            },
        )).id();
        commands.entity(parent).push_children(&[model, marker_entity]);
    } else {
        let body = spawn_cuboid_npc(commands, materials, meshes, data);
        commands.entity(parent).insert(CuboidNpc(body));
        commands.entity(parent).push_children(&[body, marker_entity]);
    }

    parent
}

fn spawn_cuboid_npc(
    commands: &mut Commands,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    meshes: &SharedMeshes,
    data: &EntityData,
) -> Entity {
    let bh = data.body_height;
    let bw = data.body_width;

    let body = commands.spawn(PbrBundle {
        mesh: meshes.cube.clone(),
        material: materials.add(StandardMaterial {
            base_color: c4(&data.shirt_color),
            perceptual_roughness: 0.6,
            ..default()
        }),
        transform: Transform::from_xyz(0.0, bh * 0.5, 0.0)
            .with_scale(Vec3::new(bw * 0.5, bh, bw * 0.3)),
        ..default()
    }).id();

    body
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
