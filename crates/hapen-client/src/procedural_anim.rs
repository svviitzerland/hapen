use bevy::prelude::*;
use std::collections::HashMap;
use std::time::Duration;
use crate::player::Player;
use crate::world_renderer::{MoveTarget, NpcMarker, NpcTalking};

pub struct ProceduralAnimPlugin;

impl Plugin for ProceduralAnimPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (
            setup_npc_animations,
            update_clip_animations,
        ).chain())
        .add_systems(PostUpdate, head_tracking.before(TransformSystem::TransformPropagate));
    }
}

#[derive(Component)]
pub struct NpcAnimState {
    pub anim_entity: Option<Entity>,
    pub current: AnimKind,
    pub node_indices: HashMap<String, AnimationNodeIndex>,
    pub head_bone: Option<Entity>,
    pub neck_bone: Option<Entity>,
    pub head_rest: Quat,
    pub neck_rest: Quat,
    pub bones_found: bool,
}

#[derive(PartialEq, Clone, Copy)]
pub enum AnimKind {
    Idle,
    Walking,
    Talking,
}

fn setup_npc_animations(
    mut commands: Commands,
    mut npc_q: Query<(Entity, &mut NpcAnimState)>,
    children_q: Query<&Children>,
    name_q: Query<&Name>,
    transform_q: Query<&Transform>,
    anim_player_q: Query<Entity, With<AnimationPlayer>>,
    char_model: Option<Res<crate::world_renderer::CharacterModel>>,
    mut anim_players: Query<&mut AnimationPlayer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let model = match char_model {
        Some(ref m) if m.ready => m,
        _ => return,
    };

    for (npc_entity, mut state) in npc_q.iter_mut() {
        if state.anim_entity.is_some() { continue; }

        let anim_entity = find_in_hierarchy(npc_entity, &children_q, &anim_player_q);
        let anim_entity = match anim_entity {
            Some(e) => e,
            None => continue,
        };

        state.anim_entity = Some(anim_entity);

        // Build animation graph from clips
        let mut graph = AnimationGraph::new();
        for (name, clip) in &model.clips {
            let idx = graph.add_clip(clip.clone(), 1.0, graph.root);
            state.node_indices.insert(name.clone(), idx);
        }
        let graph_handle = graphs.add(graph);

        commands.entity(anim_entity).insert((
            graph_handle,
            AnimationTransitions::new(),
        ));

        // Start idle animation
        if let Some(&idle_idx) = state.node_indices.get("RobotArmature|Robot_Idle") {
            if let Ok(mut player) = anim_players.get_mut(anim_entity) {
                player.play(idle_idx).repeat();
                state.current = AnimKind::Idle;
            }
        }

        // Find head/neck bones for procedural tracking
        if !state.bones_found {
            find_head_bones(npc_entity, &children_q, &name_q, &transform_q, &mut state);
        }

        println!("[Client] NPC animation ready — {} clips", state.node_indices.len());
    }
}

fn find_head_bones(
    entity: Entity,
    children_q: &Query<&Children>,
    name_q: &Query<&Name>,
    transform_q: &Query<&Transform>,
    state: &mut NpcAnimState,
) {
    if let Ok(name) = name_q.get(entity) {
        let n = name.as_str();
        if let Some(short) = n.split(':').last() {
            if short == "Head" {
                state.head_bone = Some(entity);
                state.head_rest = transform_q.get(entity).map(|t| t.rotation).unwrap_or(Quat::IDENTITY);
            } else if short == "Neck" {
                state.neck_bone = Some(entity);
                state.neck_rest = transform_q.get(entity).map(|t| t.rotation).unwrap_or(Quat::IDENTITY);
            }
        }
    }
    if let Ok(children) = children_q.get(entity) {
        for &child in children.iter() {
            find_head_bones(child, children_q, name_q, transform_q, state);
        }
    }
    if state.head_bone.is_some() && state.neck_bone.is_some() {
        state.bones_found = true;
    }
}

fn find_in_hierarchy(
    entity: Entity,
    children_q: &Query<&Children>,
    target_q: &Query<Entity, With<AnimationPlayer>>,
) -> Option<Entity> {
    if target_q.get(entity).is_ok() {
        return Some(entity);
    }
    if let Ok(children) = children_q.get(entity) {
        for &child in children.iter() {
            if let Some(found) = find_in_hierarchy(child, children_q, target_q) {
                return Some(found);
            }
        }
    }
    None
}

fn update_clip_animations(
    mut npc_q: Query<(&Transform, &MoveTarget, &NpcMarker, &mut NpcAnimState)>,
    mut anim_players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    talking: Res<NpcTalking>,
) {
    for (transform, target, marker, mut state) in npc_q.iter_mut() {
        let anim_entity = match state.anim_entity {
            Some(e) => e,
            None => continue,
        };

        let dist = (target.target - transform.translation).length();
        let is_talking = talking.0 == Some(marker.server_id);

        let desired = if is_talking {
            AnimKind::Talking
        } else if dist > 0.15 {
            AnimKind::Walking
        } else {
            AnimKind::Idle
        };

        if desired == state.current { continue; }

        let clip_name = match desired {
            AnimKind::Idle => "RobotArmature|Robot_Idle",
            AnimKind::Walking => "RobotArmature|Robot_Walking",
            AnimKind::Talking => "RobotArmature|Robot_Wave",
        };

        if let Some(&node_idx) = state.node_indices.get(clip_name) {
            if let Ok((mut player, mut transitions)) = anim_players.get_mut(anim_entity) {
                transitions.play(&mut player, node_idx, Duration::from_millis(300)).repeat();
                state.current = desired;
            }
        }
    }
}

fn head_tracking(
    player_q: Query<&GlobalTransform, With<Player>>,
    npc_q: Query<(&NpcAnimState, &GlobalTransform)>,
    mut transforms: Query<&mut Transform>,
) {
    let player_pos = match player_q.iter().next() {
        Some(gt) => gt.translation(),
        None => return,
    };

    for (state, npc_global) in npc_q.iter() {
        if !state.bones_found { continue; }

        let npc_pos = npc_global.translation();
        let dist = player_pos.distance(npc_pos);
        if dist > 8.0 || dist < 0.5 { continue; }

        let weight = ((6.0 - dist) / 3.0).clamp(0.0, 1.0);

        let npc_rot = npc_global.compute_transform().rotation;
        let to_player = (player_pos - npc_pos).normalize();
        let local_dir = npc_rot.inverse() * to_player;

        let yaw = local_dir.x.atan2(local_dir.z).clamp(-0.7, 0.7) * weight;
        let pitch = (-local_dir.y).asin().clamp(-0.3, 0.3) * weight;

        if let Some(neck_entity) = state.neck_bone {
            if let Ok(mut t) = transforms.get_mut(neck_entity) {
                let look = Quat::from_euler(EulerRot::YXZ, yaw * 0.35, pitch * 0.35, 0.0);
                t.rotation = state.neck_rest * look;
            }
        }

        if let Some(head_entity) = state.head_bone {
            if let Ok(mut t) = transforms.get_mut(head_entity) {
                let look = Quat::from_euler(EulerRot::YXZ, yaw * 0.65, pitch * 0.65, 0.0);
                t.rotation = state.head_rest * look;
            }
        }
    }
}
