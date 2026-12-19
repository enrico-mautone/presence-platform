use serde::{Deserialize, Serialize};

/// Rappresenta l'intera Skill Cartridge caricata dal JSON (proveniente da PostgreSQL).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillCartridge {
    pub id: String,
    pub slug: String,
    pub version: String,
    pub name: String,
    pub domain: String,
    pub guardrails: Guardrails,
    pub phases: Vec<Phase>,
    pub evaluation_config: EvaluationConfig,
    pub diagnostic_tools: Vec<DiagnosticTool>,
}

/// Regole ferree per prevenire il copy-paste passivo e mantenere la presenza cognitiva.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Guardrails {
    pub max_paste_chars: usize,
    pub max_total_chars: usize,
    pub assembly_separator: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Phase {
    pub step: u32,
    pub key: String,
    pub title: String,
    pub objective: String,
    pub socratic_question: String,
    pub scaffolding: Scaffolding,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scaffolding {
    pub micro_lesson: String,
    pub example: String,
    pub anti_example: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationConfig {
    /// Esattamente 3 assi di valutazione per il grafico radar.
    pub radar_axes: [String; 3],
    pub system_prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticTool {
    pub id: String,
    pub shortcut: String,
    pub label: String,
    pub panel_title: String,
    pub source_scope: SourceScope,
    pub system_prompt: String,
}

/// Definisce quale porzione del lavoro dell'utente il tool diagnostico può leggere.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceScope {
    CurrentPhase,
    FullDraft,
    Selection,
}

