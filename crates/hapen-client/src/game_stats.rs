use bevy::prelude::*;
use hapen_common::blueprint::GameRules;
use crate::ActiveBlueprint;
use crate::player::Player;

pub struct GameStatsPlugin;

impl Plugin for GameStatsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(PlayerStats::default())
            .add_systems(Startup, init_stats)
            .add_systems(Update, (
                stamina_system,
                fall_damage_system,
                death_system,
            ));
    }
}

#[derive(Resource)]
pub struct PlayerStats {
    pub health: f32,
    pub max_health: f32,
    pub stamina: f32,
    pub max_stamina: f32,
    pub xp: u32,
    pub level: u32,
    pub xp_to_next: f32,
    pub is_dead: bool,
    pub respawn_timer: f32,
    pub spawn_point: Vec3,
    pub prev_y: f32,
    pub fall_start_y: f32,
    pub is_falling: bool,
}

impl Default for PlayerStats {
    fn default() -> Self {
        Self {
            health: 100.0,
            max_health: 100.0,
            stamina: 100.0,
            max_stamina: 100.0,
            xp: 0,
            level: 1,
            xp_to_next: 100.0,
            is_dead: false,
            respawn_timer: 0.0,
            spawn_point: Vec3::new(0.0, 60.0, 0.0),
            prev_y: 60.0,
            fall_start_y: 60.0,
            is_falling: false,
        }
    }
}

impl PlayerStats {
    pub fn take_damage(&mut self, amount: f32) {
        if self.is_dead { return; }
        self.health = (self.health - amount).max(0.0);
        if self.health <= 0.0 {
            self.is_dead = true;
        }
    }

    pub fn heal(&mut self, amount: f32) {
        self.health = (self.health + amount).min(self.max_health);
    }

    pub fn add_xp(&mut self, amount: u32, xp_per_level: f32, level_cap: u32) {
        self.xp += amount;
        while self.xp as f32 >= self.xp_to_next && self.level < level_cap {
            self.xp -= self.xp_to_next as u32;
            self.level += 1;
            self.xp_to_next = xp_per_level * self.level as f32;
        }
    }

    pub fn use_stamina(&mut self, amount: f32) -> bool {
        if self.stamina >= amount {
            self.stamina -= amount;
            true
        } else {
            false
        }
    }
}

fn init_stats(
    mut stats: ResMut<PlayerStats>,
    bp: Option<Res<ActiveBlueprint>>,
    world_gen: Res<crate::WorldGen>,
) {
    if let Some(bp) = bp {
        let rules = &bp.0.rules;
        stats.max_health = rules.player.max_health;
        stats.health = rules.player.max_health;
        stats.max_stamina = rules.player.max_stamina;
        stats.stamina = rules.player.max_stamina;
        stats.xp_to_next = rules.progression.xp_per_level;
    }

    let coord = hapen_common::ChunkCoord::from_world_pos(0.0, 0.0);
    let biome = world_gen.biome_map.get_biome(coord.x, coord.z);
    let ground_y = world_gen.terrain.sample_height(0.0, 0.0, biome) + 0.5;
    stats.spawn_point = bevy::math::Vec3::new(0.0, ground_y, 0.0);
    stats.prev_y = ground_y;
    stats.fall_start_y = ground_y;
}

fn stamina_system(
    time: Res<Time>,
    key_input: Res<ButtonInput<KeyCode>>,
    mut stats: ResMut<PlayerStats>,
) {
    if stats.is_dead { return; }

    let sprinting = key_input.pressed(KeyCode::ShiftLeft);
    if sprinting && stats.stamina > 0.0 {
        stats.stamina = (stats.stamina - 15.0 * time.delta_seconds()).max(0.0);
    } else {
        stats.stamina = (stats.stamina + 8.0 * time.delta_seconds()).min(stats.max_stamina);
    }
}

fn fall_damage_system(
    bp: Option<Res<ActiveBlueprint>>,
    mut stats: ResMut<PlayerStats>,
    player_q: Query<&Transform, With<Player>>,
    mut player_mut: Query<&mut Player>,
) {
    let fall_damage_enabled = bp
        .as_ref()
        .map(|b| b.0.rules.player.fall_damage)
        .unwrap_or(true);

    if !fall_damage_enabled || stats.is_dead { return; }

    let pos = match player_q.iter().next() {
        Some(t) => t.translation,
        None => return,
    };

    let player = match player_mut.iter_mut().next() {
        Some(p) => p,
        None => return,
    };

    if !player.on_ground && !stats.is_falling {
        stats.is_falling = true;
        stats.fall_start_y = stats.prev_y;
    }

    if player.on_ground && stats.is_falling {
        stats.is_falling = false;
        let fall_distance = stats.fall_start_y - pos.y;
        if fall_distance > 5.0 {
            let damage = (fall_distance - 5.0) * 5.0;
            stats.take_damage(damage);
        }
    }

    stats.prev_y = pos.y;
}

fn death_system(
    time: Res<Time>,
    bp: Option<Res<ActiveBlueprint>>,
    mut stats: ResMut<PlayerStats>,
    mut player_q: Query<&mut Transform, With<Player>>,
) {
    if !stats.is_dead { return; }

    let respawn_delay = bp
        .as_ref()
        .map(|b| b.0.rules.death.respawn_delay)
        .unwrap_or(3.0);

    stats.respawn_timer += time.delta_seconds();
    if stats.respawn_timer >= respawn_delay {
        stats.is_dead = false;
        stats.respawn_timer = 0.0;
        stats.health = stats.max_health * 0.5;
        stats.stamina = stats.max_stamina;

        if let Some(mut transform) = player_q.iter_mut().next() {
            transform.translation = stats.spawn_point;
        }
    }
}
