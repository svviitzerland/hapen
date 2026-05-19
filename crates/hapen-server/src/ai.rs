use serde::{Deserialize, Serialize};

pub enum AiClient {
    OpenRouter(ProviderClient),
    Gemini(ProviderClient),
}

pub struct ProviderClient {
    http: reqwest::Client,
    api_key: String,
    model: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Message {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiResponse {
    pub dialogue: String,
    #[serde(default)]
    pub actions: Vec<AiAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum AiAction {
    #[serde(rename = "spawn_structure")]
    SpawnStructure {
        name: String,
        kind: String,
        #[serde(default)]
        offset_x: f32,
        #[serde(default)]
        offset_z: f32,
        #[serde(default = "default_structure_size")]
        size: [f32; 3],
        #[serde(default = "default_structure_color")]
        color: [f32; 4],
        #[serde(default = "default_roof_color")]
        roof_color: [f32; 4],
    },
    #[serde(rename = "spawn_entity")]
    SpawnEntity {
        name: String,
        kind: String,
        #[serde(default)]
        offset_x: f32,
        #[serde(default)]
        offset_z: f32,
        #[serde(default)]
        description: String,
        #[serde(default = "default_skin")]
        skin_color: [f32; 4],
        #[serde(default = "default_shirt")]
        shirt_color: [f32; 4],
        #[serde(default = "default_pants")]
        pants_color: [f32; 4],
    },
    #[serde(rename = "create_quest")]
    CreateQuest {
        name: String,
        description: String,
        objectives: Vec<QuestObjectiveAi>,
        #[serde(default)]
        rewards: Vec<String>,
    },
    #[serde(rename = "despawn_entity")]
    DespawnEntity { id: u64 },
    #[serde(rename = "despawn_structure")]
    DespawnStructure { id: u64 },
    #[serde(rename = "complete_quest")]
    CompleteQuest {
        quest_id: String,
    },
    #[serde(rename = "npc_move")]
    NpcMove {
        #[serde(default)]
        x: f32,
        #[serde(default)]
        z: f32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestObjectiveAi {
    pub description: String,
    #[serde(default = "default_obj_kind")]
    pub kind: String,
    #[serde(default)]
    pub target: String,
    #[serde(default = "default_one")]
    pub count: u32,
}

fn default_structure_size() -> [f32; 3] { [8.0, 5.0, 8.0] }
fn default_structure_color() -> [f32; 4] { [0.6, 0.5, 0.4, 1.0] }
fn default_roof_color() -> [f32; 4] { [0.4, 0.3, 0.25, 1.0] }
fn default_skin() -> [f32; 4] { [0.8, 0.65, 0.5, 1.0] }
fn default_shirt() -> [f32; 4] { [0.5, 0.5, 0.6, 1.0] }
fn default_pants() -> [f32; 4] { [0.3, 0.3, 0.35, 1.0] }
fn default_obj_kind() -> String { "visit".into() }
fn default_one() -> u32 { 1 }

impl AiClient {
    pub fn from_env() -> Option<Self> {
        let provider = std::env::var("HAPEN_AI_PROVIDER")
            .unwrap_or_else(|_| {
                if std::env::var("GEMINI_API_KEY").is_ok() {
                    "gemini".into()
                } else {
                    "openrouter".into()
                }
            });

        match provider.to_lowercase().as_str() {
            "gemini" => {
                let key = std::env::var("GEMINI_API_KEY").ok()?;
                let model = std::env::var("HAPEN_AI_MODEL")
                    .unwrap_or_else(|_| "gemini-2.0-flash".into());
                println!("[Server] AI: Gemini ({model})");
                Some(AiClient::Gemini(ProviderClient {
                    http: reqwest::Client::new(),
                    api_key: key,
                    model,
                }))
            }
            "openrouter" | _ => {
                let key = std::env::var("OPENROUTER_API_KEY").ok()?;
                let model = std::env::var("HAPEN_AI_MODEL")
                    .unwrap_or_else(|_| "anthropic/claude-sonnet-4-20250514".into());
                println!("[Server] AI: OpenRouter ({model})");
                Some(AiClient::OpenRouter(ProviderClient {
                    http: reqwest::Client::new(),
                    api_key: key,
                    model,
                }))
            }
        }
    }

    pub async fn chat_with_actions(
        &self,
        messages: Vec<Message>,
    ) -> Result<AiResponse, Box<dyn std::error::Error + Send + Sync>> {
        let content = match self {
            AiClient::OpenRouter(c) => openrouter_call(c, messages).await?,
            AiClient::Gemini(c) => gemini_call(c, messages).await?,
        };

        let ai_response: AiResponse = serde_json::from_str(&content)
            .unwrap_or_else(|_| AiResponse {
                dialogue: content.clone(),
                actions: vec![],
            });

        Ok(ai_response)
    }
}

// --- OpenRouter (OpenAI-compatible) ---

#[derive(Serialize)]
struct OpenRouterRequest {
    model: String,
    messages: Vec<Message>,
    temperature: f32,
    max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<OpenRouterFormat>,
}

#[derive(Serialize)]
struct OpenRouterFormat {
    r#type: String,
}

#[derive(Deserialize)]
struct OpenRouterResponse {
    choices: Vec<OpenRouterChoice>,
}

#[derive(Deserialize)]
struct OpenRouterChoice {
    message: OpenRouterMsg,
}

#[derive(Deserialize)]
struct OpenRouterMsg {
    content: String,
}

async fn openrouter_call(
    c: &ProviderClient,
    messages: Vec<Message>,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let request = OpenRouterRequest {
        model: c.model.clone(),
        messages,
        temperature: 0.85,
        max_tokens: 1024,
        response_format: Some(OpenRouterFormat {
            r#type: "json_object".into(),
        }),
    };

    let response = c.http
        .post("https://openrouter.ai/api/v1/chat/completions")
        .header("Authorization", format!("Bearer {}", c.api_key))
        .json(&request)
        .send()
        .await?;

    let status = response.status();
    let body = response.text().await?;

    if !status.is_success() {
        return Err(format!("OpenRouter {status}: {}", &body[..body.len().min(300)]).into());
    }

    let parsed: OpenRouterResponse = match serde_json::from_str(&body) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[AI] OpenRouter parse error: {e}");
            eprintln!("[AI] Body: {}", &body[..body.len().min(500)]);
            return Err(format!("bad response: {e}").into());
        }
    };

    if parsed.choices.is_empty() {
        return Err("OpenRouter returned no choices".into());
    }

    Ok(parsed.choices[0].message.content.clone())
}

// --- Gemini ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GeminiRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    system_instruction: Option<GeminiContent>,
    contents: Vec<GeminiContent>,
    generation_config: GeminiConfig,
}

#[derive(Serialize)]
struct GeminiContent {
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<String>,
    parts: Vec<GeminiPart>,
}

#[derive(Serialize)]
struct GeminiPart {
    text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GeminiConfig {
    temperature: f32,
    max_output_tokens: u32,
    response_mime_type: String,
}

#[derive(Deserialize)]
struct GeminiResponse {
    candidates: Option<Vec<GeminiCandidate>>,
    #[serde(default)]
    error: Option<GeminiError>,
}

#[derive(Deserialize)]
struct GeminiCandidate {
    content: GeminiContentResp,
}

#[derive(Deserialize)]
struct GeminiContentResp {
    parts: Vec<GeminiPartResp>,
}

#[derive(Deserialize)]
struct GeminiPartResp {
    text: String,
}

#[derive(Deserialize)]
struct GeminiError {
    message: String,
}

async fn gemini_call(
    c: &ProviderClient,
    messages: Vec<Message>,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let mut system_instruction = None;
    let mut contents = Vec::new();

    for msg in &messages {
        match msg.role.as_str() {
            "system" => {
                system_instruction = Some(GeminiContent {
                    role: None,
                    parts: vec![GeminiPart { text: msg.content.clone() }],
                });
            }
            "assistant" => {
                contents.push(GeminiContent {
                    role: Some("model".into()),
                    parts: vec![GeminiPart { text: msg.content.clone() }],
                });
            }
            _ => {
                contents.push(GeminiContent {
                    role: Some("user".into()),
                    parts: vec![GeminiPart { text: msg.content.clone() }],
                });
            }
        }
    }

    let request = GeminiRequest {
        system_instruction,
        contents,
        generation_config: GeminiConfig {
            temperature: 0.85,
            max_output_tokens: 1024,
            response_mime_type: "application/json".into(),
        },
    };

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        c.model, c.api_key,
    );

    let response = c.http
        .post(&url)
        .json(&request)
        .send()
        .await?;

    let status = response.status();
    let body = response.text().await?;

    if !status.is_success() {
        eprintln!("[AI] Gemini {status}: {}", &body[..body.len().min(500)]);
        return Err(format!("Gemini {status}").into());
    }

    let parsed: GeminiResponse = match serde_json::from_str(&body) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[AI] Gemini parse error: {e}");
            eprintln!("[AI] Body: {}", &body[..body.len().min(500)]);
            return Err(format!("bad Gemini response: {e}").into());
        }
    };

    if let Some(err) = parsed.error {
        return Err(format!("Gemini error: {}", err.message).into());
    }

    let candidates = parsed.candidates.ok_or("Gemini returned no candidates")?;
    if candidates.is_empty() || candidates[0].content.parts.is_empty() {
        return Err("Gemini returned empty response".into());
    }

    Ok(candidates[0].content.parts[0].text.clone())
}
