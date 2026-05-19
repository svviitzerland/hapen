mod player;
mod chunk_manager;
mod blueprint_loader;
mod flora_renderer;
mod structure_renderer;
mod game_stats;
mod hud;
mod npc_system;

use bevy::prelude::*;
use hapen_common::blueprint::WorldBlueprint;
use hapen_common::WORLD_SEED;
use hapen_world::{BiomeMap, TerrainGenerator};

fn main() {
    let blueprint = blueprint_loader::load_blueprint();

    let seed = blueprint
        .as_ref()
        .map(|_| WORLD_SEED)
        .unwrap_or(WORLD_SEED);

    let clear_color = blueprint
        .as_ref()
        .and_then(|bp| bp.atmosphere.sky_horizon.as_ref())
        .map(|c| Color::srgb(c[0], c[1], c[2]))
        .unwrap_or(Color::srgb(0.5, 0.7, 0.9));

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Hapen — Infinite World".into(),
            resolution: (1280.0, 720.0).into(),
            ..default()
        }),
        ..default()
    }))
    .insert_resource(WorldGen {
        terrain: TerrainGenerator::new(seed),
        biome_map: BiomeMap::new(seed),
    })
    .insert_resource(ClearColor(clear_color))
    .add_plugins(player::PlayerPlugin)
    .add_plugins(chunk_manager::ChunkPlugin)
    .add_plugins(flora_renderer::FloraPlugin)
    .add_plugins(structure_renderer::StructurePlugin)
    .add_plugins(game_stats::GameStatsPlugin)
    .add_plugins(hud::HudPlugin)
    .add_plugins(npc_system::NpcPlugin)
    .add_systems(Startup, setup_environment);

    if let Some(bp) = blueprint {
        app.insert_resource(ActiveBlueprint(bp));
    }

    app.run();
}

#[derive(Resource)]
pub struct WorldGen {
    pub terrain: TerrainGenerator,
    pub biome_map: BiomeMap,
}

#[derive(Resource)]
pub struct ActiveBlueprint(pub WorldBlueprint);

fn setup_environment(
    mut commands: Commands,
    bp: Option<Res<ActiveBlueprint>>,
) {
    let (sun_intensity, sun_color) = bp
        .as_ref()
        .map(|b| {
            let intensity = b.0.atmosphere.sun_intensity;
            let color = b.0.atmosphere.sun_color
                .map(|c| Color::srgb(c[0], c[1], c[2]))
                .unwrap_or(Color::WHITE);
            (intensity, color)
        })
        .unwrap_or((15000.0, Color::WHITE));

    let time_angle = bp
        .as_ref()
        .map(|b| {
            let t = b.0.atmosphere.time_of_day;
            -std::f32::consts::PI * (t / 24.0)
        })
        .unwrap_or(-0.8);

    commands.spawn(DirectionalLightBundle {
        directional_light: DirectionalLight {
            illuminance: sun_intensity,
            shadows_enabled: true,
            color: sun_color,
            ..default()
        },
        transform: Transform::from_rotation(Quat::from_euler(
            EulerRot::XYZ,
            time_angle,
            0.4,
            0.0,
        )),
        ..default()
    });

    let ambient_color = bp
        .as_ref()
        .and_then(|b| b.0.atmosphere.sky_top.as_ref())
        .map(|c| Color::srgb(c[0], c[1], c[2]))
        .unwrap_or(Color::srgb(0.9, 0.9, 1.0));

    commands.insert_resource(AmbientLight {
        color: ambient_color,
        brightness: 200.0,
    });

    if let Some(bp) = bp.as_ref() {
        println!("=== World: {} ===", bp.0.meta.name);
        println!("  {}", bp.0.meta.description);
        println!("  Style: {}", bp.0.style.aesthetic);
        println!("  Weather: {}", bp.0.atmosphere.weather);
        println!("  Entities: {}, Flora: {}, Items: {}", bp.0.entities.len(), bp.0.flora.len(), bp.0.items.len());
        println!("  Structures: {}, Quests: {}", bp.0.structures.len(), bp.0.quests.len());
    }
}
