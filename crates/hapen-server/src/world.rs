use hapen::protocol::*;
use rusqlite::{Connection, params};
use std::collections::HashMap;

pub struct WorldState {
    pub seed: u32,
    pub world_name: String,
    pub entities: HashMap<u64, WorldEntity>,
    pub structures: HashMap<u64, WorldStructure>,
    pub quests: HashMap<String, QuestData>,
    db: Connection,
    next_id: u64,
}

pub struct WorldEntity {
    pub data: EntityData,
    pub home_x: f32,
    pub home_z: f32,
    pub wander_radius: f32,
    pub personality: Vec<String>,
    pub description: String,
}

pub struct WorldStructure {
    pub data: StructureData,
}

impl WorldState {
    pub fn new(seed: u32, world_name: String) -> Self {
        let db_path = std::env::var("HAPEN_DB").unwrap_or_else(|_| "hapen.db".into());
        let db = Connection::open(&db_path).expect("Failed to open database");
        init_tables(&db);

        let mut state = Self {
            seed,
            world_name: world_name.clone(),
            entities: HashMap::new(),
            structures: HashMap::new(),
            quests: HashMap::new(),
            db,
            next_id: 1,
        };

        save_meta(&state.db, "seed", &seed.to_string());
        save_meta(&state.db, "world_name", &world_name);

        state.load_from_db();

        if state.entities.is_empty() {
            state.spawn_initial_npc();
        }

        state
    }

