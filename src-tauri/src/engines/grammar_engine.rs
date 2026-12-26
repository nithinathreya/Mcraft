use crate::domain::study_plan::{GrammarDiagnostic, WritingAnalysisReport};
use crate::error::AppError;
use harper_core::linting::{LintGroup, LintGroupConfig, Linter, Suggestion};
use harper_core::{Document, FstDictionary};
use Rust_Grammar::grammar::Severity;
use Rust_Grammar::{Config as RgConfig, TextAnalyzer};
use std::sync::{Arc, OnceLock};

static CURATED_DICT: OnceLock<Arc<FstDictionary>> = OnceLock::new();

fn curated_dict() -> Arc<FstDictionary> {
    Arc::clone(CURATED_DICT.get_or_init(FstDictionary::curated))
}

pub trait GrammarProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn check(&self, text: &str, language_code: &str) -> Result<Vec<GrammarDiagnostic>, AppError>;
}

pub struct HarperEnglishProvider;

impl GrammarProvider for HarperEnglishProvider {
    fn id(&self) -> &'static str {
        "harper-offline"
    }

    fn name(&self) -> &'static str {
        "Harper Offline English Engine"
    }

    fn check(&self, text: &str, _language_code: &str) -> Result<Vec<GrammarDiagnostic>, AppError> {
        let dict = curated_dict();
        let document = Document::new_plain_english(text, &dict);
        let mut linter = LintGroup::new(LintGroupConfig::default(), dict);
        let lints = linter.lint(&document);

        let mut diagnostics = Vec::with_capacity(lints.len());
        for lint in lints {
            let orig_text: String = document.get_span_content(lint.span).iter().collect();
            let suggestions: Vec<String> = lint
                .suggestions
                .iter()
                .map(|s| match s {
                    Suggestion::ReplaceWith(chars) => chars.iter().collect::<String>(),
                    Suggestion::InsertAfter(chars) => {
                        let tail: String = chars.iter().collect();
                        format!("{orig_text}{tail}")
                    }
                    Suggestion::Remove => String::new(),
                })
                .collect();
            let severity = format!("{:?}", lint.lint_kind).to_lowercase();
            let sev_norm = if severity.contains("spelling") || severity.contains("typo") {
                "error"
            } else if severity.contains("style") || severity.contains("repetition") {
                "style"
            } else {
                "warning"
            };
            diagnostics.push(GrammarDiagnostic {
                start_char: lint.span.start,
                end_char: lint.span.end,
                severity: sev_norm.to_string(),
                rule_id: format!("harper::{:?}", lint.lint_kind),
                message: lint.message.clone(),
                suggestions,
                engine: "harper-core".to_string(),
            });
        }
        Ok(diagnostics)
    }
}

pub struct RustGrammarProvider;

impl GrammarProvider for RustGrammarProvider {
    fn id(&self) -> &'static str {
        "rust-grammar"
    }

    fn name(&self) -> &'static str {
        "Rust_Grammar Sentence & Style Engine"
    }

    fn check(&self, text: &str, _language_code: &str) -> Result<Vec<GrammarDiagnostic>, AppError> {
        let mut cfg = RgConfig::default();
        cfg.validation.min_words = 1;
        let Ok(analyzer) = TextAnalyzer::new(text.to_string(), cfg) else {
            return Ok(vec![]);
        };

        let mut diagnostics = Vec::new();

        if let Ok(issues) = analyzer.check_grammar() {
            for issue in issues {
                let sev = match issue.severity {
                    Severity::High => "error",
                    Severity::Medium => "warning",
                    Severity::Low => "style",
                };
                diagnostics.push(GrammarDiagnostic {
                    start_char: issue.start_index,
                    end_char: issue.end_index,
                    severity: sev.to_string(),
                    rule_id: format!("rg::{:?}", issue.issue_type),
                    message: issue.message,
                    suggestions: vec![],
                    engine: "Rust_Grammar".to_string(),
                });
            }
        }

        if let Ok(passives) = analyzer.detect_passive_voice() {
            for pv in passives {
                diagnostics.push(GrammarDiagnostic {
                    start_char: pv.start_index,
                    end_char: pv.end_index,
                    severity: "style".to_string(),
                    rule_id: "rg::PassiveVoice".to_string(),
                    message: format!(
                        "Passive voice detected (\"{}\", {}% confidence). Consider active voice for clearer student instructions.",
                        pv.text,
                        (pv.confidence * 100.0).round() as u32
                    ),
                    suggestions: vec![],
                    engine: "Rust_Grammar".to_string(),
                });
            }
        }

        Ok(diagnostics)
    }
}

