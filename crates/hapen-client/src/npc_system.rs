use bevy::prelude::*;
use hapen_common::blueprint::{DialogueNode, DialogueOption, EntityDef};
use hapen_common::ChunkCoord;
use crate::{ActiveBlueprint, WorldGen};
use crate::player::Player;
use std::collections::HashMap;

pub struct NpcPlugin;

impl Plugin for NpcPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(NpcState::default())
            .insert_resource(DialogueState::default())
            .add_systems(Startup, init_npc_meshes)
            .add_systems(Update, (
                manage_npcs,
                detect_nearby_npc,
                handle_interaction_input,
                advance_dialogue,
            ).chain());
    }
}

#[derive(Component)]
pub struct NpcMarker {
    pub entity_name: String,
    pub dialogues: Vec<DialogueNode>,
}

#[derive(Resource, Default)]
struct NpcState {
    spawned: HashMap<String, Entity>,
}

#[derive(Resource)]
struct NpcMeshes {
    body: Handle<Mesh>,
    head: Handle<Mesh>,
    marker: Handle<Mesh>,
}

#[derive(Resource)]
pub struct DialogueState {
    pub near_npc: Option<Entity>,
    pub active: bool,
    pub current_text: String,
    pub options: Vec<DialogueOption>,
    pub current_node_id: String,
    pub line_index: usize,
    current_dialogues: Vec<DialogueNode>,
}

impl Default for DialogueState {
    fn default() -> Self {
        Self {
            near_npc: None,
            active: false,
            current_text: String::new(),
            options: vec![],
            current_node_id: String::new(),
            line_index: 0,
            current_dialogues: vec![],
        }
    }
}

const NPC_RENDER_DISTANCE: f32 = 256.0;
const INTERACT_RANGE: f32 = 5.0;

fn init_npc_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(NpcMeshes {
        body: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        head: meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap()),
        marker: meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap()),
    });
}

fn manage_npcs(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut state: ResMut<NpcState>,
    npc_meshes: Res<NpcMeshes>,
    blueprint: Option<Res<ActiveBlueprint>>,
    world_gen: Res<WorldGen>,
    player_q: Query<&Transform, With<Player>>,
) {
    let bp = match blueprint {
        Some(ref bp) => bp,
        None => return,
    };

    let player_pos = match player_q.iter().next() {
        Some(t) => t.translation,
        None => return,
    };

    let mut desired_keys: Vec<String> = Vec::new();

    for entity_def in bp.0.entities.iter().filter(|e| e.kind == "humanoid") {
        for (i, loc) in entity_def.locations.iter().enumerate() {
            let key = format!("{}_{}", entity_def.name, i);
            let dx = player_pos.x - loc.x;
            let dz = player_pos.z - loc.z;
            let dist = (dx * dx + dz * dz).sqrt();

            if dist < NPC_RENDER_DISTANCE {
                desired_keys.push(key.clone());

                if !state.spawned.contains_key(&key) {
                    let parent = spawn_npc(&mut commands, &mut materials, &npc_meshes, &world_gen, entity_def, loc.x, loc.z);
                    state.spawned.insert(key, parent);
                }
            }
        }
    }

    state.spawned.retain(|key, entity| {
        if !desired_keys.contains(key) {
            commands.entity(*entity).despawn_recursive();
            false
        } else {
            true
        }
    });
}

fn spawn_npc(
    commands: &mut Commands,
    materials: &mut ResMut<Assets<StandardMaterial>>,
    meshes: &NpcMeshes,
    world_gen: &WorldGen,
    def: &EntityDef,
    wx: f32,
    wz: f32,
) -> Entity {
    let coord = ChunkCoord::from_world_pos(wx, wz);
    let biome = world_gen.biome_map.get_biome(coord.x, coord.z);
    let ground_y = world_gen.terrain.sample_height(wx, wz, biome);

    let skin_color = def.skin.color;
    let skin_roughness = def.skin.roughness;
    let shirt_color = def.clothing.first().map(|c| c.color_primary).unwrap_or(skin_color);
    let shirt_roughness = def.clothing.first().map(|c| c.roughness).unwrap_or(skin_roughness);
    let pants_color = def.clothing.get(1).map(|c| c.color_primary).unwrap_or(skin_color);
    let pants_roughness = def.clothing.get(1).map(|c| c.roughness).unwrap_or(skin_roughness);

    let body_h = def.body.height * 0.7;
    let body_w = def.body.shoulder_width;

    let torso = commands.spawn(PbrBundle {
        mesh: meshes.body.clone(),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(shirt_color[0], shirt_color[1], shirt_color[2]),
            perceptual_roughness: shirt_roughness,
            ..default()
        }),
        transform: Transform::from_xyz(wx, ground_y + body_h * 0.55, wz)
            .with_scale(Vec3::new(body_w * 0.6, body_h * 0.5, body_w * 0.35)),
        ..default()
    }).id();

    let legs = commands.spawn(PbrBundle {
        mesh: meshes.body.clone(),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(pants_color[0], pants_color[1], pants_color[2]),
            perceptual_roughness: pants_roughness,
            ..default()
        }),
        transform: Transform::from_xyz(wx, ground_y + body_h * 0.2, wz)
            .with_scale(Vec3::new(body_w * 0.5, body_h * 0.35, body_w * 0.3)),
        ..default()
    }).id();

    let head_y = ground_y + body_h + 0.15;
    let head_scale = def.body.head_ratio * 0.25;
    let head = commands.spawn((
        PbrBundle {
            mesh: meshes.head.clone(),
            material: materials.add(StandardMaterial {
                base_color: Color::srgb(skin_color[0], skin_color[1], skin_color[2]),
                perceptual_roughness: skin_roughness,
                ..default()
            }),
            transform: Transform::from_xyz(wx, head_y, wz)
                .with_scale(Vec3::splat(head_scale)),
            ..default()
        },
        NpcMarker {
            entity_name: def.name.clone(),
            dialogues: def.dialogues.clone(),
        },
    )).id();

    let mut children = vec![torso, legs, head];

    if def.marker.enabled {
        let m = &def.marker;
        let marker_entity = commands.spawn(PbrBundle {
            mesh: meshes.marker.clone(),
            material: materials.add(StandardMaterial {
                base_color: Color::srgb(m.color[0], m.color[1], m.color[2]),
                emissive: LinearRgba::new(m.emissive[0], m.emissive[1], m.emissive[2], m.emissive[3]),
                perceptual_roughness: m.roughness,
                ..default()
            }),
            transform: Transform::from_xyz(wx, head_y + m.offset_y, wz)
                .with_scale(Vec3::splat(m.size)),
            ..default()
        }).id();
        children.push(marker_entity);
    }

    let parent = commands.spawn((
        TransformBundle::from_transform(Transform::IDENTITY),
        VisibilityBundle::default(),
    )).id();
    commands.entity(parent).push_children(&children);
    parent
}

