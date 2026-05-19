use hapen_common::blueprint::WorldBlueprint;
use std::env;
use std::path::PathBuf;

pub fn load_blueprint() -> Option<WorldBlueprint> {
    let args: Vec<String> = env::args().collect();

    if let Some(pos) = args.iter().position(|a| a == "--world") {
        if let Some(path) = args.get(pos + 1) {
            return load_world_pack(path);
        }
    }

    if let Some(pos) = args.iter().position(|a| a == "--blueprint") {
        if let Some(path) = args.get(pos + 1) {
            return load_from_file(path);
        }
    }

    if let Some(pos) = args.iter().position(|a| a == "--generate") {
        let prompt = args.get(pos + 1).map(|s| s.as_str()).unwrap_or("a beautiful open world");
        return generate_with_ai(prompt);
    }

    let default_pack = PathBuf::from("worlds/default");
    if default_pack.is_dir() {
        return load_world_pack(default_pack.to_str().unwrap());
    }

    let default_json = PathBuf::from("world.json");
    if default_json.exists() {
        return load_from_file(default_json.to_str().unwrap());
    }

    println!("[Hapen] No world loaded — using default procedural world");
    println!("[Hapen] Usage:");
    println!("  --world <folder>         Load a world pack folder");
    println!("  --blueprint <file.json>  Load a single blueprint JSON");
    println!("  --generate \"prompt\"      Generate world via AI (needs OPENROUTER_API_KEY)");
    None
}

fn load_world_pack(path: &str) -> Option<WorldBlueprint> {
    let pack_dir = PathBuf::from(path);
    println!("[Hapen] Loading world pack: {path}");

    match hapen_common::load_world_pack(&pack_dir) {
        Ok(result) => {
            println!("[Hapen] World: {}", result.blueprint.meta.name);
            println!("[Hapen] Loaded {} files:", result.loaded_files.len());
            for f in &result.loaded_files {
                println!("  + {f}");
            }
            if !result.errors.is_empty() {
                eprintln!("[Hapen] {} errors:", result.errors.len());
                for e in &result.errors {
                    eprintln!("  ! {e}");
                }
            }
            let bp = &result.blueprint;
            println!("[Hapen] Entities: {}, Flora: {}, Items: {}, Structures: {}",
                bp.entities.len(), bp.flora.len(), bp.items.len(), bp.structures.len());
            Some(result.blueprint)
        }
        Err(e) => {
            eprintln!("[Hapen] Failed to load world pack: {e}");
            None
        }
    }
}

fn load_from_file(path: &str) -> Option<WorldBlueprint> {
    println!("[Hapen] Loading blueprint from: {path}");
    match std::fs::read_to_string(path) {
        Ok(json) => match serde_json::from_str::<WorldBlueprint>(&json) {
            Ok(bp) => {
                println!("[Hapen] Blueprint loaded: {}", bp.meta.name);
                Some(bp)
            }
            Err(e) => {
                eprintln!("[Hapen] Failed to parse blueprint: {e}");
                None
            }
        },
        Err(e) => {
            eprintln!("[Hapen] Failed to read file: {e}");
            None
        }
    }
}

fn generate_with_ai(prompt: &str) -> Option<WorldBlueprint> {
    let api_key = match std::env::var("OPENROUTER_API_KEY") {
        Ok(key) => key,
        Err(_) => {
            eprintln!("[Hapen] OPENROUTER_API_KEY not set");
            eprintln!("[Hapen] Get your key at https://openrouter.ai/keys");
            return None;
        }
    };

    println!("[Hapen] Generating world from: \"{prompt}\"");
    println!("[Hapen] Calling AI via OpenRouter...");

    let rt = tokio::runtime::Runtime::new().ok()?;
    let result = rt.block_on(async {
        let model = std::env::var("HAPEN_AI_MODEL")
            .unwrap_or_else(|_| "anthropic/claude-sonnet-4-20250514".into());

        let client = hapen_ai::OpenRouterClient::new(api_key).with_model(model);
        let user_prompt = hapen_ai::WorldPrompt::from_user_input(prompt);
        client.generate_world(&user_prompt).await
    });

    match result {
        Ok(bp) => {
            println!("[Hapen] World generated: {}", bp.meta.name);

            if let Ok(json) = serde_json::to_string_pretty(&bp) {
                let out_path = "world_generated.json";
                if std::fs::write(out_path, &json).is_ok() {
                    println!("[Hapen] Blueprint saved to {out_path}");
                }
            }

            Some(bp)
        }
        Err(e) => {
            eprintln!("[Hapen] AI generation failed: {e}");
            None
        }
    }
}
