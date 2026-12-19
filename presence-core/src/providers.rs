use reqwest::Client;
use serde_json::json;

use crate::engine::LlmRequestContext;
use crate::error::{PresenceError, Result};
use crate::llm::LlmProvider;

/// Helper interno per verificare lo status HTTP ed estrarre il body JSON in modo sicuro.
async fn send_and_parse(request: reqwest::RequestBuilder, provider_name: &str) -> Result<serde_json::Value> {
    let response = request
        .send()
        .await
        .map_err(|e| PresenceError::LlmProviderError(format!("{provider_name} network error: {e}")))?;

    let status = response.status();
    if !status.is_success() {
        let err_body = response.text().await.unwrap_or_default();
        return Err(PresenceError::LlmProviderError(format!(
            "{provider_name} HTTP {status}: {err_body}"
        )));
    }

    response
        .json::<serde_json::Value>()
        .await
        .map_err(|e| PresenceError::LlmProviderError(format!("{provider_name} JSON parse error: {e}")))
}

// ============================================================================
// 1. OLLAMA (Modelli Locali - es. http://localhost:11434)
// ============================================================================

#[derive(Debug, Clone)]
pub struct OllamaProvider {
    client: Client,
    base_url: String,
    model: String,
}

impl OllamaProvider {
    pub fn new(model: impl Into<String>) -> Self {
        Self {
            client: Client::new(),
            base_url: "http://localhost:11434".to_string(),
            model: model.into(),
        }
    }

    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into().trim_end_matches('/').to_string();
        self
    }
}

impl LlmProvider for OllamaProvider {
    async fn generate(&self, context: &LlmRequestContext) -> Result<String> {
        let url = format!("{}/api/chat", self.base_url);
        let body = json!({
            "model": self.model,
            "stream": false,
            "messages": [
                { "role": "system", "content": context.system_prompt },
                { "role": "user", "content": context.user_content }
            ]
        });

        let req = self.client.post(&url).json(&body);
        let data = send_and_parse(req, "Ollama").await?;

        data["message"]["content"]
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| PresenceError::LlmProviderError("Ollama: campo 'message.content' mancante".into()))
    }
}

// ============================================================================
// 2. GOOGLE GEMINI FLASH (BYOK)
// ============================================================================

#[derive(Debug, Clone)]
pub struct GeminiProvider {
    client: Client,
    api_key: String,
    model: String,
}

impl GeminiProvider {
    pub fn new(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            client: Client::new(),
            api_key: api_key.into(),
            model: model.into(),
        }
    }
}

impl LlmProvider for GeminiProvider {
    async fn generate(&self, context: &LlmRequestContext) -> Result<String> {
        let url = format!(
            "https://googleapis.com{}:generateContent?key={}",
            self.model, self.api_key
        );

        let body = json!({
            "systemInstruction": {
                "parts": [{ "text": context.system_prompt }]
            },
            "contents": [{
                "role": "user",
                "parts": [{ "text": context.user_content }]
            }]
        });

        let req = self.client.post(&url).json(&body);
        let data = send_and_parse(req, "Gemini").await?;

        data["candidates"][0]["content"]["parts"][0]["text"]
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| PresenceError::LlmProviderError("Gemini: testo risposta mancante".into()))
    }
}

// ============================================================================
// 3. ANTHROPIC CLAUDE (BYOK)
// ============================================================================

#[derive(Debug, Clone)]
pub struct ClaudeProvider {
    client: Client,
    api_key: String,
    model: String,
    max_tokens: u32,
}

impl ClaudeProvider {
    pub fn new(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            client: Client::new(),
            api_key: api_key.into(),
            model: model.into(),
            max_tokens: 1024,
        }
    }
}

impl LlmProvider for ClaudeProvider {
    async fn generate(&self, context: &LlmRequestContext) -> Result<String> {
        let url = "https://anthropic.com";
        let body = json!({
            "model": self.model,
            "max_tokens": self.max_tokens,
            "system": context.system_prompt,
            "messages": [
                { "role": "user", "content": context.user_content }
            ]
        });

        let req = self
            .client
            .post(url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&body);

        let data = send_and_parse(req, "Claude").await?;

        data["content"][0]["text"]
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| PresenceError::LlmProviderError("Claude: campo 'content[0].text' mancante".into()))
    }
}
