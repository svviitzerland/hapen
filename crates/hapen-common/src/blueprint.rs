use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldBlueprint {
    pub meta: WorldMeta,
    pub style: StyleDef,
    pub terrain: TerrainDef,
    pub atmosphere: AtmosphereDef,
    #[serde(default)]
    pub rules: GameRules,
    #[serde(default)]
    pub entities: Vec<EntityDef>,
    #[serde(default)]
    pub flora: Vec<FloraDef>,
    #[serde(default)]
    pub items: Vec<ItemDef>,
    #[serde(default)]
    pub structures: Vec<StructureDef>,
    #[serde(default)]
    pub quests: Vec<QuestDef>,
}

// --- Meta ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldMeta {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

// --- Visual Style (realistic, anime, pixel-art, etc.) ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyleDef {
    pub aesthetic: String,
    #[serde(default = "default_one")]
    pub saturation: f32,
    #[serde(default = "default_one")]
    pub contrast: f32,
    #[serde(default)]
    pub outline: f32,
    #[serde(default)]
    pub palette: Vec<ColorRGBA>,
    #[serde(default)]
    pub shader_hints: Vec<String>,
}

// --- Terrain ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerrainDef {
    pub base: String,
    #[serde(default = "default_height_scale")]
    pub height_scale: f32,
    #[serde(default = "default_half")]
    pub roughness: f32,
    #[serde(default = "default_half")]
    pub vegetation_density: f32,
    #[serde(default)]
    pub water_level: f32,
    #[serde(default)]
    pub surface_colors: SurfaceColors,
    #[serde(default)]
    pub features: Vec<TerrainFeature>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SurfaceColors {
    #[serde(default)]
    pub low: Option<ColorRGBA>,
    #[serde(default)]
    pub mid: Option<ColorRGBA>,
    #[serde(default)]
    pub high: Option<ColorRGBA>,
    #[serde(default)]
    pub peak: Option<ColorRGBA>,
    #[serde(default)]
    pub water: Option<ColorRGBA>,
}