    fn load_from_db(&mut self) {
        if let Some(id_str) = load_meta(&self.db, "next_id") {
            self.next_id = id_str.parse().unwrap_or(1);
        }

        let mut stmt = self.db.prepare("SELECT id, data FROM entities").unwrap();
        let rows = stmt.query_map([], |row| {
            let id: u64 = row.get(0)?;
            let json: String = row.get(1)?;
            Ok((id, json))
        }).unwrap();

        for row in rows {
            let (id, json) = row.unwrap();
            if let Ok(entry) = serde_json::from_str::<EntityRow>(&json) {
                self.entities.insert(id, WorldEntity {
                    data: entry.data,
                    home_x: entry.home_x,
                    home_z: entry.home_z,
                    wander_radius: entry.wander_radius,
                    personality: entry.personality,
                    description: entry.description,
                });
                if id >= self.next_id { self.next_id = id + 1; }
            }
        }

        let mut stmt = self.db.prepare("SELECT id, data FROM structures").unwrap();
        let rows = stmt.query_map([], |row| {
            let id: u64 = row.get(0)?;
            let json: String = row.get(1)?;
            Ok((id, json))
        }).unwrap();

        for row in rows {
            let (id, json) = row.unwrap();
            if let Ok(data) = serde_json::from_str::<StructureData>(&json) {
                self.structures.insert(id, WorldStructure { data });
                if id >= self.next_id { self.next_id = id + 1; }
            }
        }

        let mut stmt = self.db.prepare("SELECT id, data FROM quests").unwrap();
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let json: String = row.get(1)?;
            Ok((id, json))
        }).unwrap();

        for row in rows {
            let (id, json) = row.unwrap();
            if let Ok(quest) = serde_json::from_str::<QuestData>(&json) {
                self.quests.insert(id, quest);
            }
        }

        save_meta(&self.db, "next_id", &self.next_id.to_string());
    }

    pub fn next_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        save_meta(&self.db, "next_id", &self.next_id.to_string());
        id
    }

    fn spawn_initial_npc(&mut self) {
        let id = self.next_id();
        let data = EntityData {
            id,
            name: "Aria".into(),
            kind: "npc".into(),
            x: 5.0,
            y: 0.0,
            z: 5.0,
            body_height: 1.7,
            body_width: 0.9,
            head_size: 0.28,
            skin_color: [0.85, 0.7, 0.55, 1.0],
            shirt_color: [0.3, 0.5, 0.7, 1.0],
            pants_color: [0.25, 0.25, 0.35, 1.0],
            marker_color: [1.0, 0.85, 0.0, 1.0],
        };
        let entity = WorldEntity {
            home_x: data.x,
            home_z: data.z,
            wander_radius: 15.0,
            personality: vec!["friendly".into(), "helpful".into(), "curious".into()],
            description: "A warm and resourceful guide who helps travelers build and explore this world".into(),
            data,
        };
        db_save_entity(&self.db, id, &entity);
        self.entities.insert(id, entity);
    }

    pub fn spawn_entity_from_ai(
        &mut self,
        name: String,
        kind: String,
        x: f32,
        z: f32,
        description: String,
        skin_color: Color4,
        shirt_color: Color4,
        pants_color: Color4,
    ) -> EntityData {
        let id = self.next_id();
        let data = EntityData {
            id, name, kind, x, y: 0.0, z,
            body_height: 1.7, body_width: 0.9, head_size: 0.25,
            skin_color, shirt_color, pants_color,
            marker_color: [0.6, 0.9, 1.0, 1.0],
        };
        let entity = WorldEntity {
            home_x: x, home_z: z,
            wander_radius: 10.0,
            personality: vec![],
            description,
            data: data.clone(),
        };
        db_save_entity(&self.db, id, &entity);
        self.entities.insert(id, entity);
        data
    }

    pub fn spawn_structure_from_ai(
        &mut self,
        name: String,
        kind: String,
        x: f32,
        z: f32,
        size: [f32; 3],
        color: Color4,
        roof_color: Color4,
    ) -> StructureData {
        let id = self.next_id();
        let data = StructureData {
            id, name, kind, x, y: 0.0, z, size, color, roof_color,
        };
        db_save_structure(&self.db, id, &data);
        self.structures.insert(id, WorldStructure { data: data.clone() });
        data
    }

    pub fn remove_entity(&mut self, id: u64) -> bool {
        if self.entities.remove(&id).is_some() {
            self.db.execute("DELETE FROM entities WHERE id = ?1", params![id]).ok();
            true
        } else {
            false
        }
    }

    pub fn remove_structure(&mut self, id: u64) -> bool {
        if self.structures.remove(&id).is_some() {
            self.db.execute("DELETE FROM structures WHERE id = ?1", params![id]).ok();
            true
        } else {
            false
        }
    }

    pub fn add_quest(&mut self, quest: QuestData) {
        db_save_quest(&self.db, &quest);
        self.quests.insert(quest.id.clone(), quest);
    }

    pub fn remove_quest(&mut self, quest_id: &str) -> bool {
        if self.quests.remove(quest_id).is_some() {
            self.db.execute("DELETE FROM quests WHERE id = ?1", params![quest_id]).ok();
            true
        } else {
            false
        }
    }

    pub fn update_entity_position(&mut self, id: u64, x: f32, z: f32) {
        if let Some(entity) = self.entities.get_mut(&id) {
            entity.data.x = x;
            entity.data.z = z;
            db_save_entity(&self.db, id, entity);
        }
    }

    pub fn all_entity_data(&self) -> Vec<EntityData> {
        self.entities.values().map(|e| e.data.clone()).collect()
    }

    pub fn all_structure_data(&self) -> Vec<StructureData> {
        self.structures.values().map(|s| s.data.clone()).collect()
    }

    pub fn all_quest_data(&self) -> Vec<QuestData> {
        self.quests.values().cloned().collect()
    }

    pub fn save_conversation(&self, player: &str, npc_id: u64, messages: &[crate::ai::Message]) {
        let key = format!("{}:{}", player, npc_id);
        let json = serde_json::to_string(messages).unwrap_or_default();
        self.db.execute(
            "INSERT OR REPLACE INTO conversations (id, data) VALUES (?1, ?2)",
            params![key, json],
        ).ok();
    }

    pub fn load_conversation(&self, player: &str, npc_id: u64) -> Vec<crate::ai::Message> {
        let key = format!("{}:{}", player, npc_id);
        self.db.query_row(
            "SELECT data FROM conversations WHERE id = ?1",
            params![key],
            |row| {
                let json: String = row.get(0)?;
                Ok(serde_json::from_str(&json).unwrap_or_default())
            },
        ).unwrap_or_default()
    }

    pub fn world_context_for_ai(&self) -> String {
        let entity_list: Vec<String> = self.entities.values()
            .map(|e| format!("- {} (id:{}, kind:{}) at ({:.0}, {:.0})", e.data.name, e.data.id, e.data.kind, e.data.x, e.data.z))
            .collect();

        let structure_list: Vec<String> = self.structures.values()
            .map(|s| format!("- {} (id:{}, kind:{}) at ({:.0}, {:.0})", s.data.name, s.data.id, s.data.kind, s.data.x, s.data.z))
            .collect();

        let quest_list: Vec<String> = self.quests.values()
            .map(|q| format!("- {} ({}): {}", q.name, q.id, q.description))
            .collect();

        format!(
            "WORLD STATE:\nEntities:\n{}\nStructures:\n{}\nActive Quests:\n{}",
            if entity_list.is_empty() { "  (none)".into() } else { entity_list.join("\n") },
            if structure_list.is_empty() { "  (none)".into() } else { structure_list.join("\n") },
            if quest_list.is_empty() { "  (none)".into() } else { quest_list.join("\n") },
        )
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct EntityRow {
    data: EntityData,
    home_x: f32,
    home_z: f32,
    wander_radius: f32,
    personality: Vec<String>,
    description: String,
}

fn init_tables(db: &Connection) {
    db.execute_batch("
        CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS entities (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS structures (id INTEGER PRIMARY KEY, data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS quests (id TEXT PRIMARY KEY, data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS conversations (id TEXT PRIMARY KEY, data TEXT NOT NULL);
    ").expect("Failed to create tables");
}

fn save_meta(db: &Connection, key: &str, value: &str) {
    db.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
        params![key, value],
    ).ok();
}

fn load_meta(db: &Connection, key: &str) -> Option<String> {
    db.query_row(
        "SELECT value FROM meta WHERE key = ?1",
        params![key],
        |row| row.get(0),
    ).ok()
}

fn db_save_entity(db: &Connection, id: u64, entity: &WorldEntity) {
    let row = EntityRow {
        data: entity.data.clone(),
        home_x: entity.home_x,
        home_z: entity.home_z,
        wander_radius: entity.wander_radius,
        personality: entity.personality.clone(),
        description: entity.description.clone(),
    };
    let json = serde_json::to_string(&row).unwrap();
    db.execute(
        "INSERT OR REPLACE INTO entities (id, data) VALUES (?1, ?2)",
        params![id, json],
    ).ok();
}

fn db_save_structure(db: &Connection, id: u64, data: &StructureData) {
    let json = serde_json::to_string(data).unwrap();
    db.execute(
        "INSERT OR REPLACE INTO structures (id, data) VALUES (?1, ?2)",
        params![id, json],
    ).ok();
}

fn db_save_quest(db: &Connection, quest: &QuestData) {
    let json = serde_json::to_string(quest).unwrap();
    db.execute(
        "INSERT OR REPLACE INTO quests (id, data) VALUES (?1, ?2)",
        params![quest.id, json],
    ).ok();
}
