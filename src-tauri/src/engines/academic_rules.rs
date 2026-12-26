//! Pure-Rust NEP 2020 stage mapping, CBSE letter-grade rules & HPC rollup helpers.
//! Single source of truth replacing scattered UI conditionals.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NepStage {
    Foundational,
    Preparatory,
    Middle,
    Secondary,
}

impl NepStage {
    pub fn as_str(self) -> &'static str {
        match self {
            NepStage::Foundational => "Foundational",
            NepStage::Preparatory => "Preparatory",
            NepStage::Middle => "Middle",
            NepStage::Secondary => "Secondary",
        }
    }
}

pub fn nep_stage_for_grade(grade: u8) -> NepStage {
    match grade {
        0..=2 => NepStage::Foundational,
        3..=5 => NepStage::Preparatory,
        6..=8 => NepStage::Middle,
        _ => NepStage::Secondary,
    }
}

pub fn cbse_letter_grade(percentage: f64) -> &'static str {
    let p = if percentage.is_finite() {
        percentage.clamp(0.0, 100.0)
    } else {
        0.0
    };
    if p >= 91.0 {
        "A1"
    } else if p >= 81.0 {
        "A2"
    } else if p >= 71.0 {
        "B1"
    } else if p >= 61.0 {
        "B2"
    } else if p >= 51.0 {
        "C1"
    } else if p >= 41.0 {
        "C2"
    } else if p >= 33.0 {
        "D"
    } else {
        "E"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HpcRollup {
    pub total_obtained: f64,
    pub total_max: f64,
    pub percentage: f64,
    pub letter_grade: String,
    pub passed: bool,
}

pub fn compute_hpc_rollup(scores: &[(f64, f64)]) -> HpcRollup {
    let mut obtained = 0.0_f64;
    let mut max_total = 0.0_f64;
    for &(got, max) in scores {
        if got.is_finite() && max.is_finite() && max > 0.0 {
            obtained += got.max(0.0);
            max_total += max;
        }
    }
    let percentage = if max_total > 0.0 {
        ((obtained / max_total) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    HpcRollup {
        total_obtained: obtained,
        total_max: max_total,
        percentage,
        letter_grade: cbse_letter_grade(percentage).to_string(),
        passed: percentage >= 33.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nep_stages_and_cbse_boundaries() {
        assert_eq!(nep_stage_for_grade(1), NepStage::Foundational);
        assert_eq!(nep_stage_for_grade(5), NepStage::Preparatory);
        assert_eq!(nep_stage_for_grade(8), NepStage::Middle);
        assert_eq!(nep_stage_for_grade(10), NepStage::Secondary);

        assert_eq!(cbse_letter_grade(91.0), "A1");
        assert_eq!(cbse_letter_grade(90.9), "A2");
        assert_eq!(cbse_letter_grade(33.0), "D");
        assert_eq!(cbse_letter_grade(32.9), "E");

        let rollup = compute_hpc_rollup(&[(45.0, 50.0), (48.0, 50.0)]);
        assert_eq!(rollup.letter_grade, "A1");
        assert!(rollup.passed);
    }
}