fn detect_nearby_npc(
    player_q: Query<&Transform, With<Player>>,
    npc_q: Query<(Entity, &GlobalTransform, &NpcMarker)>,
    mut dialogue: ResMut<DialogueState>,
) {
    if dialogue.active { return; }

    let player_pos = match player_q.iter().next() {
        Some(t) => t.translation,
        None => return,
    };

    let mut closest: Option<(Entity, f32)> = None;
    for (entity, global, _) in npc_q.iter() {
        let dist = player_pos.distance(global.translation());
        if dist < INTERACT_RANGE {
            if closest.is_none() || dist < closest.unwrap().1 {
                closest = Some((entity, dist));
            }
        }
    }

    dialogue.near_npc = closest.map(|(e, _)| e);
}

fn handle_interaction_input(
    key_input: Res<ButtonInput<KeyCode>>,
    npc_q: Query<&NpcMarker>,
    mut dialogue: ResMut<DialogueState>,
) {
    if key_input.just_pressed(KeyCode::KeyE) {
        if dialogue.active {
            return;
        }

        if let Some(npc_entity) = dialogue.near_npc {
            if let Ok(npc) = npc_q.get(npc_entity) {
                if let Some(greeting) = npc.dialogues.iter().find(|d| d.trigger == "approach") {
                    dialogue.active = true;
                    dialogue.current_node_id = greeting.id.clone();
                    dialogue.current_dialogues = npc.dialogues.clone();
                    dialogue.line_index = 0;

                    if let Some(line) = greeting.lines.first() {
                        dialogue.current_text = format!("{}: {}", npc.entity_name, line.text);
                    }
                    dialogue.options.clear();
                }
            }
        }
    }
}

fn advance_dialogue(
    key_input: Res<ButtonInput<KeyCode>>,
    mut dialogue: ResMut<DialogueState>,
) {
    if !dialogue.active { return; }

    let current_node = dialogue.current_dialogues.iter()
        .find(|d| d.id == dialogue.current_node_id)
        .cloned();

    let node = match current_node {
        Some(n) => n,
        None => { dialogue.active = false; return; }
    };

    let options_snapshot = dialogue.options.clone();
    let dialogues_snapshot = dialogue.current_dialogues.clone();

    for (i, opt) in options_snapshot.iter().enumerate() {
        let key = match i {
            0 => KeyCode::Digit1,
            1 => KeyCode::Digit2,
            2 => KeyCode::Digit3,
            3 => KeyCode::Digit4,
            _ => continue,
        };

        if key_input.just_pressed(key) {
            if opt.next.is_empty() {
                dialogue.active = false;
                dialogue.options.clear();
                dialogue.current_text.clear();
                return;
            }

            if let Some(next_node) = dialogues_snapshot.iter().find(|d| d.id == opt.next) {
                dialogue.current_node_id = next_node.id.clone();
                dialogue.line_index = 0;
                if let Some(line) = next_node.lines.first() {
                    dialogue.current_text = line.text.clone();
                }
                dialogue.options.clear();
            } else {
                dialogue.active = false;
            }
            return;
        }
    }

    if key_input.just_pressed(KeyCode::Space) || key_input.just_pressed(KeyCode::Enter) {
        if !dialogue.options.is_empty() {
            return;
        }

        dialogue.line_index += 1;

        if dialogue.line_index < node.lines.len() {
            dialogue.current_text = node.lines[dialogue.line_index].text.clone();
        } else {
            if node.options.is_empty() {
                dialogue.active = false;
                dialogue.current_text.clear();
            } else {
                dialogue.options = node.options.clone();
                dialogue.current_text = "Choose:".into();
            }
        }
    }

    if key_input.just_pressed(KeyCode::Escape) {
        dialogue.active = false;
        dialogue.options.clear();
        dialogue.current_text.clear();
    }
}
