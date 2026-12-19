pub mod cartridge;
pub mod engine;
pub mod error;
pub mod llm;
pub mod telemetry;
#[cfg(feature = "native-providers")]
pub mod providers;

#[cfg(feature = "native-providers")]
pub use providers::{ClaudeProvider, GeminiProvider, OllamaProvider};


pub use cartridge::SkillCartridge;
pub use engine::{LlmRequestContext, PresenceEngine};
pub use error::{PresenceError, Result};
pub use llm::{AxisScore, DiagnosticFeedback, LlmProvider, RadarEvaluation};
pub use telemetry::{MetricValue, SessionTelemetry};


impl SkillCartridge {
    /// Carica e valida una SkillCartridge da una stringa JSON.
    pub fn from_json(json_str: &str) -> Result<Self> {
        let cartridge: SkillCartridge = serde_json::from_str(json_str)
            .map_err(|e| PresenceError::CartridgeParseError(e.to_string()))?;

        if cartridge.phases.is_empty() {
            return Err(PresenceError::EmptyCartridge);
        }

        Ok(cartridge)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::MockLlmProvider;
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    fn block_on<F: Future>(fut: F) -> F::Output {
        let mut fut = pin!(fut);
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);

        loop {
            match fut.as_mut().poll(&mut cx) {
                Poll::Ready(res) => return res,
                Poll::Pending => panic!("Il MockProvider nei test non dovrebbe mai sospendersi"),
            }
        }
    }

    #[test]
    fn test_parse_valid_cartridge() {
        let sample_json = r#"
        {
            "id": "550e8400-e29b-41d4-a716-446655440000",
            "slug": "social-linkedin-mvp",
            "version": "1.0.0",
            "name": "LinkedIn Thought Leadership",
            "domain": "social_writing",
            "guardrails": {
                "max_paste_chars": 40,
                "max_total_chars": 1500,
                "assembly_separator": "\n\n"
            },
            "phases": [
                {
                    "step": 1,
                    "key": "hook",
                    "title": "Il Gancio Iniziale",
                    "objective": "Catturare l'attenzione nelle prime due righe senza clickbait.",
                    "socratic_question": "Qual è la convinzione comune nel tuo settore che stai per sfidare?",
                    "scaffolding": {
                        "micro_lesson": "Un buon hook crea un gap di curiosità o dichiara una presa di posizione netta.",
                        "example": "Ho smesso di usare gli agenti AI per scrivere i miei post. Ecco cosa è successo.",
                        "anti_example": "Oggi voglio parlarvi dell'importanza dell'intelligenza artificiale nel lavoro."
                    }
                }
            ],
            "evaluation_config": {
                "radar_axes": ["Chiarezza", "Originalità", "Impatto"],
                "system_prompt": "Valuta il testo dell'utente su questi 3 assi senza mai riscriverlo."
            },
            "diagnostic_tools": [
                {
                    "id": "mobile_rhythm",
                    "shortcut": "Ctrl+R",
                    "label": "Ritmo Mobile",
                    "panel_title": "Analisi Leggibilità Smartphone",
                    "source_scope": "full_draft",
                    "system_prompt": "Segnala solo i paragrafi troppo densi per uno schermo mobile."
                }
            ]
        }
        "#;

        let cartridge = SkillCartridge::from_json(sample_json)
            .expect("Il JSON di esempio dovrebbe essere valido");

        assert_eq!(cartridge.slug, "social-linkedin-mvp");
        assert_eq!(cartridge.guardrails.max_paste_chars, 40);
        assert_eq!(cartridge.phases.len(), 1);
        assert_eq!(
            cartridge.diagnostic_tools[0].source_scope,
            cartridge::SourceScope::FullDraft
        );
    }

    #[test]
    fn test_reject_empty_phases() {
        let invalid_json = r#"
        {
            "id": "123",
            "slug": "empty-test",
            "version": "1.0.0",
            "name": "Empty",
            "domain": "test",
            "guardrails": {
                "max_paste_chars": 40,
                "max_total_chars": 500,
                "assembly_separator": "\n"
            },
            "phases": [],
            "evaluation_config": {
                "radar_axes": ["A", "B", "C"],
                "system_prompt": "Test"
            },
            "diagnostic_tools": []
        }
        "#;

        let result = SkillCartridge::from_json(invalid_json);
        assert_eq!(result.unwrap_err(), PresenceError::EmptyCartridge);
    }

    #[test]
    fn test_engine_guardrails_and_assembly() {
        let json = r#"
        {
            "id": "1",
            "slug": "test-guardrails",
            "version": "1.0",
            "name": "Test",
            "domain": "writing",
            "guardrails": {
                "max_paste_chars": 10,
                "max_total_chars": 50,
                "assembly_separator": "\n---\n"
            },
            "phases": [
                {
                    "step": 1,
                    "key": "p1",
                    "title": "Fase 1",
                    "objective": "Obiettivo 1",
                    "socratic_question": "Domanda 1?",
                    "scaffolding": { "micro_lesson": "L1", "example": "E1", "anti_example": "A1" }
                },
                {
                    "step": 2,
                    "key": "p2",
                    "title": "Fase 2",
                    "objective": "Obiettivo 2",
                    "socratic_question": "Domanda 2?",
                    "scaffolding": { "micro_lesson": "L2", "example": "E2", "anti_example": "A2" }
                }
            ],
            "evaluation_config": {
                "radar_axes": ["Asse 1", "Asse 2", "Asse 3"],
                "system_prompt": "Valuta."
            },
            "diagnostic_tools": []
        }
        "#;

        let cartridge = SkillCartridge::from_json(json).unwrap();
        let mut engine = PresenceEngine::new(cartridge).unwrap();

        assert!(engine.append_user_input("Ciao mondo", false).is_ok());

        let paste_err = engine
            .append_user_input("Testo troppo lungo incollato da ChatGPT", true)
            .unwrap_err();
        assert_eq!(
            paste_err,
            PresenceError::PasteLimitExceeded {
                limit: 10,
                attempted: 39
            }
        );

        engine.go_to_phase(1).unwrap();
        engine.append_user_input("Seconda parte", false).unwrap();

        assert_eq!(engine.assemble_draft(), "Ciao mondo\n---\nSeconda parte");
    }

