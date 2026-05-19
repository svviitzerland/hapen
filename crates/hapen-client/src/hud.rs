use bevy::prelude::*;
use crate::game_stats::PlayerStats;
use crate::npc_system::DialogueState;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_hud)
            .add_systems(Update, (
                update_health_bar,
                update_stamina_bar,
                update_level_display,
                update_crosshair,
                update_interact_prompt,
                update_dialogue_ui,
                update_death_screen,
            ));
    }
}

#[derive(Component)]
struct HealthBar;

#[derive(Component)]
struct HealthFill;

#[derive(Component)]
struct StaminaFill;

#[derive(Component)]
struct LevelText;

#[derive(Component)]
struct Crosshair;

#[derive(Component)]
struct InteractPrompt;

#[derive(Component)]
struct DialogueBox;

#[derive(Component)]
struct DialogueText;

#[derive(Component)]
struct DialogueOptionUI(usize);

#[derive(Component)]
struct DeathScreen;

fn setup_hud(mut commands: Commands) {
    // Health bar background
    commands.spawn((
        NodeBundle {
            style: Style {
                position_type: PositionType::Absolute,
                left: Val::Px(20.0),
                top: Val::Px(20.0),
                width: Val::Px(200.0),
                height: Val::Px(20.0),
                ..default()
            },
            background_color: BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
            ..default()
        },
        HealthBar,
    )).with_children(|parent| {
        parent.spawn((
            NodeBundle {
                style: Style {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                background_color: BackgroundColor(Color::srgb(0.8, 0.15, 0.15)),
                ..default()
            },
            HealthFill,
        ));
    });

    // Stamina bar
    commands.spawn(NodeBundle {
        style: Style {
            position_type: PositionType::Absolute,
            left: Val::Px(20.0),
            top: Val::Px(46.0),
            width: Val::Px(200.0),
            height: Val::Px(12.0),
            ..default()
        },
        background_color: BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        ..default()
    }).with_children(|parent| {
        parent.spawn((
            NodeBundle {
                style: Style {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                background_color: BackgroundColor(Color::srgb(0.2, 0.7, 0.3)),
                ..default()
            },
            StaminaFill,
        ));
    });

    // Level text
    commands.spawn((
        TextBundle::from_section(
            "Lv.1  0 XP",
            TextStyle {
                font_size: 16.0,
                color: Color::WHITE,
                ..default()
            },
        ).with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Px(20.0),
            top: Val::Px(64.0),
            ..default()
        }),
        LevelText,
    ));

    // Crosshair
    commands.spawn((
        TextBundle::from_section(
            "+",
            TextStyle {
                font_size: 24.0,
                color: Color::srgba(1.0, 1.0, 1.0, 0.6),
                ..default()
            },
        ).with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            ..default()
        }),
        Crosshair,
    ));

    // Interact prompt (hidden by default)
    commands.spawn((
        TextBundle {
            text: Text::from_section("[E] Talk", TextStyle {
                font_size: 20.0,
                color: Color::srgb(1.0, 1.0, 0.7),
                ..default()
            }),
            style: Style {
                position_type: PositionType::Absolute,
                left: Val::Percent(45.0),
                top: Val::Percent(60.0),
                ..default()
            },
            visibility: Visibility::Hidden,
            ..default()
        },
        InteractPrompt,
    ));

    // Dialogue box (hidden by default)
    commands.spawn((
        NodeBundle {
            style: Style {
                position_type: PositionType::Absolute,
                left: Val::Percent(15.0),
                bottom: Val::Px(40.0),
                width: Val::Percent(70.0),
                min_height: Val::Px(120.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                ..default()
            },
            background_color: BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.85)),
            visibility: Visibility::Hidden,
            ..default()
        },
        DialogueBox,
    )).with_children(|parent| {
        parent.spawn((
            TextBundle::from_section(
                "",
                TextStyle {
                    font_size: 18.0,
                    color: Color::WHITE,
                    ..default()
                },
            ),
            DialogueText,
        ));

        for i in 0..4 {
            parent.spawn((
                TextBundle {
                    text: Text::from_section("", TextStyle {
                        font_size: 16.0,
                        color: Color::srgb(0.7, 0.85, 1.0),
                        ..default()
                    }),
                    visibility: Visibility::Hidden,
                    ..default()
                },
                DialogueOptionUI(i),
            ));
        }
    });

    // Death screen (hidden)
    commands.spawn((
        NodeBundle {
            style: Style {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            background_color: BackgroundColor(Color::srgba(0.3, 0.0, 0.0, 0.7)),
            visibility: Visibility::Hidden,
            ..default()
        },
        DeathScreen,
    )).with_children(|parent| {
        parent.spawn(TextBundle::from_section(
            "YOU DIED\nRespawning...",
            TextStyle {
                font_size: 48.0,
                color: Color::srgb(0.9, 0.2, 0.2),
                ..default()
            },
        ));
    });
}

