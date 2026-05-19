use bevy::prelude::*;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::window::CursorGrabMode;
use hapen::protocol::{ClientMessage, QuestData};
use crate::network::{ChatInputActive, NetworkClient};
use crate::world_renderer::{NearbyNpc, NpcTalking};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<ChatEvent>()
            .insert_resource(ChatState::default())
            .insert_resource(QuestLog::default())
            .add_systems(Startup, setup_hud)
            .add_systems(Update, (
                process_chat_events,
                handle_chat_open,
                chat_text_input,
                update_crosshair,
                update_interact_prompt,
                update_chat_ui,
                update_quest_ui,
            ));
    }
}

#[derive(Event)]
pub enum ChatEvent {
    Response { npc_id: u64, npc_name: String, text: String },
    Thinking { npc_id: u64 },
    QuestOffered { quest: QuestData },
    QuestCompleted { quest_id: String },
}

#[derive(Resource, Default)]
struct ChatState {
    active: bool,
    npc_id: u64,
    npc_name: String,
    messages: Vec<(String, String)>,
    input_text: String,
    waiting: bool,
    last_response: String,
}

#[derive(Resource, Default)]
struct QuestLog {
    quests: Vec<QuestData>,
}

#[derive(Component)]
struct Crosshair;
#[derive(Component)]
struct InteractPrompt;
#[derive(Component)]
struct ChatBox;
#[derive(Component)]
struct ChatNpcName;
#[derive(Component)]
struct ChatResponseText;
#[derive(Component)]
struct ChatInputDisplay;
#[derive(Component)]
struct QuestPanel;
#[derive(Component)]
struct QuestText;

