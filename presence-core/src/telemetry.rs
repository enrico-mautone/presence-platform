use std::collections::HashMap;
use serde::{Deserialize, Serialize};

/// Valore tipizzato per metriche specifiche di una singola Cartridge (mappato su JSONB).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum MetricValue {
    Count(u64),
    Ratio(f64),
    Flag(bool),
}

/// Telemetria 100% anonima della singola sessione.
/// Non contiene testo utente, né identificativi persistenti (GDPR-free by design).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SessionTelemetry {
    pub cartridge_slug: String,
    pub cartridge_version: String,
    pub domain: String,

    // --- METRICHE UNIVERSALI ---
    pub typed_chars: usize,
    pub pasted_chars: usize,
    pub paste_blocked_count: u32,
    pub max_phase_reached: usize,
    pub evaluation_count: u32,
    /// Storico dei soli punteggi numerici sugli assi radar (es. [[6,5,7], [8,7,9]])
    pub radar_score_history: Vec<[u8; 3]>,
    /// Conteggio dinamico per ogni diagnostic_tool usato (chiave = tool.id)
    pub diagnostic_tool_uses: HashMap<String, u32>,

    // --- METRICHE SPECIFICHE DELLA CARTRIDGE ---
    pub domain_metrics: HashMap<String, MetricValue>,
}

impl SessionTelemetry {
    pub fn new(slug: impl Into<String>, version: impl Into<String>, domain: impl Into<String>) -> Self {
        Self {
            cartridge_slug: slug.into(),
            cartridge_version: version.into(),
            domain: domain.into(),
            typed_chars: 0,
            pasted_chars: 0,
            paste_blocked_count: 0,
            max_phase_reached: 0,
            evaluation_count: 0,
            radar_score_history: Vec::new(),
            diagnostic_tool_uses: HashMap::new(),
            domain_metrics: HashMap::new(),
        }
    }

    /// Calcola il Presence Ratio (da 0.0 a 1.0): percentuale di testo digitato attivamente.
    pub fn presence_ratio(&self) -> f64 {
        let total = self.typed_chars + self.pasted_chars;
        if total == 0 {
            return 1.0;
        }
        self.typed_chars as f64 / total as f64
    }

    /// Registra o aggiorna una metrica specifica per il dominio della Cartridge corrente.
    pub fn set_domain_metric(&mut self, key: impl Into<String>, value: MetricValue) {
        self.domain_metrics.insert(key.into(), value);
    }

    /// Esporta la telemetria in JSON pronto per l'invio al registry cloud.
    pub fn to_json(&self) -> crate::error::Result<String> {
        serde_json::to_string(self)
            .map_err(|e| crate::error::PresenceError::CartridgeParseError(e.to_string()))
    }
}
