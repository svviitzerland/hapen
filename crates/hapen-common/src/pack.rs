use crate::blueprint::*;
use std::path::Path;

#[derive(Debug)]
pub struct PackLoadResult {
    pub blueprint: WorldBlueprint,
    pub loaded_files: Vec<String>,
    pub errors: Vec<String>,
}

pub fn load_world_pack(pack_dir: &Path) -> Result<PackLoadResult, String> {
    if !pack_dir.is_dir() {
        return Err(format!("Not a directory: {}", pack_dir.display()));
    }

    let mut loaded = Vec::new();
    let mut errors = Vec::new();

    let world_file = pack_dir.join("world.toml");
    let (meta, style, atmosphere) = if world_file.exists() {
        match load_world_toml(&world_file) {
            Ok((m, s, a)) => {
                loaded.push("world.toml".into());
                (m, s, a)
            }
            Err(e) => {
                errors.push(format!("world.toml: {e}"));
                (default_meta(pack_dir), StyleDef::default(), AtmosphereDef::default())
            }
        }
    } else {
        (default_meta(pack_dir), StyleDef::default(), AtmosphereDef::default())
    };

    let terrain_file = pack_dir.join("terrain.toml");
    let terrain = if terrain_file.exists() {
        match load_toml_file::<TerrainDef>(&terrain_file) {
            Ok(t) => { loaded.push("terrain.toml".into()); t }
            Err(e) => { errors.push(format!("terrain.toml: {e}")); TerrainDef::default() }
        }
    } else {
        TerrainDef::default()
    };

    let rules_file = pack_dir.join("rules.toml");
    let rules = if rules_file.exists() {
        match load_toml_file::<GameRules>(&rules_file) {
            Ok(r) => { loaded.push("rules.toml".into()); r }
            Err(e) => { errors.push(format!("rules.toml: {e}")); GameRules::default() }
        }
    } else {
        GameRules::default()
    };

    let entities = load_folder::<EntityDef>(pack_dir, "entities", &mut loaded, &mut errors);
    let flora = load_folder::<FloraDef>(pack_dir, "flora", &mut loaded, &mut errors);
    let items = load_folder::<ItemDef>(pack_dir, "items", &mut loaded, &mut errors);
    let structures = load_folder::<StructureDef>(pack_dir, "structures", &mut loaded, &mut errors);
    let quests = load_folder::<QuestDef>(pack_dir, "quests", &mut loaded, &mut errors);

    let blueprint = WorldBlueprint {
        meta,
        style,
        terrain,
        atmosphere,
        rules,
        entities,
        flora,
        items,
        structures,
        quests,
    };

    Ok(PackLoadResult {
        blueprint,
        loaded_files: loaded,
        errors,
    })
}

fn load_folder<T: serde::de::DeserializeOwned>(
    pack_dir: &Path,
    folder: &str,
    loaded: &mut Vec<String>,
    errors: &mut Vec<String>,
) -> Vec<T> {
    let dir = pack_dir.join(folder);
    if !dir.is_dir() {
        return Vec::new();
    }

    let mut items = Vec::new();
    let mut entries: Vec<_> = match std::fs::read_dir(&dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).collect(),
        Err(e) => {
            errors.push(format!("{folder}/: {e}"));
            return items;
        }
    };
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext != "toml" && ext != "json" {
            continue;
        }

        let rel = format!("{folder}/{}", entry.file_name().to_string_lossy());
        match load_any_file::<T>(&path) {
            Ok(item) => {
                loaded.push(rel);
                items.push(item);
            }
            Err(e) => {
                errors.push(format!("{rel}: {e}"));
            }
        }
    }

    items
}

fn load_any_file<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("read error: {e}"))?;

    match path.extension().and_then(|e| e.to_str()) {
        Some("toml") => toml::from_str(&content).map_err(|e| format!("TOML parse: {e}")),
        Some("json") => serde_json::from_str(&content).map_err(|e| format!("JSON parse: {e}")),
        _ => Err("unknown file format".into()),
    }
}

fn load_toml_file<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("read error: {e}"))?;
    toml::from_str(&content).map_err(|e| format!("TOML parse: {e}"))
}

#[derive(serde::Deserialize)]
struct WorldToml {
    #[serde(default)]
    meta: Option<WorldMeta>,
    #[serde(default)]
    style: Option<StyleDef>,
    #[serde(default)]
    atmosphere: Option<AtmosphereDef>,
}

fn load_world_toml(path: &Path) -> Result<(WorldMeta, StyleDef, AtmosphereDef), String> {
    let w: WorldToml = load_toml_file(path)?;
    Ok((
        w.meta.unwrap_or_else(|| default_meta(path.parent().unwrap())),
        w.style.unwrap_or_default(),
        w.atmosphere.unwrap_or_default(),
    ))
}

fn default_meta(pack_dir: &Path) -> WorldMeta {
    let name = pack_dir
        .file_name()
        .map(|n| n.to_string_lossy().replace('_', " "))
        .unwrap_or_else(|| "Unnamed World".into());
    WorldMeta {
        name,
        description: String::new(),
        tags: vec![],
    }
}

impl Default for StyleDef {
    fn default() -> Self {
        Self {
            aesthetic: "stylized".into(),
            saturation: 1.0,
            contrast: 1.0,
            outline: 0.0,
            palette: vec![],
            shader_hints: vec![],
        }
    }
}

impl Default for AtmosphereDef {
    fn default() -> Self {
        Self {
            time_of_day: 12.0,
            weather: "clear".into(),
            sky_top: None,
            sky_horizon: None,
            sun_color: None,
            sun_intensity: 15000.0,
            fog_density: 0.0,
            fog_color: None,
            wind_speed: 0.0,
            wind_direction: 0.0,
            particles: vec![],
        }
    }
}

impl Default for TerrainDef {
    fn default() -> Self {
        Self {
            base: "rolling_hills".into(),
            height_scale: 30.0,
            roughness: 0.5,
            vegetation_density: 0.5,
            water_level: 0.0,
            surface_colors: SurfaceColors::default(),
            features: vec![],
        }
    }
}
