use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
use bevy::window::CursorGrabMode;
use hapen::ChunkCoord;
use crate::WorldGen;
use crate::network::ChatInputActive;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (
            spawn_player_when_ready,
            grab_cursor,
            mouse_look,
            player_movement,
            player_gravity,
        ).chain());
    }
}

#[derive(Component)]
pub struct Player {
    pub velocity: Vec3,
    pub on_ground: bool,
    pub speed: f32,
    pub jump_force: f32,
}

#[derive(Component)]
pub struct PlayerCamera {
    pub pitch: f32,
    pub yaw: f32,
    pub sensitivity: f32,
}

#[derive(Resource)]
struct PlayerSpawned;

fn spawn_player_when_ready(
    mut commands: Commands,
    world_gen: Option<Res<WorldGen>>,
    spawned: Option<Res<PlayerSpawned>>,
) {
    if spawned.is_some() { return; }
    let world_gen = match world_gen {
        Some(wg) => wg,
        None => return,
    };

    let spawn_x = 0.0;
    let spawn_z = 0.0;
    let coord = ChunkCoord::from_world_pos(spawn_x, spawn_z);
    let biome = world_gen.biome_map.get_biome(coord.x, coord.z);
    let ground_y = world_gen.terrain.sample_height(spawn_x, spawn_z, biome) + 0.5;

    commands.spawn((
        Player {
            velocity: Vec3::ZERO,
            on_ground: true,
            speed: 12.0,
            jump_force: 10.0,
        },
        TransformBundle::from_transform(Transform::from_xyz(spawn_x, ground_y, spawn_z)),
        VisibilityBundle::default(),
    )).with_children(|parent| {
        parent.spawn((
            Camera3dBundle {
                transform: Transform::from_xyz(0.0, 1.7, 0.0),
                ..default()
            },
            PlayerCamera {
                pitch: 0.0,
                yaw: 0.0,
                sensitivity: 0.003,
            },
        ));
    });

    commands.insert_resource(PlayerSpawned);
}

fn grab_cursor(
    mut windows: Query<&mut Window>,
    mouse_button: Res<ButtonInput<MouseButton>>,
    key_input: Res<ButtonInput<KeyCode>>,
    chat_active: Res<ChatInputActive>,
) {
    if chat_active.0 { return; }
    let mut window = match windows.iter_mut().next() {
        Some(w) => w,
        None => return,
    };
    if mouse_button.just_pressed(MouseButton::Left) {
        window.cursor.grab_mode = CursorGrabMode::Locked;
        window.cursor.visible = false;
    }
    if key_input.just_pressed(KeyCode::Escape) {
        window.cursor.grab_mode = CursorGrabMode::None;
        window.cursor.visible = true;
    }
}

fn mouse_look(
    windows: Query<&Window>,
    mut motion: EventReader<MouseMotion>,
    mut camera_q: Query<(&mut Transform, &mut PlayerCamera)>,
) {
    let window = match windows.iter().next() {
        Some(w) => w,
        None => return,
    };
    if window.cursor.grab_mode != CursorGrabMode::Locked { return; }

    let mut delta = Vec2::ZERO;
    for event in motion.read() {
        delta += event.delta;
    }
    if delta == Vec2::ZERO { return; }

    for (mut transform, mut cam) in camera_q.iter_mut() {
        cam.yaw -= delta.x * cam.sensitivity;
        cam.pitch -= delta.y * cam.sensitivity;
        cam.pitch = cam.pitch.clamp(-1.5, 1.5);
        transform.rotation = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);
    }
}

fn player_movement(
    time: Res<Time>,
    key_input: Res<ButtonInput<KeyCode>>,
    camera_q: Query<&PlayerCamera>,
    mut player_q: Query<(&mut Player, &mut Transform), Without<PlayerCamera>>,
    chat_active: Res<ChatInputActive>,
) {
    if chat_active.0 { return; }
    let cam = match camera_q.iter().next() {
        Some(c) => c,
        None => return,
    };
    let (mut player, mut transform) = match player_q.iter_mut().next() {
        Some(p) => p,
        None => return,
    };

    let mut input = Vec3::ZERO;
    if key_input.pressed(KeyCode::KeyW) { input.z += 1.0; }
    if key_input.pressed(KeyCode::KeyS) { input.z -= 1.0; }
    if key_input.pressed(KeyCode::KeyA) { input.x -= 1.0; }
    if key_input.pressed(KeyCode::KeyD) { input.x += 1.0; }

    if key_input.just_pressed(KeyCode::Space) && player.on_ground {
        player.velocity.y = player.jump_force;
        player.on_ground = false;
    }

    let sprint = if key_input.pressed(KeyCode::ShiftLeft) { 2.0 } else { 1.0 };
    if input != Vec3::ZERO { input = input.normalize(); }

    let forward = Vec3::new(-cam.yaw.sin(), 0.0, -cam.yaw.cos());
    let right = Vec3::new(-forward.z, 0.0, forward.x);
    let move_dir = forward * input.z + right * input.x;
    let vel = move_dir * player.speed * sprint;

    transform.translation.x += vel.x * time.delta_seconds();
    transform.translation.z += vel.z * time.delta_seconds();
}

fn player_gravity(
    time: Res<Time>,
    world_gen: Option<Res<WorldGen>>,
    mut player_q: Query<(&mut Player, &mut Transform), Without<PlayerCamera>>,
) {
    let world_gen = match world_gen {
        Some(wg) => wg,
        None => return,
    };
    let (mut player, mut transform) = match player_q.iter_mut().next() {
        Some(p) => p,
        None => return,
    };

    player.velocity.y += -25.0 * time.delta_seconds();
    transform.translation.y += player.velocity.y * time.delta_seconds();

    let pos = transform.translation;
    let coord = ChunkCoord::from_world_pos(pos.x, pos.z);
    let biome = world_gen.biome_map.get_biome(coord.x, coord.z);
    let ground = world_gen.terrain.sample_height(pos.x, pos.z, biome) + 0.1;

    if transform.translation.y < ground {
        transform.translation.y = ground;
        player.velocity.y = 0.0;
        player.on_ground = true;
    } else {
        player.on_ground = false;
    }
}
