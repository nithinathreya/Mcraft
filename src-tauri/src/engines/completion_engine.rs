//! Activity Completion & Conditional Access Engine (Moodle-parity module unlock rules).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityCompletionPayload {
    pub class_id: String,
    pub module_id: String,
    pub student_id: String,
    pub status: String, // "not_started" | "in_progress" | "completed" | "passed"
    #[serde(default)]
    pub score_pct: Option<f64>,
    #[serde(default)]
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UnlockRule {
    #[serde(default)]
    pub unlock_after_date: Option<String>, // ISO YYYY-MM-DD
    #[serde(default)]
    pub require_module_id: Option<String>,
    #[serde(default)]
    pub min_score_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessDecision {
    pub unlocked: bool,
    pub reasons: Vec<String>,
}

/// Evaluates whether a student can access a module given its declarative unlock rules.
pub fn evaluate_module_access(
    module_rules: &UnlockRule,
    student_completions: &[ActivityCompletionPayload],
    today: &str,
) -> AccessDecision {
    let mut reasons = Vec::new();

    if let Some(after) = &module_rules.unlock_after_date {
        let trimmed = after.trim();
        if !trimmed.is_empty() && today < trimmed {
            reasons.push(format!("Unlocks on {}", trimmed));
        }
    }

    if let Some(req_mod) = &module_rules.require_module_id {
        let comp = student_completions.iter().find(|c| &c.module_id == req_mod);
        match comp {
            None => {
                reasons.push(format!("Complete prerequisite module '{}' first", req_mod));
            }
            Some(c) => {
                let is_done = c.status == "completed" || c.status == "passed";
                if !is_done {
                    reasons.push(format!("Prerequisite module '{}' is still {}", req_mod, c.status));
                }
                if let Some(min_pct) = module_rules.min_score_pct {
                    let actual = c.score_pct.unwrap_or(0.0);
                    if actual < min_pct {
                        reasons.push(format!(
                            "Requires >= {:.1}% in '{}' (current: {:.1}%)",
                            min_pct, req_mod, actual
                        ));
                    }
                }
            }
        }
    }

    AccessDecision {
        unlocked: reasons.is_empty(),
        reasons,
    }
}

/// Evaluates whether a learner in a Trackable Course Batch meets completion and merit rules.
pub fn evaluate_batch_learner_rule(
    progress_percent: f64,
    best_score_percent: Option<f64>,
    min_progress_percent: f64,
    min_score_percent: Option<f64>,
) -> bool {
    if progress_percent + 1e-6 < min_progress_percent {
        return false;
    }
    if let Some(min_score) = min_score_percent {
        return best_score_percent.unwrap_or(0.0) + 1e-6 >= min_score;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_conditional_unlock_blocks_and_allows_module() {
        let rule = UnlockRule {
            unlock_after_date: Some("2026-12-20".into()),
            require_module_id: Some("mod_1".into()),
            min_score_pct: Some(60.0),
        };

        // Blocked when date hasn't arrived and module 1 is missing
        let d0 = evaluate_module_access(&rule, &[], "2026-12-15");
        assert!(!d0.unlocked);
        assert_eq!(d0.reasons.len(), 2);

        // Blocked when score < min_score_pct
        let low = vec![ActivityCompletionPayload {
            class_id: "c1".into(),
            module_id: "mod_1".into(),
            student_id: "s1".into(),
            status: "completed".into(),
            score_pct: Some(45.0),
            completed_at: None,
        }];
        let d1 = evaluate_module_access(&rule, &low, "2026-12-22");
        assert!(!d1.unlocked);

        // Unlocked once date reached, module 1 completed, and score >= 60%
        let ok = vec![ActivityCompletionPayload {
            class_id: "c1".into(),
            module_id: "mod_1".into(),
            student_id: "s1".into(),
            status: "passed".into(),
            score_pct: Some(72.0),
            completed_at: None,
        }];
        let d2 = evaluate_module_access(&rule, &ok, "2026-12-22");
        assert!(d2.unlocked);
    }
}
