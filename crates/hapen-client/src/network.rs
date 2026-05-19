use bevy::prelude::*;
use hapen::protocol::{self, ClientMessage, ServerMessage};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{mpsc, Mutex};

pub struct NetworkPlugin;

impl Plugin for NetworkPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ChatInputActive(false));

        let addr = std::env::args()
            .position(|a| a == "--connect")
            .and_then(|i| std::env::args().nth(i + 1))
            .unwrap_or_else(|| "127.0.0.1:7777".to_string());

        match NetworkClient::connect(&addr) {
            Ok(client) => {
                println!("[Client] Connected to {addr}");
                app.insert_resource(client);
            }
            Err(e) => {
                eprintln!("[Client] Failed to connect to {addr}: {e}");
                eprintln!("[Client] Start server first: cargo run -p hapen-server");
                app.insert_resource(NetworkClient::disconnected());
            }
        }

        app.add_systems(Update, receive_messages);
    }
}

#[derive(Resource)]
pub struct ChatInputActive(pub bool);

#[derive(Resource)]
pub struct NetworkClient {
    send_tx: Option<mpsc::Sender<ClientMessage>>,
    recv_rx: Mutex<Option<mpsc::Receiver<ServerMessage>>>,
}

impl NetworkClient {
    fn connect(addr: &str) -> Result<Self, std::io::Error> {
        let stream = TcpStream::connect(addr)?;
        stream.set_nonblocking(false)?;
        let read_stream = stream.try_clone()?;
        let write_stream = stream;

        let (send_tx, send_rx) = mpsc::channel::<ClientMessage>();
        let (recv_tx, recv_rx) = mpsc::channel::<ServerMessage>();

        std::thread::spawn(move || reader_thread(read_stream, recv_tx));
        std::thread::spawn(move || writer_thread(write_stream, send_rx));

        Ok(Self {
            send_tx: Some(send_tx),
            recv_rx: Mutex::new(Some(recv_rx)),
        })
    }

    fn disconnected() -> Self {
        Self {
            send_tx: None,
            recv_rx: Mutex::new(None),
        }
    }

    pub fn send(&self, msg: ClientMessage) {
        if let Some(tx) = &self.send_tx {
            tx.send(msg).ok();
        }
    }

    pub fn try_recv(&self) -> Option<ServerMessage> {
        let guard = self.recv_rx.lock().ok()?;
        guard.as_ref()?.try_recv().ok()
    }
}

fn reader_thread(mut stream: TcpStream, tx: mpsc::Sender<ServerMessage>) {
    loop {
        let mut header = [0u8; 4];
        if stream.read_exact(&mut header).is_err() { break; }
        let len = protocol::decode_length(&header) as usize;
        if len > 10_000_000 { break; }
        let mut buf = vec![0u8; len];
        if stream.read_exact(&mut buf).is_err() { break; }
        match serde_json::from_slice::<ServerMessage>(&buf) {
            Ok(msg) => { if tx.send(msg).is_err() { break; } }
            Err(e) => eprintln!("[Client] Bad message: {e}"),
        }
    }
}

fn writer_thread(mut stream: TcpStream, rx: mpsc::Receiver<ClientMessage>) {
    while let Ok(msg) = rx.recv() {
        let json = match serde_json::to_vec(&msg) {
            Ok(j) => j,
            Err(_) => continue,
        };
        let encoded = protocol::encode_message(&json);
        if stream.write_all(&encoded).is_err() { break; }
        if stream.flush().is_err() { break; }
    }
}

fn receive_messages(
    net: Res<NetworkClient>,
    mut commands: Commands,
    mut chat_events: EventWriter<crate::hud::ChatEvent>,
    mut world_events: EventWriter<crate::world_renderer::WorldEvent>,
) {
    while let Some(msg) = net.try_recv() {
        match msg {
            ServerMessage::Welcome { seed, world_name } => {
                println!("[Client] Welcome to: {world_name}");
                commands.insert_resource(crate::WorldSeed(seed));
            }

            ServerMessage::EntitySpawned { entity } => {
                world_events.send(crate::world_renderer::WorldEvent::SpawnEntity(entity));
            }
            ServerMessage::EntityMoved { id, x, y, z } => {
                world_events.send(crate::world_renderer::WorldEvent::MoveEntity(id, x, y, z));
            }
            ServerMessage::EntityDespawned { id } => {
                world_events.send(crate::world_renderer::WorldEvent::DespawnEntity(id));
            }

            ServerMessage::StructureSpawned { structure } => {
                world_events.send(crate::world_renderer::WorldEvent::SpawnStructure(structure));
            }
            ServerMessage::StructureDespawned { id } => {
                world_events.send(crate::world_renderer::WorldEvent::DespawnStructure(id));
            }

            ServerMessage::ChatResponse { npc_id, npc_name, text } => {
                chat_events.send(crate::hud::ChatEvent::Response { npc_id, npc_name, text });
            }
            ServerMessage::ChatThinking { npc_id } => {
                chat_events.send(crate::hud::ChatEvent::Thinking { npc_id });
            }

            ServerMessage::QuestOffered { quest } => {
                chat_events.send(crate::hud::ChatEvent::QuestOffered { quest });
            }
            ServerMessage::QuestCompleted { quest_id } => {
                chat_events.send(crate::hud::ChatEvent::QuestCompleted { quest_id });
            }

            ServerMessage::SystemMessage { text } => {
                println!("[Server] {text}");
            }

            _ => {}
        }
    }
}