    #[test]
    fn test_async_radar_evaluation_and_diagnostic() {
        let json = r#"
        {
            "id": "1",
            "slug": "rust-tui-mentor",
            "version": "1.0",
            "name": "Rust TUI Mentor",
            "domain": "coding",
            "guardrails": {
                "max_paste_chars": 600,
                "max_total_chars": 5000,
                "assembly_separator": "\n\n"
            },
            "phases": [
                {
                    "step": 1,
                    "key": "borrow_check",
                    "title": "Gestione Ownership",
                    "objective": "Risolvere l'errore del borrow checker senza clone inutili.",
                    "socratic_question": "Quale variabile possiede i dati in questo momento?",
                    "scaffolding": {
                        "micro_lesson": "Passa un riferimento &T se devi solo leggere.",
                        "example": "fn print_len(s: &String)",
                        "anti_example": "fn print_len(s: String)"
                    }
                }
            ],
            "evaluation_config": {
                "radar_axes": ["Sicurezza Memoria", "Idiomaticità", "Chiarezza"],
                "system_prompt": "Valuta il codice Rust senza riscriverlo."
            },
            "diagnostic_tools": [
                {
                    "id": "syntax_hint",
                    "shortcut": "Ctrl+D",
                    "label": "Dizionario Sintassi",
                    "panel_title": "Analisi Sintassi Rust",
                    "source_scope": "current_phase",
                    "system_prompt": "Spiega eventuali errori di sintassi senza dare la soluzione."
                }
            ]
        }
        "#;

        let cartridge = SkillCartridge::from_json(json).unwrap();
        let mut engine = PresenceEngine::new(cartridge).unwrap();

        engine
            .append_user_input("fn main() { let s = String::from(\"hi\"); }", false)
            .unwrap();

        let wrapped_response = format!(
            "{}json\n{{\n\
                \"scores\": [\n\
                    {{ \"axis\": \"Sicurezza Memoria\", \"score\": 9, \"feedback\": \"Nessun unsafe o clone superfluo.\" }},\n\
                    {{ \"axis\": \"Idiomaticità\", \"score\": 7, \"feedback\": \"Buon inizio, ma la funzione non fa ancora nulla con s.\" }},\n\
                    {{ \"axis\": \"Chiarezza\", \"score\": 8, \"feedback\": \"Nomi chiari.\" }}\n\
                ],\n\
                \"socratic_nudge\": \"Come passeresti s a una funzione di stampa mantenendone la proprietà nel main?\"\n\
            }}\n{}",
            "\u{0060}\u{0060}\u{0060}",
            "\u{0060}\u{0060}\u{0060}"
        );

        let eval_provider = MockLlmProvider::new(wrapped_response);

        let evaluation = block_on(engine.run_evaluation(&eval_provider))
            .expect("La valutazione radar dovrebbe avere successo");

        assert_eq!(evaluation.scores[0].score, 9);
        assert_eq!(evaluation.scores[1].axis, "Idiomaticità");
        assert!(evaluation.socratic_nudge.contains("proprietà"));

        let diag_provider = MockLlmProvider::new(
            "La variabile s è allocata sull'heap e verrà liberata alla chiusura della graffa.",
        );

        let diagnostic = block_on(engine.run_diagnostic(&diag_provider, "syntax_hint", None))
		.expect("Il tool diagnostico dovrebbe funzionare");

        assert_eq!(diagnostic.panel_title, "Analisi Sintassi Rust");
        assert!(diagnostic.notes.contains("heap"));
		
		// Verifica telemetria anonima generata dalla sessione
        engine.record_domain_metric("borrow_check_resolved", MetricValue::Flag(true));
        let tel = engine.telemetry();
        assert_eq!(tel.evaluation_count, 1);
        assert_eq!(tel.radar_score_history, vec![[9, 7, 8]]);
        assert_eq!(tel.diagnostic_tool_uses.get("syntax_hint"), Some(&1));
        assert_eq!(
            tel.domain_metrics.get("borrow_check_resolved"),
            Some(&MetricValue::Flag(true))
        );

    }

    #[test]
    fn test_reject_out_of_bounds_radar_score() {
        let bad_json = r#"
        {
            "scores": [
                { "axis": "A", "score": 15, "feedback": "Troppo alto" },
                { "axis": "B", "score": 5, "feedback": "Ok" },
                { "axis": "C", "score": 5, "feedback": "Ok" }
            ],
            "socratic_nudge": "Domanda?"
        }
        "#;

        let err = RadarEvaluation::from_llm_response(bad_json).unwrap_err();
        assert!(matches!(err, PresenceError::LlmProviderError(_)));
    }
}
