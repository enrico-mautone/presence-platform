use crate::cartridge::{DiagnosticTool, Phase, SkillCartridge, SourceScope};
use crate::error::{PresenceError, Result};
use crate::llm::{DiagnosticFeedback, LlmProvider, RadarEvaluation};
use crate::telemetry::{MetricValue, SessionTelemetry};

/// Rappresenta la sessione attiva dell'utente su una specifica SkillCartridge.
/// Garantisce che solo l'utente possa scrivere nei buffer (Zero Ghostwriting).
#[derive(Debug, Clone)]
pub struct PresenceEngine {
    cartridge: SkillCartridge,
    current_phase_idx: usize,
    /// Un buffer di testo separato per ogni fase della cartridge.
    phase_buffers: Vec<String>,
    /// Telemetria 100% anonima della sessione corrente.
    telemetry: SessionTelemetry,
}

/// Payload in sola lettura pronto per essere inviato a un provider LLM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmRequestContext {
    pub system_prompt: String,
    pub user_content: String,
}

impl PresenceEngine {
    /// Inizializza una nuova sessione partendo da una SkillCartridge valida.
    pub fn new(cartridge: SkillCartridge) -> Result<Self> {
        if cartridge.phases.is_empty() {
            return Err(PresenceError::EmptyCartridge);
        }

        let num_phases = cartridge.phases.len();
        let telemetry = SessionTelemetry::new(
            &cartridge.slug,
            &cartridge.version,
            &cartridge.domain,
        );

        Ok(Self {
            cartridge,
            current_phase_idx: 0,
            phase_buffers: vec![String::new(); num_phases],
            telemetry,
        })
    }

    // --- METODI DI LETTURA (&self) ---

    pub fn cartridge(&self) -> &SkillCartridge {
        &self.cartridge
    }

    pub fn telemetry(&self) -> &SessionTelemetry {
        &self.telemetry
    }

    pub fn current_phase_index(&self) -> usize {
        self.current_phase_idx
    }

    pub fn current_phase(&self) -> Result<&Phase> {
        self.cartridge
            .phases
            .get(self.current_phase_idx)
            .ok_or(PresenceError::InvalidPhaseIndex {
                index: self.current_phase_idx,
            })
    }

    pub fn current_buffer(&self) -> Result<&str> {
        self.phase_buffers
            .get(self.current_phase_idx)
            .map(|s| s.as_str())
            .ok_or(PresenceError::InvalidPhaseIndex {
                index: self.current_phase_idx,
            })
    }

    pub fn total_chars(&self) -> usize {
        self.phase_buffers
            .iter()
            .map(|buf| buf.chars().count())
            .sum()
    }

    pub fn assemble_draft(&self) -> String {
        self.phase_buffers
            .iter()
            .filter(|buf| !buf.trim().is_empty())
            .cloned()
            .collect::<Vec<String>>()
            .join(&self.cartridge.guardrails.assembly_separator)
    }

    // --- METODI DI SCRITTURA UTENTE (&mut self) ---

    /// Inserisce testo digitato o incollato dall'utente applicando i guardrail
    /// e aggiornando la telemetria anonima.
    pub fn append_user_input(&mut self, text: &str, is_paste: bool) -> Result<()> {
        let input_chars = text.chars().count();

        if is_paste && input_chars > self.cartridge.guardrails.max_paste_chars {
            self.telemetry.paste_blocked_count += 1;
            return Err(PresenceError::PasteLimitExceeded {
                limit: self.cartridge.guardrails.max_paste_chars,
                attempted: input_chars,
            });
        }

        let current_total = self.total_chars();
        if current_total + input_chars > self.cartridge.guardrails.max_total_chars {
            return Err(PresenceError::TotalLimitExceeded {
                limit: self.cartridge.guardrails.max_total_chars,
            });
        }

        let buffer = self
            .phase_buffers
            .get_mut(self.current_phase_idx)
            .ok_or(PresenceError::InvalidPhaseIndex {
                index: self.current_phase_idx,
            })?;

        buffer.push_str(text);

        // Aggiorna i contatori anonimi di presenza
        if is_paste {
            self.telemetry.pasted_chars += input_chars;
        } else {
            self.telemetry.typed_chars += input_chars;
        }

        Ok(())
    }

    pub fn replace_current_buffer(&mut self, new_text: String) -> Result<()> {
        let current_phase_chars = self.current_buffer()?.chars().count();
        let new_phase_chars = new_text.chars().count();
        let other_phases_chars = self.total_chars().saturating_sub(current_phase_chars);

        if other_phases_chars + new_phase_chars > self.cartridge.guardrails.max_total_chars {
            return Err(PresenceError::TotalLimitExceeded {
                limit: self.cartridge.guardrails.max_total_chars,
            });
        }

        if let Some(buffer) = self.phase_buffers.get_mut(self.current_phase_idx) {
            *buffer = new_text;
        }
        Ok(())
    }

