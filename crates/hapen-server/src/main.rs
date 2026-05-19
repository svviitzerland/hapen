mod ai;
mod prompt;
mod world;

use hapen::protocol::{self, ClientMessage, ServerMessage, QuestData, QuestObjective};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, Mutex};

struct ServerState {
    world: world::WorldState,
    ai_client: Option<ai::AiClient>,
    npcs_in_conversation: HashSet<u64>,
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let port: u16 = std::env::var("HAPEN_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(7777);

    let ai_client = ai::AiClient::from_env();
    if ai_client.is_none() {
        println!("[Server] AI disabled (set GEMINI_API_KEY or OPENROUTER_API_KEY in .env)");
    }

    let seed = 42u32;
    let world = world::WorldState::new(seed, "Hapen World".into());
    println!("[Server] World ready — {} entity(s)", world.entities.len());

    let state = Arc::new(Mutex::new(ServerState {
        world,
        ai_client,
        npcs_in_conversation: HashSet::new(),
    }));

    let (broadcast_tx, _) = broadcast::channel::<Vec<u8>>(256);

    let state_tick = Arc::clone(&state);
    let broadcast_tick = broadcast_tx.clone();
    tokio::spawn(async move {
        npc_tick_loop(state_tick, broadcast_tick).await;
    });

    let listener = TcpListener::bind(format!("0.0.0.0:{port}")).await
        .expect("Failed to bind port");
    println!("[Server] Listening on 0.0.0.0:{port}");

    loop {
        let (stream, addr) = match listener.accept().await {
            Ok(conn) => conn,
            Err(e) => { eprintln!("[Server] Accept error: {e}"); continue; }
        };

        println!("[Server] Client connected: {addr}");
        let state = Arc::clone(&state);
        let broadcast_tx = broadcast_tx.clone();
        let broadcast_rx = broadcast_tx.subscribe();

        tokio::spawn(async move {
            if let Err(e) = handle_client(stream, state, broadcast_tx, broadcast_rx).await {
                eprintln!("[Server] Client {addr} error: {e}");
            }
            println!("[Server] Client disconnected: {addr}");
        });
    }
}

async fn handle_client(
    stream: TcpStream,
    state: Arc<Mutex<ServerState>>,
    broadcast_tx: broadcast::Sender<Vec<u8>>,
    mut broadcast_rx: broadcast::Receiver<Vec<u8>>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (read_half, write_half) = stream.into_split();
    let read_half = Arc::new(Mutex::new(read_half));
    let write_half = Arc::new(Mutex::new(write_half));

    {
        let s = state.lock().await;
        let welcome = ServerMessage::Welcome {
            seed: s.world.seed,
            world_name: s.world.world_name.clone(),
        };
        send_msg(&write_half, &welcome).await?;

        for entity in s.world.all_entity_data() {
            send_msg(&write_half, &ServerMessage::EntitySpawned { entity }).await?;
        }
        for structure in s.world.all_structure_data() {
            send_msg(&write_half, &ServerMessage::StructureSpawned { structure }).await?;
        }
        for quest in s.world.all_quest_data() {
            send_msg(&write_half, &ServerMessage::QuestOffered { quest }).await?;
        }
    }

    let write_for_broadcast = Arc::clone(&write_half);
    let broadcast_handle = tokio::spawn(async move {
        while let Ok(data) = broadcast_rx.recv().await {
            let mut w = write_for_broadcast.lock().await;
            if w.write_all(&data).await.is_err() { break; }
            let _ = w.flush().await;
        }
    });

    let mut player_name = String::from("Player");

    loop {
        let msg = match read_msg(&read_half).await {
            Ok(msg) => msg,
            Err(_) => break,
        };

        match msg {
            ClientMessage::Join { name } => {
                println!("[Server] Player joined: {name}");
                player_name = name.clone();
                let sys = ServerMessage::SystemMessage {
                    text: format!("Welcome, {name}! Talk to Aria to get started."),
                };
                send_msg(&write_half, &sys).await?;
                broadcast(&broadcast_tx, &ServerMessage::PlayerJoined {
                    name, x: 0.0, y: 0.0, z: 0.0,
                });
            }

            ClientMessage::Chat { npc_id, text } => {
                println!("[Server] {} → NPC {npc_id}: {text}", player_name);

                {
                    let mut s = state.lock().await;
                    s.npcs_in_conversation.insert(npc_id);
                }

                send_msg(&write_half, &ServerMessage::ChatThinking { npc_id }).await?;

                let response = process_chat(&state, &player_name, npc_id, &text).await;

                for action_msg in &response.broadcasts {
                    broadcast(&broadcast_tx, action_msg);
                }

                let reply = ServerMessage::ChatResponse {
                    npc_id,
                    npc_name: response.npc_name,
                    text: response.dialogue,
                };
                send_msg(&write_half, &reply).await?;
            }

            ClientMessage::ChatEnd { npc_id } => {
                let mut s = state.lock().await;
                s.npcs_in_conversation.remove(&npc_id);
            }

            ClientMessage::Position { x, y, z } => {
                broadcast(&broadcast_tx, &ServerMessage::PlayerMoved {
                    name: player_name.clone(), x, y, z,
                });
            }
        }
    }

    {
        let mut s = state.lock().await;
        s.npcs_in_conversation.clear();
    }
    broadcast(&broadcast_tx, &ServerMessage::PlayerLeft { name: player_name });
    broadcast_handle.abort();
    Ok(())
}

struct ChatResult {
    npc_name: String,
    dialogue: String,
    broadcasts: Vec<ServerMessage>,
}

async fn process_chat(
    state: &Arc<Mutex<ServerState>>,
    player_name: &str,
    npc_id: u64,
    player_text: &str,
) -> ChatResult {
    let mut s = state.lock().await;

    let entity = match s.world.entities.get(&npc_id) {
        Some(e) => e,
        None => return ChatResult {
            npc_name: "???".into(),
            dialogue: "*no response*".into(),
            broadcasts: vec![],
        },
    };

    let npc_name = entity.data.name.clone();
    let npc_x = entity.data.x;
    let npc_z = entity.data.z;
    let description = entity.description.clone();
    let personality = entity.personality.clone();
    let world_name = s.world.world_name.clone();
    let world_context = s.world.world_context_for_ai();

    let system_prompt = prompt::build_npc_system_prompt(
        &npc_name, &description, &personality, &world_name, &world_context,
    );

    let mut history = s.world.load_conversation(player_name, npc_id);

    if s.ai_client.is_none() {
        let fallback = format!("*{npc_name} looks at you* (AI not configured — set OPENROUTER_API_KEY in .env)");
        history.push(ai::Message { role: "user".into(), content: player_text.to_string() });
        history.push(ai::Message { role: "assistant".into(), content: fallback.clone() });
        s.world.save_conversation(player_name, npc_id, &history);
        return ChatResult { npc_name, dialogue: fallback, broadcasts: vec![] };
    }

    history.push(ai::Message { role: "user".into(), content: player_text.to_string() });

    let mut messages = vec![ai::Message { role: "system".into(), content: system_prompt }];
    messages.extend(history.iter().cloned());

    let ai = s.ai_client.as_ref().unwrap();
    let ai_response = match ai.chat_with_actions(messages).await {
        Ok(r) => r,
        Err(e) => {
            let err = format!("*{npc_name} seems distracted* ({e})");
            return ChatResult { npc_name, dialogue: err, broadcasts: vec![] };
        }
    };

    history.push(ai::Message {
        role: "assistant".into(),
        content: serde_json::to_string(&ai_response).unwrap_or_else(|_| ai_response.dialogue.clone()),
    });
    s.world.save_conversation(player_name, npc_id, &history);

    let mut broadcasts = Vec::new();

    for action in &ai_response.actions {
        match action {
            ai::AiAction::SpawnStructure { name, kind, offset_x, offset_z, size, color, roof_color } => {
                let data = s.world.spawn_structure_from_ai(
                    name.clone(), kind.clone(),
                    npc_x + offset_x, npc_z + offset_z,
                    *size, *color, *roof_color,
                );
                println!("[Server] AI spawned structure: {} at ({:.0}, {:.0})", data.name, data.x, data.z);
                broadcasts.push(ServerMessage::StructureSpawned { structure: data });
            }
            ai::AiAction::SpawnEntity { name, kind, offset_x, offset_z, description, skin_color, shirt_color, pants_color } => {
                let data = s.world.spawn_entity_from_ai(
                    name.clone(), kind.clone(),
                    npc_x + offset_x, npc_z + offset_z,
                    description.clone(),
                    *skin_color, *shirt_color, *pants_color,
                );
                println!("[Server] AI spawned entity: {} at ({:.0}, {:.0})", data.name, data.x, data.z);
                broadcasts.push(ServerMessage::EntitySpawned { entity: data });
            }
            ai::AiAction::DespawnEntity { id } => {
                if s.world.remove_entity(*id) {
                    println!("[Server] AI despawned entity {id}");
                    broadcasts.push(ServerMessage::EntityDespawned { id: *id });
                }
            }
            ai::AiAction::DespawnStructure { id } => {
                if s.world.remove_structure(*id) {
                    println!("[Server] AI despawned structure {id}");
                    broadcasts.push(ServerMessage::StructureDespawned { id: *id });
                }
            }
            ai::AiAction::CreateQuest { name, description, objectives, rewards } => {
                let quest_id = format!("quest_{}", s.world.next_id());
                let quest = QuestData {
                    id: quest_id,
                    name: name.clone(),
                    description: description.clone(),
                    giver: npc_name.clone(),
                    objectives: objectives.iter().map(|o| QuestObjective {
                        description: o.description.clone(),
                        kind: o.kind.clone(),
                        target: o.target.clone(),
                        count: o.count,
                        current: 0,
                    }).collect(),
                    rewards: rewards.clone(),
                };
                println!("[Server] AI created quest: {}", quest.name);
                s.world.add_quest(quest.clone());
                broadcasts.push(ServerMessage::QuestOffered { quest });
            }
            ai::AiAction::CompleteQuest { quest_id } => {
                if s.world.remove_quest(quest_id) {
                    println!("[Server] AI completed quest: {quest_id}");
                    broadcasts.push(ServerMessage::QuestCompleted { quest_id: quest_id.clone() });
                }
            }
            ai::AiAction::NpcMove { x, z } => {
                s.world.update_entity_position(npc_id, *x, *z);
                broadcasts.push(ServerMessage::EntityMoved { id: npc_id, x: *x, y: 0.0, z: *z });
            }
        }
    }

    ChatResult {
        npc_name,
        dialogue: ai_response.dialogue,
        broadcasts,
    }
}

async fn npc_tick_loop(
    state: Arc<Mutex<ServerState>>,
    broadcast_tx: broadcast::Sender<Vec<u8>>,
) {
    use rand::{Rng, SeedableRng};
    let mut rng = rand::rngs::StdRng::from_entropy();

    // Each NPC has a destination it walks toward, and a cooldown before picking a new one
    let mut destinations: HashMap<u64, (f32, f32)> = HashMap::new();
    let mut cooldowns: HashMap<u64, f32> = HashMap::new();

    const TICK_RATE: f32 = 0.5;
    const STEP_SIZE: f32 = 1.0;

    loop {
        tokio::time::sleep(tokio::time::Duration::from_millis((TICK_RATE * 1000.0) as u64)).await;

        let mut s = state.lock().await;
        let mut moves = Vec::new();
        let busy: HashSet<u64> = s.npcs_in_conversation.clone();

        for (id, entity) in s.world.entities.iter_mut() {
            if entity.data.kind != "npc" { continue; }
            if busy.contains(id) {
                destinations.remove(id);
                continue;
            }

            // Decrease cooldown
            if let Some(cd) = cooldowns.get_mut(id) {
                *cd -= TICK_RATE;
                if *cd > 0.0 { continue; }
                cooldowns.remove(id);
            }

            // Check if NPC has a destination
            if let Some(&(dest_x, dest_z)) = destinations.get(id) {
                let dx = dest_x - entity.data.x;
                let dz = dest_z - entity.data.z;
                let dist = (dx * dx + dz * dz).sqrt();

                if dist < 0.5 {
                    // Arrived — idle for a random time before picking new destination
                    destinations.remove(id);
                    cooldowns.insert(*id, rng.gen_range(3.0..8.0));
                    continue;
                }

                // Take a step toward destination
                let norm_x = dx / dist;
                let norm_z = dz / dist;
                let step = STEP_SIZE.min(dist);
                let new_x = entity.data.x + norm_x * step;
                let new_z = entity.data.z + norm_z * step;

                entity.data.x = new_x;
                entity.data.z = new_z;
                moves.push((*id, new_x, new_z));
            } else {
                // Pick a new random destination within wander radius
                let angle: f32 = rng.gen_range(0.0..std::f32::consts::TAU);
                let dist: f32 = rng.gen_range(3.0..entity.wander_radius);
                let dest_x = entity.home_x + angle.cos() * dist;
                let dest_z = entity.home_z + angle.sin() * dist;
                destinations.insert(*id, (dest_x, dest_z));
            }
        }

        drop(s);

        if !moves.is_empty() {
            println!("[Tick] {} NPC move(s)", moves.len());
        }
        for (id, x, z) in moves {
            broadcast(&broadcast_tx, &ServerMessage::EntityMoved { id, x, y: 0.0, z });
        }
    }
}

fn broadcast(tx: &broadcast::Sender<Vec<u8>>, msg: &ServerMessage) {
    if let Ok(json) = serde_json::to_vec(msg) {
        let encoded = protocol::encode_message(&json);
        let _ = tx.send(encoded);
    }
}

async fn send_msg(
    writer: &Arc<Mutex<tokio::net::tcp::OwnedWriteHalf>>,
    msg: &ServerMessage,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let json = serde_json::to_vec(msg)?;
    let encoded = protocol::encode_message(&json);
    let mut w = writer.lock().await;
    w.write_all(&encoded).await?;
    w.flush().await?;
    Ok(())
}

async fn read_msg(
    reader: &Arc<Mutex<tokio::net::tcp::OwnedReadHalf>>,
) -> Result<ClientMessage, Box<dyn std::error::Error + Send + Sync>> {
    let mut r = reader.lock().await;
    let mut header = [0u8; 4];
    r.read_exact(&mut header).await?;
    let len = protocol::decode_length(&header) as usize;
    if len > 1_000_000 {
        return Err("Message too large".into());
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).await?;
    let msg: ClientMessage = serde_json::from_slice(&buf)?;
    Ok(msg)
}
