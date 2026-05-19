use hapen_common::WorldBlueprint;
use serde::{Deserialize, Serialize};

pub struct OpenRouterClient {
    http: reqwest::Client,
    api_key: String,
    model: String,
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<Message>,
    temperature: f32,
    max_tokens: u32,
    response_format: ResponseFormat,
}

#[derive(Serialize)]
struct ResponseFormat {
    r#type: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Message {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: MessageContent,
}

#[derive(Deserialize)]
struct MessageContent {
    content: String,
}

impl OpenRouterClient {
    pub fn new(api_key: String) -> Self {
        Self {
            http: reqwest::Client::new(),
            api_key,
            model: "anthropic/claude-sonnet-4-20250514".into(),
        }
    }

    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = model.into();
        self
    }

    pub async fn generate_world(
        &self,
        user_prompt: &str,
    ) -> Result<WorldBlueprint, Box<dyn std::error::Error + Send + Sync>> {
        let system = crate::prompt::build_system_prompt();

        let request = ChatRequest {
            model: self.model.clone(),
            messages: vec![
                Message {
                    role: "system".into(),
                    content: system,
                },
                Message {
                    role: "user".into(),
                    content: user_prompt.to_string(),
                },
            ],
            temperature: 0.8,
            max_tokens: 4096,
            response_format: ResponseFormat {
                r#type: "json_object".into(),
            },
        };

        let response = self
            .http
            .post("https://openrouter.ai/api/v1/chat/completions")
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(format!("OpenRouter API error {status}: {body}").into());
        }

        let chat_response: ChatResponse = response.json().await?;
        let content = &chat_response.choices[0].message.content;

        let blueprint: WorldBlueprint = serde_json::from_str(content)?;
        Ok(blueprint)
    }
}
