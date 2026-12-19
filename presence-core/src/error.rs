use thiserror::Error;

/// Rappresenta tutti gli errori gestibili da `presence-core`.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum PresenceError {
    #[error("Incolla bloccato: hai superato il limite di {limit} caratteri (tentativo: {attempted})")]
    PasteLimitExceeded { limit: usize, attempted: usize },

    #[error("Limite totale del documento raggiunto: massimo {limit} caratteri")]
    TotalLimitExceeded { limit: usize },

    #[error("La cartridge non contiene alcuna fase operativa")]
    EmptyCartridge,

    #[error("Indice della fase non valido: {index}")]
    InvalidPhaseIndex { index: usize },

    #[error("Tool diagnostico non trovato con id: '{0}'")]
    DiagnosticToolNotFound(String),

    #[error("Il buffer è vuoto: scrivi qualcosa prima di richiedere una valutazione o diagnostica")]
    EmptyBuffer,

    #[error("Errore nel formato JSON della Cartridge: {0}")]
    CartridgeParseError(String),

    #[error("Errore dal provider LLM: {0}")]
    LlmProviderError(String),
}

/// Alias comodo per evitare di scrivere `Result<T, PresenceError>` ovunque.
pub type Result<T> = std::result::Result<T, PresenceError>;
