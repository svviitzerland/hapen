use serde::{Deserialize, Serialize};

pub type Color4 = [f32; 4];

// --- Client → Server ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientMessage {
    Join { name: String },
    Chat { npc_id: u64, text: String },
    ChatEnd { npc_id: u64 },
    Position { x: f32, y: f32, z: f32 },
}

// --- Server → Client ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome { seed: u32, world_name: String },

    EntitySpawned { entity: EntityData },
    EntityMoved { id: u64, x: f32, y: f32, z: f32 },
    EntityDespawned { id: u64 },

    StructureSpawned { structure: StructureData },
    StructureDespawned { id: u64 },

    ChatResponse { npc_id: u64, npc_name: String, text: String },
    ChatThinking { npc_id: u64 },

    QuestOffered { quest: QuestData },
    QuestProgress { quest_id: String, objective_index: u32, current: u32 },
    QuestCompleted { quest_id: String },

    PlayerJoined { name: String, x: f32, y: f32, z: f32 },
    PlayerMoved { name: String, x: f32, y: f32, z: f32 },
    PlayerLeft { name: String },

    SystemMessage { text: String },
}

// --- Shared data ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityData {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub body_height: f32,
    pub body_width: f32,
    pub head_size: f32,
    pub skin_color: Color4,
    pub shirt_color: Color4,
    pub pants_color: Color4,
    pub marker_color: Color4,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructureData {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub size: [f32; 3],
    pub color: Color4,
    pub roof_color: Color4,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestData {
    pub id: String,
    pub name: String,
    pub description: String,
    pub giver: String,
    pub objectives: Vec<QuestObjective>,
    pub rewards: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestObjective {
    pub description: String,
    pub kind: String,
    pub target: String,
    pub count: u32,
    pub current: u32,
}

// --- Wire format ---

pub fn encode_message(msg: &[u8]) -> Vec<u8> {
    let len = msg.len() as u32;
    let mut buf = Vec::with_capacity(4 + msg.len());
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(msg);
    buf
}

pub fn decode_length(header: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*header)
}