/// Combined offline grammar check using both `harper-core` and `Rust_Grammar`.
pub fn check_text_grammar(
    text: &str,
    language_code: &str,
) -> Result<Vec<GrammarDiagnostic>, AppError> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    if language_code.starts_with("en") || language_code.is_empty() {
        let mut all = HarperEnglishProvider.check(text, language_code)?;
        let mut rg = RustGrammarProvider.check(text, language_code)?;
        all.append(&mut rg);
        all.sort_by_key(|d| (d.start_char, d.end_char));
        return Ok(all);
    }
    Ok(vec![])
}

/// Full writing quality & readability analysis combining `harper-core` + `Rust_Grammar` in a single pass.
pub fn analyze_writing_full(
    text: &str,
    language_code: &str,
) -> Result<WritingAnalysisReport, AppError> {
    if text.trim().is_empty() || !(language_code.starts_with("en") || language_code.is_empty()) {
        return Ok(WritingAnalysisReport {
            diagnostics: vec![],
            flesch_reading_ease: 0.0,
            flesch_kincaid_grade: 0.0,
            style_score: 100.0,
            passive_voice_count: 0,
            sticky_sentence_count: 0,
            word_count: text.split_whitespace().count(),
            sentence_count: 0,
        });
    }

    let mut diagnostics = HarperEnglishProvider.check(text, language_code)?;

    let mut cfg = RgConfig::default();
    cfg.validation.min_words = 1;
    let Ok(analyzer) = TextAnalyzer::new(text.to_string(), cfg) else {
        diagnostics.sort_by_key(|d| (d.start_char, d.end_char));
        return Ok(WritingAnalysisReport {
            diagnostics,
            flesch_reading_ease: 0.0,
            flesch_kincaid_grade: 0.0,
            style_score: 100.0,
            passive_voice_count: 0,
            sticky_sentence_count: 0,
            word_count: text.split_whitespace().count(),
            sentence_count: 0,
        });
    };

    if let Ok(issues) = analyzer.check_grammar() {
        for issue in issues {
            let sev = match issue.severity {
                Severity::High => "error",
                Severity::Medium => "warning",
                Severity::Low => "style",
            };
            diagnostics.push(GrammarDiagnostic {
                start_char: issue.start_index,
                end_char: issue.end_index,
                severity: sev.to_string(),
                rule_id: format!("rg::{:?}", issue.issue_type),
                message: issue.message,
                suggestions: vec![],
                engine: "Rust_Grammar".to_string(),
            });
        }
    }

    let passives = analyzer.detect_passive_voice().unwrap_or_default();
    let passive_voice_count = passives.len();
    for pv in passives {
        diagnostics.push(GrammarDiagnostic {
            start_char: pv.start_index,
            end_char: pv.end_index,
            severity: "style".to_string(),
            rule_id: "rg::PassiveVoice".to_string(),
            message: format!(
                "Passive voice detected (\"{}\", {}% confidence). Consider active voice for clearer student instructions.",
                pv.text,
                (pv.confidence * 100.0).round() as u32
            ),
            suggestions: vec![],
            engine: "Rust_Grammar".to_string(),
        });
    }

    diagnostics.sort_by_key(|d| (d.start_char, d.end_char));
    let stats = analyzer.statistics();
    let readability = analyzer.readability_metrics().unwrap_or_default();
    let full = analyzer.generate_full_report().ok();

    Ok(WritingAnalysisReport {
        diagnostics,
        flesch_reading_ease: readability.flesch_reading_ease,
        flesch_kincaid_grade: readability.flesch_kincaid_grade,
        style_score: full.as_ref().map(|r| r.style_score as f64).unwrap_or(100.0),
        passive_voice_count,
        sticky_sentence_count: full
            .as_ref()
            .map(|r| r.sticky_sentences.sticky_sentences.len())
            .unwrap_or(0),
        word_count: stats.word_count,
        sentence_count: stats.sentence_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_harper_and_rust_grammar_combined_offline() {
        let sample = "This is a testt with an repeated repeated word. He are going to school. The homework was completed by the students.";
        let report = analyze_writing_full(sample, "en").expect("writing analysis");

        assert!(
            report.diagnostics.iter().any(|d| d.engine == "harper-core"),
            "Harper should flag spelling/repetition"
        );
        for d in report.diagnostics.iter().filter(|d| d.engine == "harper-core") {
            for s in &d.suggestions {
                assert!(
                    !s.contains("Replace with") && !s.contains("replacing \""),
                    "Harper suggestion must be plain replacement text, got: {s}"
                );
            }
        }
        assert!(
            report.diagnostics.iter().any(|d| d.engine == "Rust_Grammar"),
            "Rust_Grammar should flag subject-verb agreement or passive voice"
        );
        assert!(report.word_count >= 15);
        assert!(report.flesch_reading_ease > 0.0);
        assert!(report.passive_voice_count >= 1);
    }
}
