mod network;
mod player;
mod chunk_manager;
mod world_renderer;
mod procedural_anim;
mod hud;

use bevy::prelude::*;
use bevy::log::LogPlugin;
use hapen::{BiomeMap, TerrainGenerator};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Hapen".into(),
                    resolution: (1280.0, 720.0).into(),
                    ..default()
                }),
                ..default()
            })
            .set(LogPlugin {
                filter: "bevy_ui=error,wgpu=error".into(),
                ..default()
            })
        )
        .add_plugins(network::NetworkPlugin)
        .add_plugins(player::PlayerPlugin)
        .add_plugins(chunk_manager::ChunkPlugin)
        .add_plugins(world_renderer::WorldRendererPlugin)
        .add_plugins(procedural_anim::ProceduralAnimPlugin)
        .add_plugins(hud::HudPlugin)
        .add_systems(Update, wait_for_welcome)
        .run();
}

#[derive(Resource)]
pub struct WorldSeed(pub u32);

#[derive(Resource)]
pub struct WorldGen {
    pub terrain: TerrainGenerator,
    pub biome_map: BiomeMap,
}

#[derive(Resource)]
pub struct WorldReady;

fn wait_for_welcome(
    mut commands: Commands,
    seed: Option<Res<WorldSeed>>,
    ready: Option<Res<WorldReady>>,
) {
    if ready.is_some() { return; }
    let seed = match seed {
        Some(s) => s.0,
        None => return,
    };

    commands.insert_resource(WorldGen {
        terrain: TerrainGenerator::new(seed),
        biome_map: BiomeMap::new(seed),
    });

    commands.insert_resource(ClearColor(Color::srgb(0.5, 0.7, 0.9)));
    commands.insert_resource(AmbientLight {
        color: Color::srgb(0.9, 0.9, 1.0),
        brightness: 200.0,
    });

    commands.spawn(DirectionalLightBundle {
        directional_light: DirectionalLight {
            illuminance: 15000.0,
            shadows_enabled: true,
            ..default()
        },
        transform: Transform::from_rotation(Quat::from_euler(
            EulerRot::XYZ, -0.8, 0.4, 0.0,
        )),
        ..default()
    });

    commands.insert_resource(WorldReady);
    println!("[Client] World initialized (seed: {seed})");
}
