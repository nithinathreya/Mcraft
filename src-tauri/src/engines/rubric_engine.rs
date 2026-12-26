//! Structured Rubric & Marking Guide Scoring Engine aligned with NEP 2020 PARAKH HPC.

use crate::domain::lms::RubricCriterion;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RubricPayload {
    pub title: String,
    pub subject_code: String,
    pub nep_stage: String, // "Foundational" | "Preparatory" | "Middle" | "Secondary"
    #[serde(default)]
    pub ncert_lo_codes: Vec<String>,
    #[serde(default = "default_domain")]
    pub domain: String, // "cognitive" | "socio_emotional" | "psychomotor"
    pub criteria: Vec<RubricCriterion>,
}

fn default_domain() -> String {
    "cognitive".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RubricCriterionResult {
    pub criterion_name: String,
    pub selected_label: String,
    pub points: f64,
    pub max_marks: f64,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RubricScoreResult {
    pub earned_marks: f64,
    pub max_marks: f64,
    pub percentage: f64,
    pub nep_proficiency_band: String, // "Beginner" | "Progressing" | "Proficient"
    pub criterion_results: Vec<RubricCriterionResult>,
    pub feedback_summary: String,
}

/// Evaluates selected performance-level indices per criterion name and generates a PARAKH-ready
/// proficiency band and structured teacher feedback summary.
pub fn score_rubric_selection(
    rubric: &RubricPayload,
    selected_levels: &HashMap<String, usize>,
) -> RubricScoreResult {
    let mut earned = 0.0_f64;
    let mut max_total = 0.0_f64;
    let mut results = Vec::with_capacity(rubric.criteria.len());
    let mut feedback_parts = Vec::new();

    for c in &rubric.criteria {
        max_total += c.max_marks;
        let idx = selected_levels.get(&c.name).copied();
        if let Some(level_idx) = idx.and_then(|i| c.levels.get(i)) {
            earned += level_idx.points;
            results.push(RubricCriterionResult {
                criterion_name: c.name.clone(),
                selected_label: level_idx.label.clone(),
                points: level_idx.points,
                max_marks: c.max_marks,
                description: level_idx.description.clone(),
            });
            feedback_parts.push(format!(
                "{}: {} ({}/{})",
                c.name, level_idx.label, level_idx.points, c.max_marks
            ));
        } else {
            results.push(RubricCriterionResult {
                criterion_name: c.name.clone(),
                selected_label: "Not graded".to_string(),
                points: 0.0,
                max_marks: c.max_marks,
                description: String::new(),
            });
        }
    }

    let percentage = if max_total > 0.0 {
        ((earned / max_total) * 10000.0).round() / 100.0
    } else {
        0.0
    };

    let band = if percentage >= 75.0 {
        "Proficient"
    } else if percentage >= 45.0 {
        "Progressing"
    } else {
        "Beginner"
    };

    let lo_suffix = if rubric.ncert_lo_codes.is_empty() {
        String::new()
    } else {
        format!(" [LO: {}]", rubric.ncert_lo_codes.join(", "))
    };

    RubricScoreResult {
        earned_marks: (earned * 100.0).round() / 100.0,
        max_marks: (max_total * 100.0).round() / 100.0,
        percentage,
        nep_proficiency_band: band.to_string(),
        criterion_results: results,
        feedback_summary: format!(
            "{} — {} ({}%){}",
            band,
            feedback_parts.join("; "),
            percentage,
            lo_suffix
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::lms::RubricLevel;

    #[test]
    fn test_rubric_scoring_and_nep_proficiency_band() {
        let rubric = RubricPayload {
            title: "Lab Diagram Rubric".into(),
            subject_code: "SCI".into(),
            nep_stage: "Secondary".into(),
            ncert_lo_codes: vec!["SCI1001".into()],
            domain: "psychomotor".into(),
            criteria: vec![
                RubricCriterion {
                    name: "Clarity".into(),
                    max_marks: 4.0,
                    levels: vec![
                        RubricLevel { label: "Developing".into(), points: 2.0, description: "Partial".into() },
                        RubricLevel { label: "Exemplary".into(), points: 4.0, description: "Crisp".into() },
                    ],
                },
                RubricCriterion {
                    name: "Labelling".into(),
                    max_marks: 4.0,
                    levels: vec![
                        RubricLevel { label: "Basic".into(), points: 2.0, description: "Missing labels".into() },
                        RubricLevel { label: "Accurate".into(), points: 4.0, description: "All accurate".into() },
                    ],
                },
            ],
        };
        let mut sel = HashMap::new();
        sel.insert("Clarity".into(), 1);
        sel.insert("Labelling".into(), 0);
        let res = score_rubric_selection(&rubric, &sel);
        assert_eq!(res.earned_marks, 6.0);
        assert_eq!(res.max_marks, 8.0);
        assert_eq!(res.percentage, 75.0);
        assert_eq!(res.nep_proficiency_band, "Proficient");
        assert!(res.feedback_summary.contains("SCI1001"));
    }
}
