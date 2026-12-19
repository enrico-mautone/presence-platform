use serde::{Deserialize, Serialize};

use crate::engine::LlmRequestContext;
use crate::error::{PresenceError, Result};

/// Il punteggio e il feedback socratico su un singolo asse di valutazione.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AxisScore {
    pub axis: String,
    /// Punteggio normalizzato (da 1 a 10).
    pub score: u8,
    /// Breve osservazione diagnostica (mai una riscrittura del testo).
    pub feedback: String,
}

/// Risultato strutturato della Valutazione Socratica (Ctrl+A).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RadarEvaluation {
    pub scores: [AxisScore; 3],
    /// Una singola domanda maieutica per sbloccare il prossimo miglioramento dell'utente.
    pub socratic_nudge: String,
}

/// Risposta testuale a margine fornita da un DiagnosticTool (es. Refusi, Ritmo Mobile).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiagnosticFeedback {
    pub tool_id: String,
    pub panel_title: String,
    pub notes: String,
}

/// Contratto asincrono che ogni adapter LLM (Gemini, Claude, Ollama, Mock) deve implementare.
/// Essendo privo di dipendenze dal sistema operativo, funziona sia su Native che su WASM.
#[allow(async_fn_in_trait)]
pub trait LlmProvider {
    /// Invia un contesto di sistema e il contenuto utente all'LLM, restituendo la risposta grezza.
    async fn generate(&self, context: &LlmRequestContext) -> Result<String>;
}

impl RadarEvaluation {
    /// Parsa e valida la risposta JSON restituita dall'LLM per la valutazione radar.
    pub fn from_llm_response(raw_response: &str) -> Result<Self> {
        let trimmed = raw_response.trim();

        // Pulisce eventuali blocchi markdown ```json ... ``` o ``` ... ```
        let without_prefix = trimmed
            .strip_prefix("```json")
            .or_else(|| trimmed.strip_prefix("```"))
            .unwrap_or(trimmed);

        let cleaned = without_prefix
            .strip_suffix("```")
            .unwrap_or(without_prefix)
            .trim();

        let eval: RadarEvaluation = serde_json::from_str(cleaned).map_err(|e| {
            PresenceError::LlmProviderError(format!(
                "Risposta JSON non valida per RadarEvaluation: {}",
                e
            ))
        })?;

        // Validazione dominio: punteggi compresi tra 1 e 10
        for item in &eval.scores {
            if item.score == 0 || item.score > 10 {
                return Err(PresenceError::LlmProviderError(format!(
                    "Punteggio fuori scala (1-10) per l'asse '{}': {}",
                    item.axis, item.score
                )));
            }
        }

        Ok(eval)
    }
}

/// Provider fittizio per testare i flussi socratici e diagnostici senza rete.
#[cfg(any(test, feature = "test-utils"))]
#[derive(Debug, Clone)]
pub struct MockLlmProvider {
    pub canned_response: String,
}

#[cfg(any(test, feature = "test-utils"))]
impl MockLlmProvider {
    pub fn new(response: impl Into<String>) -> Self {
        Self {
            canned_response: response.into(),
        }
    }
}

#[cfg(any(test, feature = "test-utils"))]
impl LlmProvider for MockLlmProvider {
    async fn generate(&self, _context: &LlmRequestContext) -> Result<String> {
        Ok(self.canned_response.clone())
    }
}