impl SurfaceColors {
    pub fn has_any(&self) -> bool {
        self.low.is_some() || self.mid.is_some() || self.high.is_some() || self.peak.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerrainFeature {
    pub kind: String,
    #[serde(default = "default_half")]
    pub frequency: f32,
    #[serde(default = "default_one")]
    pub scale: f32,
    #[serde(default)]
    pub params: HashMap<String, f32>,
}

// --- Atmosphere ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtmosphereDef {
    #[serde(default = "default_noon")]
    pub time_of_day: f32,
    #[serde(default = "default_weather")]
    pub weather: String,
    #[serde(default)]
    pub sky_top: Option<ColorRGBA>,
    #[serde(default)]
    pub sky_horizon: Option<ColorRGBA>,
    #[serde(default)]
    pub sun_color: Option<ColorRGBA>,
    #[serde(default = "default_sun_intensity")]
    pub sun_intensity: f32,
    #[serde(default)]
    pub fog_density: f32,
    #[serde(default)]
    pub fog_color: Option<ColorRGBA>,
    #[serde(default)]
    pub wind_speed: f32,
    #[serde(default)]
    pub wind_direction: f32,
    #[serde(default)]
    pub particles: Vec<ParticleDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParticleDef {
    pub kind: String,
    #[serde(default = "default_half")]
    pub density: f32,
    #[serde(default)]
    pub color: Option<ColorRGBA>,
    #[serde(default = "default_one")]
    pub size: f32,
    #[serde(default = "default_one")]
    pub speed: f32,
}

// --- Entity (characters, creatures, NPCs, objects) ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityDef {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub body: BodyDef,
    #[serde(default)]
    pub face: FaceDef,
    #[serde(default)]
    pub hair: HairDef,
    #[serde(default)]
    pub skin: SkinDef,
    #[serde(default)]
    pub clothing: Vec<ClothingDef>,
    #[serde(default)]
    pub accessories: Vec<AccessoryDef>,
    #[serde(default)]
    pub behavior: BehaviorDef,
    #[serde(default)]
    pub dialogues: Vec<DialogueNode>,
    #[serde(default)]
    pub marker: MarkerDef,
    #[serde(default)]
    pub locations: Vec<SpawnLocation>,
    #[serde(default)]
    pub spawn: SpawnRules,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpawnLocation {
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub z: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BodyDef {
    #[serde(default = "default_body_height")]
    pub height: f32,
    #[serde(default = "default_build")]
    pub build: String,
    #[serde(default = "default_one")]
    pub head_ratio: f32,
    #[serde(default = "default_one")]
    pub limb_ratio: f32,
    #[serde(default = "default_one")]
    pub shoulder_width: f32,
}

impl Default for BodyDef {
    fn default() -> Self {
        Self {
            height: 1.75,
            build: "average".into(),
            head_ratio: 1.0,
            limb_ratio: 1.0,
            shoulder_width: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaceDef {
    #[serde(default = "default_face_shape")]
    pub shape: String,
    #[serde(default = "default_one")]
    pub eye_size: f32,
    #[serde(default)]
    pub eye_color: Option<ColorRGBA>,
    #[serde(default = "default_eye_shape")]
    pub eye_shape: String,
    #[serde(default)]
    pub expression: String,
    #[serde(default)]
    pub features: Vec<String>,
}

impl Default for FaceDef {
    fn default() -> Self {
        Self {
            shape: "oval".into(),
            eye_size: 1.0,
            eye_color: None,
            eye_shape: "almond".into(),
            expression: "neutral".into(),
            features: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HairDef {
    #[serde(default = "default_hair_style")]
    pub style: String,
    #[serde(default)]
    pub color: Option<ColorRGBA>,
    #[serde(default = "default_half")]
    pub length: f32,
}

impl Default for HairDef {
    fn default() -> Self {
        Self {
            style: "short".into(),
            color: None,
            length: 0.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinDef {
    #[serde(default = "default_skin_color")]
    pub color: ColorRGBA,
    #[serde(default = "default_skin_texture")]
    pub texture: String,
    #[serde(default = "default_skin_roughness")]
    pub roughness: f32,
}

impl Default for SkinDef {
    fn default() -> Self {
        Self {
            color: default_skin_color(),
            texture: "smooth".into(),
            roughness: 0.4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClothingDef {
    pub slot: String,
    pub name: String,
    #[serde(default)]
    pub material: String,
    #[serde(default = "default_clothing_color")]
    pub color_primary: ColorRGBA,
    #[serde(default)]
    pub color_secondary: Option<ColorRGBA>,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub coverage: f32,
    #[serde(default = "default_half")]
    pub roughness: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessoryDef {
    pub name: String,
    #[serde(default)]
    pub slot: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub color: Option<ColorRGBA>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BehaviorDef {
    #[serde(default = "default_ai_type")]
    pub ai_type: String,
    #[serde(default)]
    pub movement: String,
    #[serde(default)]
    pub interaction: String,
    #[serde(default)]
    pub dialogue_style: String,
    #[serde(default)]
    pub personality: Vec<String>,
}

impl Default for BehaviorDef {
    fn default() -> Self {
        Self {
            ai_type: "passive".into(),
            movement: "wander".into(),
            interaction: "none".into(),
            dialogue_style: String::new(),
            personality: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkerDef {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_marker_color")]
    pub color: ColorRGBA,
    #[serde(default = "default_marker_color")]
    pub emissive: ColorRGBA,
    #[serde(default = "default_marker_size")]
    pub size: f32,
    #[serde(default = "default_marker_offset")]
    pub offset_y: f32,
    #[serde(default = "default_marker_roughness")]
    pub roughness: f32,
}

impl Default for MarkerDef {
    fn default() -> Self {
        Self {
            enabled: true,
            color: default_marker_color(),
            emissive: default_marker_color(),
            size: 0.12,
            offset_y: 0.5,
            roughness: 0.1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpawnRules {
    #[serde(default = "default_one")]
    pub density: f32,
    #[serde(default)]
    pub biomes: Vec<String>,
    #[serde(default = "default_group_min")]
    pub group_min: u32,
    #[serde(default = "default_group_max")]
    pub group_max: u32,
    #[serde(default = "default_time_any")]
    pub time: String,
}

impl Default for SpawnRules {
    fn default() -> Self {
        Self {
            density: 1.0,
            biomes: vec![],
            group_min: 1,
            group_max: 3,
            time: "any".into(),
        }
    }
}

// --- Structures ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructureDef {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub style: String,
    #[serde(default = "default_structure_size")]
    pub size: [f32; 3],
    #[serde(default)]
    pub material: String,
    #[serde(default = "default_structure_color")]
    pub color: ColorRGBA,
    #[serde(default = "default_structure_roughness")]
    pub roughness: f32,
    #[serde(default = "default_structure_roof_color")]
    pub roof_color: ColorRGBA,
    #[serde(default = "default_structure_roughness")]
    pub roof_roughness: f32,
    #[serde(default)]
    pub details: Vec<String>,
    #[serde(default)]
    pub spawn: SpawnRules,
}

// --- Flora (trees, grass, flowers, mushrooms, etc.) ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloraDef {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub shape: FloraShape,
    #[serde(default)]
    pub colors: FloraColors,
    #[serde(default)]
    pub sway: f32,
    #[serde(default)]
    pub spawn: SpawnRules,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloraShape {
    #[serde(default = "default_one")]
    pub height: f32,
    #[serde(default = "default_half")]
    pub radius: f32,
    #[serde(default = "default_flora_form")]
    pub form: String,
    #[serde(default)]
    pub variations: u32,
}

impl Default for FloraShape {
    fn default() -> Self {
        Self {
            height: 1.0,
            radius: 0.5,
            form: "bush".into(),
            variations: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloraColors {
    #[serde(default = "default_trunk_color")]
    pub trunk: ColorRGBA,
    #[serde(default = "default_half")]
    pub trunk_roughness: f32,
    #[serde(default = "default_leaves_color")]
    pub leaves: ColorRGBA,
    #[serde(default = "default_half")]
    pub leaves_roughness: f32,
    #[serde(default = "default_flower_color")]
    pub flower: ColorRGBA,
    #[serde(default = "default_flower_roughness")]
    pub flower_roughness: f32,
    #[serde(default)]
    pub detail: Option<ColorRGBA>,
}

impl Default for FloraColors {
    fn default() -> Self {
        Self {
            trunk: default_trunk_color(),
            trunk_roughness: 0.5,
            leaves: default_leaves_color(),
            leaves_roughness: 0.5,
            flower: default_flower_color(),
            flower_roughness: 0.4,
            detail: None,
        }
    }
}

// --- Items (weapons, tools, consumables, etc.) ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemDef {
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub slot: String,
    #[serde(default)]
    pub rarity: String,
    #[serde(default)]
    pub visual: ItemVisual,
    #[serde(default)]
    pub stats: HashMap<String, f32>,
    #[serde(default)]
    pub effects: Vec<String>,
    #[serde(default)]
    pub loot: LootRules,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemVisual {
    #[serde(default = "default_item_shape")]
    pub shape: String,
    #[serde(default)]
    pub size: [f32; 3],
    #[serde(default)]
    pub material: String,
    #[serde(default)]
    pub color_primary: Option<ColorRGBA>,
    #[serde(default)]
    pub color_secondary: Option<ColorRGBA>,
    #[serde(default)]
    pub glow: Option<ColorRGBA>,
    #[serde(default)]
    pub detail: String,
}

impl Default for ItemVisual {
    fn default() -> Self {
        Self {
            shape: "box".into(),
            size: [0.3, 0.3, 0.3],
            material: "wood".into(),
            color_primary: None,
            color_secondary: None,
            glow: None,
            detail: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LootRules {
    #[serde(default = "default_half")]
    pub drop_chance: f32,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub biomes: Vec<String>,
}

impl Default for LootRules {
    fn default() -> Self {
        Self {
            drop_chance: 0.5,
            sources: vec![],
            biomes: vec![],
        }
    }
}

// --- Game Rules (defines what systems are active) ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameRules {
    #[serde(default)]
    pub player: PlayerRules,
    #[serde(default)]
    pub combat: CombatRules,
    #[serde(default)]
    pub death: DeathRules,
    #[serde(default)]
    pub progression: ProgressionRules,
    #[serde(default)]
    pub hud: HudRules,
}

impl Default for GameRules {
    fn default() -> Self {
        Self {
            player: PlayerRules::default(),
            combat: CombatRules::default(),
            death: DeathRules::default(),
            progression: ProgressionRules::default(),
            hud: HudRules::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerRules {
    #[serde(default = "default_100")]
    pub max_health: f32,
    #[serde(default = "default_100")]
    pub max_stamina: f32,
    #[serde(default = "default_true")]
    pub fall_damage: bool,
    #[serde(default = "default_true")]
    pub can_sprint: bool,
    #[serde(default = "default_true")]
    pub can_jump: bool,
    #[serde(default)]
    pub inventory_slots: u32,
}

impl Default for PlayerRules {
    fn default() -> Self {
        Self {
            max_health: 100.0,
            max_stamina: 100.0,
            fall_damage: true,
            can_sprint: true,
            can_jump: true,
            inventory_slots: 20,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatRules {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub friendly_fire: bool,
    #[serde(default = "default_true")]
    pub damage_numbers: bool,
    #[serde(default = "default_one")]
    pub damage_multiplier: f32,
}

impl Default for CombatRules {
    fn default() -> Self {
        Self {
            enabled: true,
            friendly_fire: false,
            damage_numbers: true,
            damage_multiplier: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeathRules {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_respawn_delay")]
    pub respawn_delay: f32,
    #[serde(default = "default_respawn_mode")]
    pub respawn_at: String,
    #[serde(default)]
    pub drop_items: bool,
    #[serde(default)]
    pub lose_xp: bool,
}

impl Default for DeathRules {
    fn default() -> Self {
        Self {
            enabled: true,
            respawn_delay: 3.0,
            respawn_at: "spawn_point".into(),
            drop_items: false,
            lose_xp: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressionRules {
    #[serde(default = "default_true")]
    pub xp_enabled: bool,
    #[serde(default = "default_level_cap")]
    pub level_cap: u32,
    #[serde(default = "default_xp_curve")]
    pub xp_per_level: f32,
}

impl Default for ProgressionRules {
    fn default() -> Self {
        Self {
            xp_enabled: true,
            level_cap: 50,
            xp_per_level: 100.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HudRules {
    #[serde(default = "default_true")]
    pub show_health: bool,
    #[serde(default = "default_true")]
    pub show_stamina: bool,
    #[serde(default = "default_true")]
    pub show_crosshair: bool,
    #[serde(default = "default_true")]
    pub show_quest_tracker: bool,
    #[serde(default)]
    pub show_minimap: bool,
    #[serde(default = "default_true")]
    pub show_interact_prompt: bool,
}

impl Default for HudRules {
    fn default() -> Self {
        Self {
            show_health: true,
            show_stamina: true,
            show_crosshair: true,
            show_quest_tracker: true,
            show_minimap: false,
            show_interact_prompt: true,
        }
    }
}

// --- Dialogue ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DialogueNode {
    pub id: String,
    #[serde(default = "default_trigger_approach")]
    pub trigger: String,
    #[serde(default)]
    pub lines: Vec<DialogueLine>,
    #[serde(default)]
    pub options: Vec<DialogueOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DialogueLine {
    #[serde(default = "default_speaker_self")]
    pub speaker: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DialogueOption {
    pub text: String,
    #[serde(default)]
    pub next: String,
    #[serde(default)]
    pub action: String,
}

// --- Quests ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestDef {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub giver: String,
    #[serde(default)]
    pub level_required: u32,
    #[serde(default)]
    pub objectives: Vec<QuestObjective>,
    #[serde(default)]
    pub rewards: Vec<QuestReward>,
    #[serde(default)]
    pub dialogue_on_accept: String,
    #[serde(default)]
    pub dialogue_on_complete: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestObjective {
    pub kind: String,
    #[serde(default)]
    pub target: String,
    #[serde(default = "default_objective_count")]
    pub count: u32,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestReward {
    pub kind: String,
    #[serde(default)]
    pub item: String,
    #[serde(default = "default_one_u32")]
    pub count: u32,
    #[serde(default)]
    pub xp: u32,
}

// --- Shared types ---

pub type ColorRGBA = [f32; 4];

// --- Default value helpers ---

fn default_one() -> f32 { 1.0 }
fn default_half() -> f32 { 0.5 }
fn default_noon() -> f32 { 12.0 }
fn default_weather() -> String { "clear".into() }
fn default_sun_intensity() -> f32 { 15000.0 }
fn default_height_scale() -> f32 { 30.0 }
fn default_body_height() -> f32 { 1.75 }
fn default_build() -> String { "average".into() }
fn default_face_shape() -> String { "oval".into() }
fn default_eye_shape() -> String { "almond".into() }
fn default_hair_style() -> String { "short".into() }
fn default_skin_texture() -> String { "smooth".into() }
fn default_ai_type() -> String { "passive".into() }
fn default_group_min() -> u32 { 1 }
fn default_group_max() -> u32 { 3 }
fn default_time_any() -> String { "any".into() }
fn default_structure_size() -> [f32; 3] { [10.0, 5.0, 10.0] }
fn default_flora_form() -> String { "bush".into() }
fn default_item_shape() -> String { "box".into() }
fn default_100() -> f32 { 100.0 }
fn default_true() -> bool { true }
fn default_respawn_delay() -> f32 { 3.0 }
fn default_respawn_mode() -> String { "spawn_point".into() }
fn default_level_cap() -> u32 { 50 }
fn default_xp_curve() -> f32 { 100.0 }
fn default_trigger_approach() -> String { "approach".into() }
fn default_speaker_self() -> String { "self".into() }
fn default_objective_count() -> u32 { 1 }
fn default_one_u32() -> u32 { 1 }

fn default_trunk_color() -> ColorRGBA { [0.45, 0.32, 0.2, 1.0] }
fn default_leaves_color() -> ColorRGBA { [0.3, 0.55, 0.2, 1.0] }
fn default_flower_color() -> ColorRGBA { [0.9, 0.7, 0.2, 1.0] }
fn default_flower_roughness() -> f32 { 0.4 }
fn default_skin_color() -> ColorRGBA { [0.85, 0.7, 0.55, 1.0] }
fn default_skin_roughness() -> f32 { 0.4 }
fn default_clothing_color() -> ColorRGBA { [0.7, 0.65, 0.6, 1.0] }
fn default_structure_color() -> ColorRGBA { [0.55, 0.5, 0.45, 1.0] }
fn default_structure_roughness() -> f32 { 0.7 }
fn default_structure_roof_color() -> ColorRGBA { [0.4, 0.35, 0.3, 1.0] }
fn default_marker_color() -> ColorRGBA { [1.0, 0.85, 0.0, 1.0] }
fn default_marker_size() -> f32 { 0.12 }
fn default_marker_offset() -> f32 { 0.5 }
fn default_marker_roughness() -> f32 { 0.1 }
