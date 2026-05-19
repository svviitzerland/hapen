use bevy::prelude::*;
use hapen_common::blueprint::{DialogueNode, DialogueOption, EntityDef};
use hapen_common::ChunkCoord;
use noise::{NoiseFn, Perlin};
use crate::{ActiveBlueprint, WorldGen};
use crate::player::Player;
use std::collections::HashSet;

pub struct NpcPlugin;

impl Plugin for NpcPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(NpcState::default())
            .insert_resource(DialogueState::default())
            .add_systems(Startup, init_npc_meshes)
            .add_systems(Update, (
                manage_npc_chunks,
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

#[derive(Component)]
struct NpcChunk(ChunkCoord);

#[derive(Resource, Default)]
struct NpcState {
    spawned_chunks: HashSet<ChunkCoord>,
}

#[derive(Resource)]
struct NpcMeshes {
    body: Handle<Mesh>,
    head: Handle<Mesh>,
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

const NPC_DISTANCE: i32 = 4;
const INTERACT_RANGE: f32 = 5.0;

fn init_npc_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(NpcMeshes {
        body: meshes.add(Cuboid::new(0.5, 1.2, 0.3)),
        head: meshes.add(Sphere::new(0.2).mesh().ico(2).unwrap()),
    });
}

fn manage_npc_chunks(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut state: ResMut<NpcState>,
    npc_meshes: Res<NpcMeshes>,
    blueprint: Option<Res<ActiveBlueprint>>,
    world_gen: Res<WorldGen>,
    player_q: Query<&Transform, With<Player>>,
    chunks: Query<(Entity, &NpcChunk)>,
) {
    let bp = match blueprint {
        Some(ref bp) => bp,
        None => return,
    };

    let humanoids: Vec<&EntityDef> = bp.0.entities.iter()
        .filter(|e| e.kind == "humanoid")
        .collect();

    if humanoids.is_empty() { return; }

    let player_pos = match player_q.iter().next() {
        Some(t) => t.translation,
        None => return,
    };

    let player_chunk = ChunkCoord::from_world_pos(player_pos.x, player_pos.z);

    let mut desired: HashSet<ChunkCoord> = HashSet::new();
    for dz in -NPC_DISTANCE..=NPC_DISTANCE {
        for dx in -NPC_DISTANCE..=NPC_DISTANCE {
            desired.insert(ChunkCoord::new(player_chunk.x + dx, player_chunk.z + dz));
        }
    }

    for (entity, marker) in chunks.iter() {
        if !desired.contains(&marker.0) {
            commands.entity(entity).despawn_recursive();
            state.spawned_chunks.remove(&marker.0);
        }
    }

    let placement = Perlin::new(77777);

    for coord in desired {
        if state.spawned_chunks.contains(&coord) {
            continue;
        }

        let biome = world_gen.biome_map.get_biome(coord.x, coord.z);
        let (origin_x, origin_z) = coord.world_origin();

        let mut children = Vec::new();

        for entity_def in &humanoids {
            let n = placement.get([
                coord.x as f64 * 0.3 + entity_def.name.len() as f64 * 0.1,
                coord.z as f64 * 0.3,
            ]);

            if n < 1.0 - (entity_def.spawn.density as f64 * 1.5).min(0.9) {
                continue;
            }

            let hash = ((coord.x as u64).wrapping_mul(54321))
                ^ ((coord.z as u64).wrapping_mul(98765));
            let lx = ((hash % 1000) as f32 / 1000.0) * hapen_common::CHUNK_SIZE;
            let lz = (((hash >> 10) % 1000) as f32 / 1000.0) * hapen_common::CHUNK_SIZE;
            let wx = origin_x + lx;
            let wz = origin_z + lz;
            let ground_y = world_gen.terrain.sample_height(wx, wz, biome);

            let skin_color = entity_def.skin.color.unwrap_or([0.8, 0.65, 0.5, 1.0]);
            let shirt_color = entity_def.clothing.first()
                .and_then(|c| c.color_primary)
                .unwrap_or([0.6, 0.55, 0.5, 1.0]);

            let body_h = entity_def.body.height * 0.65;

            let body = commands.spawn(PbrBundle {
                mesh: npc_meshes.body.clone(),
                material: materials.add(StandardMaterial {
                    base_color: Color::srgb(shirt_color[0], shirt_color[1], shirt_color[2]),
                    ..default()
                }),
                transform: Transform::from_xyz(wx, ground_y + body_h * 0.5, wz)
                    .with_scale(Vec3::new(1.0, body_h / 1.2, 1.0)),
                ..default()
            }).id();

            let head_y = ground_y + body_h + 0.25;
            let head_scale = entity_def.body.head_ratio * 0.2;
            let head = commands.spawn((
                PbrBundle {
                    mesh: npc_meshes.head.clone(),
                    material: materials.add(StandardMaterial {
                        base_color: Color::srgb(skin_color[0], skin_color[1], skin_color[2]),
                        ..default()
                    }),
                    transform: Transform::from_xyz(wx, head_y, wz)
                        .with_scale(Vec3::splat(head_scale)),
                    ..default()
                },
                NpcMarker {
                    entity_name: entity_def.name.clone(),
                    dialogues: entity_def.dialogues.clone(),
                },
            )).id();

            children.push(body);
            children.push(head);
        }

        if !children.is_empty() {
            let parent = commands.spawn((
                TransformBundle::from_transform(Transform::IDENTITY),
                VisibilityBundle::default(),
                NpcChunk(coord),
            )).id();
            commands.entity(parent).push_children(&children);
        }

        state.spawned_chunks.insert(coord);
    }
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

    // Select option with number keys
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

    // Space/Enter to advance lines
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