fn update_health_bar(
    stats: Res<PlayerStats>,
    mut fill_q: Query<&mut Style, With<HealthFill>>,
) {
    if let Some(mut style) = fill_q.iter_mut().next() {
        let pct = (stats.health / stats.max_health * 100.0).clamp(0.0, 100.0);
        style.width = Val::Percent(pct);
    }
}

fn update_stamina_bar(
    stats: Res<PlayerStats>,
    mut fill_q: Query<&mut Style, With<StaminaFill>>,
) {
    if let Some(mut style) = fill_q.iter_mut().next() {
        let pct = (stats.stamina / stats.max_stamina * 100.0).clamp(0.0, 100.0);
        style.width = Val::Percent(pct);
    }
}

fn update_level_display(
    stats: Res<PlayerStats>,
    mut text_q: Query<&mut Text, With<LevelText>>,
) {
    if let Some(mut text) = text_q.iter_mut().next() {
        text.sections[0].value = format!("Lv.{}  {} XP", stats.level, stats.xp);
    }
}

fn update_crosshair(
    stats: Res<PlayerStats>,
    mut vis_q: Query<&mut Visibility, With<Crosshair>>,
) {
    if let Some(mut vis) = vis_q.iter_mut().next() {
        *vis = if stats.is_dead { Visibility::Hidden } else { Visibility::Inherited };
    }
}

fn update_interact_prompt(
    dialogue_state: Option<Res<DialogueState>>,
    mut vis_q: Query<&mut Visibility, With<InteractPrompt>>,
) {
    if let Some(mut vis) = vis_q.iter_mut().next() {
        let near_npc = dialogue_state
            .as_ref()
            .map(|d| d.near_npc.is_some() && !d.active)
            .unwrap_or(false);
        *vis = if near_npc { Visibility::Inherited } else { Visibility::Hidden };
    }
}

fn update_dialogue_ui(
    dialogue_state: Option<Res<DialogueState>>,
    mut box_q: Query<&mut Visibility, (With<DialogueBox>, Without<DialogueText>, Without<DialogueOptionUI>)>,
    mut text_q: Query<&mut Text, (With<DialogueText>, Without<DialogueOptionUI>)>,
    mut option_q: Query<(&mut Text, &mut Visibility, &DialogueOptionUI), Without<DialogueText>>,
) {
    let state = match dialogue_state {
        Some(s) => s,
        None => return,
    };

    if let Some(mut vis) = box_q.iter_mut().next() {
        *vis = if state.active { Visibility::Inherited } else { Visibility::Hidden };
    }

    if !state.active { return; }

    if let Some(mut text) = text_q.iter_mut().next() {
        text.sections[0].value = state.current_text.clone();
    }

    for (mut text, mut vis, opt_ui) in option_q.iter_mut() {
        if opt_ui.0 < state.options.len() {
            text.sections[0].value = format!("[{}] {}", opt_ui.0 + 1, state.options[opt_ui.0].text);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

fn update_death_screen(
    stats: Res<PlayerStats>,
    mut vis_q: Query<&mut Visibility, With<DeathScreen>>,
) {
    if let Some(mut vis) = vis_q.iter_mut().next() {
        *vis = if stats.is_dead { Visibility::Inherited } else { Visibility::Hidden };
    }
}