    pub fn go_to_phase(&mut self, index: usize) -> Result<()> {
        if index >= self.cartridge.phases.len() {
            return Err(PresenceError::InvalidPhaseIndex { index });
        }
        self.current_phase_idx = index;
        if index > self.telemetry.max_phase_reached {
            self.telemetry.max_phase_reached = index;
        }
        Ok(())
    }

    /// Registra una metrica specifica per il dominio della Cartridge attiva (es. JSONB).
    pub fn record_domain_metric(&mut self, key: impl Into<String>, value: MetricValue) {
        self.telemetry.set_domain_metric(key, value);
    }

    // --- PREPARAZIONE CONTESTO PER AI (SOLA LETTURA) ---

    pub fn build_evaluation_context(&self) -> Result<LlmRequestContext> {
        let draft = self.assemble_draft();
        if draft.trim().is_empty() {
            return Err(PresenceError::EmptyBuffer);
        }

        let axes = &self.cartridge.evaluation_config.radar_axes;
        let system_prompt = format!(
            "{}\n\nValuta esclusivamente su questi 3 assi: 1) {}, 2) {}, 3) {}. Non riscrivere mai il testo dell'utente.",
            self.cartridge.evaluation_config.system_prompt,
            axes[0],
            axes[1],
            axes[2]
        );

        Ok(LlmRequestContext {
            system_prompt,
            user_content: draft,
        })
    }

    pub fn build_diagnostic_context(
        &self,
        tool_id: &str,
        selected_text: Option<&str>,
    ) -> Result<LlmRequestContext> {
        let tool: &DiagnosticTool = self
            .cartridge
            .diagnostic_tools
            .iter()
            .find(|t| t.id == tool_id)
            .ok_or_else(|| PresenceError::DiagnosticToolNotFound(tool_id.to_string()))?;

        let content = match tool.source_scope {
            SourceScope::CurrentPhase => self.current_buffer()?.to_string(),
            SourceScope::FullDraft => self.assemble_draft(),
            SourceScope::Selection => selected_text.unwrap_or("").to_string(),
        };

        if content.trim().is_empty() {
            return Err(PresenceError::EmptyBuffer);
        }

        Ok(LlmRequestContext {
            system_prompt: tool.system_prompt.clone(),
            user_content: content,
        })
    }

    // --- ESECUZIONE ASINCRONA CON PROVIDER LLM ---

    /// Nota: prende `&mut self` perché registra i punteggi numerici nella telemetria anonima.
    pub async fn run_evaluation<P: LlmProvider>(&mut self, provider: &P) -> Result<RadarEvaluation> {
        let mut context = self.build_evaluation_context()?;

        context.system_prompt.push_str(
            "\n\nRispondi SOLO con un oggetto JSON valido con questa struttura esatta: \
            {\"scores\": [{\"axis\": \"nome\", \"score\": 1-10, \"feedback\": \"testo\"}, ...], \"socratic_nudge\": \"domanda\"}",
        );

        let raw_response = provider.generate(&context).await?;
        let evaluation = RadarEvaluation::from_llm_response(&raw_response)?;

        // Registra solo i numeri nella telemetria (mai il testo dei feedback)
        self.telemetry.evaluation_count += 1;
        self.telemetry.radar_score_history.push([
            evaluation.scores[0].score,
            evaluation.scores[1].score,
            evaluation.scores[2].score,
        ]);

        Ok(evaluation)
    }

    /// Nota: prende `&mut self` perché incrementa il contatore d'uso del tool nella telemetria.
    pub async fn run_diagnostic<P: LlmProvider>(
        &mut self,
        provider: &P,
        tool_id: &str,
        selected_text: Option<&str>,
    ) -> Result<DiagnosticFeedback> {
        let tool = self
            .cartridge
            .diagnostic_tools
            .iter()
            .find(|t| t.id == tool_id)
            .ok_or_else(|| PresenceError::DiagnosticToolNotFound(tool_id.to_string()))?;

        let panel_title = tool.panel_title.clone();
        let id = tool.id.clone();

        let context = self.build_diagnostic_context(tool_id, selected_text)?;
        let notes = provider.generate(&context).await?;

        // Registra l'utilizzo anonimo del tool
        self.telemetry
            .diagnostic_tool_uses
            .entry(id.clone())
            .and_modify(|count| *count += 1)
            .or_insert(1);

        Ok(DiagnosticFeedback {
            tool_id: id,
            panel_title,
            notes,
        })
    }
}