fn setup_hud(mut commands: Commands) {
    commands.spawn((
        TextBundle::from_section(
            "+",
            TextStyle { font_size: 24.0, color: Color::srgba(1.0, 1.0, 1.0, 0.6), ..default() },
        ).with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            ..default()
        }),
        Crosshair,
    ));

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

    commands.spawn((
        NodeBundle {
            style: Style {
                position_type: PositionType::Absolute,
                left: Val::Percent(10.0),
                bottom: Val::Px(30.0),
                width: Val::Percent(80.0),
                min_height: Val::Px(140.0),
                padding: UiRect::all(Val::Px(16.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            },
            background_color: BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.88)),
            visibility: Visibility::Hidden,
            ..default()
        },
        ChatBox,
    )).with_children(|parent| {
        parent.spawn((
            TextBundle::from_section("", TextStyle {
                font_size: 14.0, color: Color::srgb(1.0, 0.85, 0.4), ..default()
            }),
            ChatNpcName,
        ));
        parent.spawn((
            TextBundle::from_section("", TextStyle {
                font_size: 17.0, color: Color::WHITE, ..default()
            }),
            ChatResponseText,
        ));
        parent.spawn(NodeBundle {
            style: Style {
                width: Val::Percent(100.0),
                height: Val::Px(1.0),
                margin: UiRect::vertical(Val::Px(4.0)),
                ..default()
            },
            background_color: BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.2)),
            ..default()
        });
        parent.spawn((
            TextBundle::from_section("> ", TextStyle {
                font_size: 16.0, color: Color::srgb(0.7, 0.9, 1.0), ..default()
            }),
            ChatInputDisplay,
        ));
        parent.spawn(TextBundle::from_section(
            "Enter = send | Esc = close",
            TextStyle { font_size: 12.0, color: Color::srgba(1.0, 1.0, 1.0, 0.4), ..default() },
        ));
    });

    commands.spawn((
        NodeBundle {
            style: Style {
                position_type: PositionType::Absolute,
                right: Val::Px(20.0),
                top: Val::Px(20.0),
                width: Val::Px(250.0),
                padding: UiRect::all(Val::Px(10.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            },
            background_color: BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
            visibility: Visibility::Hidden,
            ..default()
        },
        QuestPanel,
    )).with_children(|parent| {
        parent.spawn(TextBundle::from_section("Quests", TextStyle {
            font_size: 16.0, color: Color::srgb(1.0, 0.85, 0.4), ..default()
        }));
        parent.spawn((
            TextBundle::from_section("", TextStyle {
                font_size: 13.0, color: Color::WHITE, ..default()
            }),
            QuestText,
        ));
    });
}

fn process_chat_events(
    mut events: EventReader<ChatEvent>,
    mut chat: ResMut<ChatState>,
    mut quests: ResMut<QuestLog>,
) {
    for event in events.read() {
        match event {
            ChatEvent::Response { npc_id, npc_name, text } => {
                if chat.active && chat.npc_id == *npc_id {
                    chat.messages.push((npc_name.clone(), text.clone()));
                    chat.last_response = text.clone();
                    chat.waiting = false;
                }
            }
            ChatEvent::Thinking { npc_id } => {
                if chat.active && chat.npc_id == *npc_id {
                    chat.waiting = true;
                    chat.last_response = "...".into();
                }
            }
            ChatEvent::QuestOffered { quest } => {
                println!("[Quest] New: {}", quest.name);
                quests.quests.push(quest.clone());
            }
            ChatEvent::QuestCompleted { quest_id } => {
                quests.quests.retain(|q| q.id != *quest_id);
            }
        }
    }
}

fn handle_chat_open(
    key_input: Res<ButtonInput<KeyCode>>,
    mut chat: ResMut<ChatState>,
    mut input_active: ResMut<ChatInputActive>,
    mut windows: Query<&mut Window>,
    nearby: Option<Res<NearbyNpc>>,
    net: Res<NetworkClient>,
    mut talking: ResMut<NpcTalking>,
) {
    if !key_input.just_pressed(KeyCode::KeyE) { return; }
    if chat.active { return; }

    if let Some(npc) = nearby {
        chat.active = true;
        chat.npc_id = npc.server_id;
        chat.npc_name = npc.name.clone();
        chat.input_text.clear();
        chat.last_response.clear();
        chat.waiting = true;
        chat.last_response = "...".into();
        input_active.0 = true;
        talking.0 = Some(npc.server_id);

        if let Ok(mut window) = windows.get_single_mut() {
            window.cursor.grab_mode = CursorGrabMode::None;
            window.cursor.visible = true;
        }

        net.send(ClientMessage::Chat {
            npc_id: npc.server_id,
            text: "* A traveler approaches *".into(),
        });
    }
}

fn chat_text_input(
    mut key_events: EventReader<KeyboardInput>,
    mut chat: ResMut<ChatState>,
    mut input_active: ResMut<ChatInputActive>,
    mut windows: Query<&mut Window>,
    net: Res<NetworkClient>,
    mut talking: ResMut<NpcTalking>,
) {
    if !chat.active { return; }

    for event in key_events.read() {
        if !event.state.is_pressed() { continue; }

        match &event.logical_key {
            Key::Character(c) => {
                if !chat.waiting { chat.input_text.push_str(c.as_str()); }
            }
            Key::Space => {
                if !chat.waiting { chat.input_text.push(' '); }
            }
            Key::Backspace => {
                if !chat.waiting { chat.input_text.pop(); }
            }
            Key::Enter => {
                if chat.waiting || chat.input_text.trim().is_empty() { continue; }

                let message = chat.input_text.trim().to_string();
                chat.messages.push(("You".into(), message.clone()));
                chat.input_text.clear();
                chat.waiting = true;
                chat.last_response = "...".into();

                net.send(ClientMessage::Chat {
                    npc_id: chat.npc_id,
                    text: message,
                });
            }
            Key::Escape => {
                net.send(ClientMessage::ChatEnd { npc_id: chat.npc_id });
                chat.active = false;
                chat.input_text.clear();
                input_active.0 = false;
                talking.0 = None;

                if let Ok(mut window) = windows.get_single_mut() {
                    window.cursor.grab_mode = CursorGrabMode::Locked;
                    window.cursor.visible = false;
                }
            }
            _ => {}
        }
    }
}

fn update_crosshair(
    chat: Res<ChatState>,
    mut vis_q: Query<&mut Visibility, With<Crosshair>>,
) {
    if let Some(mut vis) = vis_q.iter_mut().next() {
        *vis = if chat.active { Visibility::Hidden } else { Visibility::Inherited };
    }
}

fn update_interact_prompt(
    nearby: Option<Res<NearbyNpc>>,
    chat: Res<ChatState>,
    mut vis_q: Query<&mut Visibility, With<InteractPrompt>>,
) {
    if let Some(mut vis) = vis_q.iter_mut().next() {
        let show = nearby.is_some() && !chat.active;
        *vis = if show { Visibility::Inherited } else { Visibility::Hidden };
    }
}

fn update_chat_ui(
    chat: Res<ChatState>,
    mut box_q: Query<&mut Visibility, (With<ChatBox>, Without<ChatNpcName>, Without<ChatResponseText>, Without<ChatInputDisplay>)>,
    mut name_q: Query<&mut Text, (With<ChatNpcName>, Without<ChatResponseText>, Without<ChatInputDisplay>)>,
    mut response_q: Query<&mut Text, (With<ChatResponseText>, Without<ChatNpcName>, Without<ChatInputDisplay>)>,
    mut input_q: Query<&mut Text, (With<ChatInputDisplay>, Without<ChatNpcName>, Without<ChatResponseText>)>,
) {
    if let Some(mut vis) = box_q.iter_mut().next() {
        *vis = if chat.active { Visibility::Inherited } else { Visibility::Hidden };
    }
    if !chat.active { return; }

    if let Some(mut text) = name_q.iter_mut().next() {
        text.sections[0].value = chat.npc_name.clone();
    }
    if let Some(mut text) = response_q.iter_mut().next() {
        text.sections[0].value = if chat.waiting { "...".into() } else { chat.last_response.clone() };
    }
    if let Some(mut text) = input_q.iter_mut().next() {
        text.sections[0].value = if chat.waiting {
            "Waiting...".into()
        } else {
            format!("> {}_", chat.input_text)
        };
    }
}

fn update_quest_ui(
    quests: Res<QuestLog>,
    mut panel_q: Query<&mut Visibility, (With<QuestPanel>, Without<QuestText>)>,
    mut text_q: Query<&mut Text, With<QuestText>>,
) {
    let has_quests = !quests.quests.is_empty();

    if let Some(mut vis) = panel_q.iter_mut().next() {
        *vis = if has_quests { Visibility::Inherited } else { Visibility::Hidden };
    }

    if let Some(mut text) = text_q.iter_mut().next() {
        let mut s = String::new();
        for quest in &quests.quests {
            s.push_str(&format!("• {}\n", quest.name));
            for obj in &quest.objectives {
                s.push_str(&format!("  - {} ({}/{})\n", obj.description, obj.current, obj.count));
            }
        }
        text.sections[0].value = s;
    }
}
