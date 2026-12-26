//! Weighted Indian Board Gradebook Engine (CBSE 80+20, CBSE 70+30, ICSE 80+20, State CCE).
//! Reuses `academic_rules::cbse_letter_grade` as the single source of truth for CBSE grading.

use crate::domain::lms::{GradebookEntryPayload, StudentPayload};
use crate::engines::academic_rules::cbse_letter_grade;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndianBoardScheme {
    CbseClass9To10,
    CbseClass11To12Science,
    CbseClass11To12General,
    IcseClass9To10,
    StateBoardCce,
    Custom,
}

impl IndianBoardScheme {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "cbse_class_9_to_10" | "cbse_80_20" | "cbse_9_10" => Self::CbseClass9To10,
            "cbse_class_11_to_12_science" | "cbse_70_30" | "cbse_11_12_science" => {
                Self::CbseClass11To12Science
            }
            "cbse_class_11_to_12_general" | "cbse_11_12_general" => Self::CbseClass11To12General,
            "icse_class_9_to_10" | "icse_80_20" | "icse" => Self::IcseClass9To10,
            "state_board_cce" | "state_cce" | "cce" => Self::StateBoardCce,
            _ => Self::Custom,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AggregationRule {
    WeightedMean,
    SimpleMean,
    BestNOfM { keep_n: usize },
    DropLowestN { drop_n: usize },
    Sum,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradebookCategoryPayload {
    pub class_id: String,
    pub subject_code: String,
    pub academic_year: String,
    pub category_code: String, // Matches GradebookEntryPayload.category
    pub name: String,
    pub weight_pct: f64, // e.g., 80.0, 5.0, 30.0
    pub aggregation: AggregationRule,
    #[serde(default)]
    pub require_separate_pass: bool,
    #[serde(default = "default_pass_pct")]
    pub pass_percentage: f64,
    #[serde(default)]
    pub extra_credit: bool,
    #[serde(default)]
    pub board_scheme: String,
    #[serde(default)]
    pub display_order: u32,
}

fn default_pass_pct() -> f64 {
    33.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryScoreDetail {
    pub category_code: String,
    pub category_name: String,
    pub weight_pct: f64,
    pub raw_pct: Option<f64>,
    pub weighted_score: f64,
    pub passed: bool,
    pub require_separate_pass: bool,
    pub entries_used: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentGradebookRow {
    pub student_id: String,
    pub roll_no: String,
    pub student_name: String,
    pub category_scores: Vec<CategoryScoreDetail>,
    pub total_weighted_pct: f64,
    pub letter_grade: String,
    pub passed: bool,
    pub failed_components: Vec<String>,
    pub rank: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassGradebookMatrix {
    pub class_id: String,
    pub subject_code: String,
    pub academic_year: String,
    pub total_weight_pct: f64,
    pub categories: Vec<GradebookCategoryPayload>,
    pub rows: Vec<StudentGradebookRow>,
    pub class_average_pct: f64,
    pub pass_count: usize,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// ICSE 1–9 grading scale (1 = highest, 9 = fail).
pub fn icse_grade_scale(percentage: f64) -> &'static str {
    let p = if percentage.is_finite() {
        percentage.clamp(0.0, 100.0)
    } else {
        0.0
    };
    if p >= 90.0 {
        "1"
    } else if p >= 80.0 {
        "2"
    } else if p >= 70.0 {
        "3"
    } else if p >= 60.0 {
        "4"
    } else if p >= 50.0 {
        "5"
    } else if p >= 45.0 {
        "6"
    } else if p >= 40.0 {
        "7"
    } else if p >= 35.0 {
        "8"
    } else {
        "9"
    }
}

/// Generates official Indian board gradebook category presets.
pub fn seed_board_gradebook_categories(
    scheme: IndianBoardScheme,
    class_id: &str,
    subject_code: &str,
    academic_year: &str,
) -> Vec<GradebookCategoryPayload> {
    let mk = |code: &str,
              name: &str,
              weight: f64,
              agg: AggregationRule,
              sep_pass: bool,
              pass_pct: f64,
              order: u32,
              scheme_tag: &str| GradebookCategoryPayload {
        class_id: class_id.to_string(),
        subject_code: subject_code.to_string(),
        academic_year: academic_year.to_string(),
        category_code: code.to_string(),
        name: name.to_string(),
        weight_pct: weight,
        aggregation: agg,
        require_separate_pass: sep_pass,
        pass_percentage: pass_pct,
        extra_credit: false,
        board_scheme: scheme_tag.to_string(),
        display_order: order,
    };

    match scheme {
        IndianBoardScheme::CbseClass9To10 | IndianBoardScheme::Custom => vec![
            mk("periodic_test", "Periodic Tests (Best 2 of 3)", 5.0, AggregationRule::BestNOfM { keep_n: 2 }, false, 33.0, 1, "cbse_80_20"),
            mk("multiple_assessment", "Multiple Assessment", 5.0, AggregationRule::SimpleMean, false, 33.0, 2, "cbse_80_20"),
            mk("portfolio", "Portfolio / Notebook", 5.0, AggregationRule::SimpleMean, false, 33.0, 3, "cbse_80_20"),
            mk("subject_enrichment", "Subject Enrichment / Lab", 5.0, AggregationRule::SimpleMean, false, 33.0, 4, "cbse_80_20"),
            mk("annual_exam", "Annual / Board Exam", 80.0, AggregationRule::SimpleMean, false, 33.0, 5, "cbse_80_20"),
        ],
        IndianBoardScheme::CbseClass11To12Science => vec![
            mk("theory", "Theory Exam (Separate Pass)", 70.0, AggregationRule::SimpleMean, true, 33.0, 1, "cbse_70_30"),
            mk("practical", "Practical / Lab (Separate Pass)", 30.0, AggregationRule::SimpleMean, true, 33.0, 2, "cbse_70_30"),
        ],
        IndianBoardScheme::CbseClass11To12General => vec![
            mk("theory", "Theory Exam (Separate Pass)", 80.0, AggregationRule::SimpleMean, true, 33.0, 1, "cbse_80_20_sr"),
            mk("project", "Project / Internal (Separate Pass)", 20.0, AggregationRule::SimpleMean, true, 33.0, 2, "cbse_80_20_sr"),
        ],
        IndianBoardScheme::IcseClass9To10 => vec![
            mk("external_exam", "External Board Exam", 80.0, AggregationRule::SimpleMean, false, 35.0, 1, "icse_80_20"),
            mk("internal_assessment", "Internal Assessment", 20.0, AggregationRule::SimpleMean, false, 35.0, 2, "icse_80_20"),
        ],
        IndianBoardScheme::StateBoardCce => vec![
            mk("fa1", "FA1 (Formative 1)", 10.0, AggregationRule::SimpleMean, false, 35.0, 1, "state_cce"),
            mk("fa2", "FA2 (Formative 2)", 10.0, AggregationRule::SimpleMean, false, 35.0, 2, "state_cce"),
            mk("sa1", "SA1 (Summative 1)", 30.0, AggregationRule::SimpleMean, false, 35.0, 3, "state_cce"),
            mk("fa3", "FA3 (Formative 3)", 10.0, AggregationRule::SimpleMean, false, 35.0, 4, "state_cce"),
            mk("fa4", "FA4 (Formative 4)", 10.0, AggregationRule::SimpleMean, false, 35.0, 5, "state_cce"),
            mk("sa2", "SA2 (Summative 2)", 30.0, AggregationRule::SimpleMean, false, 35.0, 6, "state_cce"),
        ],
    }
}

fn aggregate_entries(entries: &[&GradebookEntryPayload], rule: &AggregationRule) -> (Option<f64>, usize) {
    let valid: Vec<(f64, f64)> = entries
        .iter()
        .filter(|e| e.score.is_finite() && e.max_score.is_finite() && e.max_score > 0.0)
        .map(|e| (e.score.max(0.0), e.max_score))
        .collect();
    if valid.is_empty() {
        return (None, 0);
    }

    let mut pcts: Vec<f64> = valid
        .iter()
        .map(|&(s, m)| (s / m * 100.0).clamp(0.0, 100.0))
        .collect();

    match *rule {
        AggregationRule::WeightedMean => {
            let sum_s: f64 = valid.iter().map(|&(s, _)| s).sum();
            let sum_m: f64 = valid.iter().map(|&(_, m)| m).sum();
            if sum_m > 0.0 {
                (Some((sum_s / sum_m * 100.0).clamp(0.0, 100.0)), valid.len())
            } else {
                (None, 0)
            }
        }
        AggregationRule::SimpleMean => {
            let avg = pcts.iter().sum::<f64>() / pcts.len() as f64;
            (Some(avg), pcts.len())
        }
        AggregationRule::BestNOfM { keep_n } => {
            pcts.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
            let take = keep_n.max(1).min(pcts.len());
            let slice = &pcts[..take];
            let avg = slice.iter().sum::<f64>() / slice.len() as f64;
            (Some(avg), take)
        }
        AggregationRule::DropLowestN { drop_n } => {
            pcts.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
            let keep = pcts.len().saturating_sub(drop_n).max(1);
            let slice = &pcts[..keep];
            let avg = slice.iter().sum::<f64>() / slice.len() as f64;
            (Some(avg), keep)
        }
        AggregationRule::Sum => {
            let sum_s: f64 = valid.iter().map(|&(s, _)| s).sum();
            let sum_m: f64 = valid.iter().map(|&(_, m)| m).sum();
            (Some((sum_s / sum_m * 100.0).clamp(0.0, 100.0)), valid.len())
        }
    }
}

/// Computes the complete weighted gradebook matrix for a class and subject.
pub fn compute_class_gradebook(
    class_id: &str,
    subject_code: &str,
    academic_year: &str,
    categories: &[GradebookCategoryPayload],
    entries: &[GradebookEntryPayload],
    students: &[(String, StudentPayload)],
) -> ClassGradebookMatrix {
    let mut sorted_cats = categories.to_vec();
    sorted_cats.sort_by_key(|c| c.display_order);

    let total_weight_pct = round2(
        sorted_cats
            .iter()
            .filter(|c| !c.extra_credit)
            .map(|c| c.weight_pct)
            .sum(),
    );

    let mut by_student_cat: HashMap<(&str, &str), Vec<&GradebookEntryPayload>> = HashMap::new();
    for e in entries {
        if (e.class_id == class_id || class_id.is_empty())
            && (e.subject_code == subject_code || subject_code.is_empty())
        {
            by_student_cat
                .entry((e.student_id.as_str(), e.category.as_str()))
                .or_default()
                .push(e);
        }
    }

    let is_icse = sorted_cats
        .iter()
        .any(|c| c.board_scheme.to_ascii_lowercase().starts_with("icse"));

    let mut rows = Vec::with_capacity(students.len());
    for (sid, stu) in students {
        let mut cat_details = Vec::with_capacity(sorted_cats.len());
        let mut weighted_sum = 0.0_f64;
        let mut failed_components = Vec::new();

        for cat in &sorted_cats {
            let cat_entries = by_student_cat
                .get(&(sid.as_str(), cat.category_code.as_str()))
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let (raw_pct_opt, used) = aggregate_entries(cat_entries, &cat.aggregation);
            let raw_pct_rounded = raw_pct_opt.map(round2);
            let weighted = match raw_pct_opt {
                Some(p) => (p / 100.0) * cat.weight_pct,
                None => 0.0,
            };
            let cat_passed = match raw_pct_opt {
                Some(p) => p >= cat.pass_percentage,
                None => !cat.require_separate_pass,
            };
            if cat.require_separate_pass && !cat_passed {
                failed_components.push(cat.name.clone());
            }
            weighted_sum += weighted;
            cat_details.push(CategoryScoreDetail {
                category_code: cat.category_code.clone(),
                category_name: cat.name.clone(),
                weight_pct: cat.weight_pct,
                raw_pct: raw_pct_rounded,
                weighted_score: round2(weighted),
                passed: cat_passed,
                require_separate_pass: cat.require_separate_pass,
                entries_used: used,
            });
        }

        let final_pct = round2(weighted_sum.clamp(0.0, 100.0));
        let floor_pass = if is_icse { 35.0 } else { 33.0 };
        let passed = final_pct >= floor_pass && failed_components.is_empty();
        let letter_grade = if is_icse {
            icse_grade_scale(final_pct).to_string()
        } else {
            cbse_letter_grade(final_pct).to_string()
        };

        rows.push(StudentGradebookRow {
            student_id: sid.clone(),
            roll_no: stu.roll_no.clone(),
            student_name: stu.full_name.clone(),
            category_scores: cat_details,
            total_weighted_pct: final_pct,
            letter_grade,
            passed,
            failed_components,
            rank: 0,
        });
    }

    // Assign competition ranking by total_weighted_pct descending
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&a, &b| {
        rows[b]
            .total_weighted_pct
            .partial_cmp(&rows[a].total_weighted_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (pos, &idx) in order.iter().enumerate() {
        if pos > 0
            && (rows[idx].total_weighted_pct - rows[order[pos - 1]].total_weighted_pct).abs()
                < 1e-6
        {
            rows[idx].rank = rows[order[pos - 1]].rank;
        } else {
            rows[idx].rank = pos + 1;
        }
    }

    let pass_count = rows.iter().filter(|r| r.passed).count();
    let class_average_pct = if rows.is_empty() {
        0.0
    } else {
        round2(rows.iter().map(|r| r.total_weighted_pct).sum::<f64>() / rows.len() as f64)
    };

    ClassGradebookMatrix {
        class_id: class_id.to_string(),
        subject_code: subject_code.to_string(),
        academic_year: academic_year.to_string(),
        total_weight_pct,
        categories: sorted_cats,
        rows,
        class_average_pct,
        pass_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_stu(id: &str, name: &str, roll: &str) -> (String, StudentPayload) {
        (
            id.to_string(),
            StudentPayload {
                class_id: "cls_10".into(),
                roll_no: roll.into(),
                full_name: name.into(),
                admission_no: None,
                guardian_name: None,
                guardian_contact: None,
                indian_meta: None,
            },
        )
    }

    fn mk_entry(class_id: &str, sid: &str, subj: &str, cat: &str, score: f64, max: f64) -> GradebookEntryPayload {
        GradebookEntryPayload {
            class_id: class_id.into(),
            student_id: sid.into(),
            subject_code: subj.into(),
            term_code: "T1".into(),
            category: cat.into(),
            source_id: "src".into(),
            score,
            max_score: max,
        }
    }

    #[test]
    fn test_cbse_best_2_of_3_periodic_tests() {
        let cats = seed_board_gradebook_categories(
            IndianBoardScheme::CbseClass9To10,
            "cls_10",
            "MATH",
            "2026-2027",
        );
        let students = vec![mk_stu("s1", "Aarav", "01")];
        let entries = vec![
            mk_entry("cls_10", "s1", "MATH", "periodic_test", 12.0, 20.0),
            mk_entry("cls_10", "s1", "MATH", "periodic_test", 18.0, 20.0),
            mk_entry("cls_10", "s1", "MATH", "periodic_test", 16.0, 20.0),
        ];
        let matrix = compute_class_gradebook("cls_10", "MATH", "2026-2027", &cats, &entries, &students);
        let pt = &matrix.rows[0].category_scores[0];
        assert_eq!(pt.entries_used, 2);
        assert_eq!(pt.raw_pct, Some(85.0)); // (18+16)/2 = 17/20 = 85%
        assert_eq!(pt.weighted_score, 4.25); // 85% of 5 = 4.25 / 5.0
    }

    #[test]
    fn test_cbse_class_12_separate_theory_practical_pass() {
        let cats = seed_board_gradebook_categories(
            IndianBoardScheme::CbseClass11To12Science,
            "cls_12",
            "PHY",
            "2026-2027",
        );
        let students = vec![mk_stu("s1", "Diya", "01")];
        // Theory 20/70 (28.6% -> FAIL!) + Practical 28/30 (93.3% -> PASS) => Total 48% but passed=false!
        let entries = vec![
            mk_entry("cls_12", "s1", "PHY", "theory", 20.0, 70.0),
            mk_entry("cls_12", "s1", "PHY", "practical", 28.0, 30.0),
        ];
        let matrix = compute_class_gradebook("cls_12", "PHY", "2026-2027", &cats, &entries, &students);
        let row = &matrix.rows[0];
        assert_eq!(row.total_weighted_pct, 48.0);
        assert!(!row.passed, "Must fail when Theory < 33% even if total >= 33%");
        assert_eq!(row.failed_components.len(), 1);
    }
}
