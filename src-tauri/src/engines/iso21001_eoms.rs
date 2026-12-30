//! ISO 21001:2025 (EOMS — Educational Organizations Management Systems) Engine.
//! Covers Clauses 4–10, Indian Education Standards (NEP 2020 50-hr CPD, RPwD Act 2016 IEPs,
//! CBSE SQAAF, DPDP Act 2023), Assessment Integrity (2025 rev.), 3-Group Satisfaction,
//! Internal Audit independence, CAPA, Management Review packets, and SHA-256 Audit Bundles.

use crate::error::AppError;
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClauseChecklistItem {
    pub id: String,
    pub label: String,
    pub satisfied: bool,
    pub count: usize,
    pub target_tab: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClauseReadiness {
    pub clause: String,
    pub title: String,
    pub score_pct: u32,
    pub items: Vec<ClauseChecklistItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EomsReadinessReport {
    pub academic_year: String,
    pub overall_score_pct: u32,
    pub clauses: Vec<ClauseReadiness>,
    pub top_blockers: Vec<String>,
    pub open_capa_count: usize,
    pub open_major_nc_count: usize,
    pub generated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoiCheckResult {
    pub has_conflict: bool,
    pub severity: String, // "none" | "warning" | "blocked"
    pub reason: Option<String>,
    pub requires_second_marker: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamAccommodationPlan {
    pub student_id: String,
    pub has_active_iep: bool,
    pub base_duration_mins: u32,
    pub extra_time_percent: u32,
    pub adjusted_duration_mins: u32,
    pub requires_scribe: bool,
    pub indic_tts_enabled: bool,
    pub large_print: bool,
    pub modified_rubric_id: Option<String>,
    pub summary_badge: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EducatorCpdStatus {
    pub teacher_id: String,
    pub teacher_name: String,
    pub academic_year: String,
    pub total_cpd_hours: f64,
    pub target_cpd_hours: f64,
    pub compliant_50hr: bool,
    pub qualifications_count: usize,
    pub gap_count: usize,
    pub flagged_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SatisfactionGroupMetric {
    pub group: String, // "learner" | "beneficiary" | "staff"
    pub response_count: usize,
    pub mean_rating: f64,
    pub missing_responses: bool,
    pub nps_promoters: usize,
    pub nps_passives: usize,
    pub nps_detractors: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreeGroupSatisfactionSummary {
    pub academic_year: String,
    pub groups: Vec<SatisfactionGroupMetric>,
    pub all_groups_covered: bool,
    pub missing_groups: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndependenceCheck {
    pub independent: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagementReviewPacket {
    pub academic_year: String,
    pub generated_at: String,
    pub readiness_score_pct: u32,
    pub context_issues_count: usize,
    pub climate_issues_count: usize,
    pub interested_parties_count: usize,
    pub open_risks_count: usize,
    pub objectives_count: usize,
    pub educator_cpd_compliant_count: usize,
    pub educator_total_count: usize,
    pub satisfaction: ThreeGroupSatisfactionSummary,
    pub active_ieps_count: usize,
    pub grade_appeals_open: usize,
    pub internal_audit_findings_count: usize,
    pub open_major_ncs: usize,
    pub open_capas: usize,
    pub closed_capas: usize,
    pub external_providers_count: usize,
    pub active_students_count: usize,
    pub recommended_actions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditBundleReceipt {
    pub output_path: String,
    pub academic_year: String,
    pub sha256_hex: String,
    pub record_counts: Vec<(String, usize)>,
    pub exported_at: String,
}

fn count_query(conn: &Connection, sql: &str, params_slice: &[&dyn rusqlite::ToSql]) -> usize {
    conn.query_row(sql, params_slice, |r| r.get::<_, i64>(0))
        .ok()
        .map(|n| n.max(0) as usize)
        .unwrap_or(0)
}

fn table_exists(conn: &Connection, name: &str) -> bool {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        params![name],
        |r| r.get::<_, bool>(0),
    )
    .unwrap_or(false)
}

fn clause_score(items: &[ClauseChecklistItem]) -> u32 {
    if items.is_empty() {
        return 0;
    }
    let done = items.iter().filter(|i| i.satisfied).count();
    ((done * 100) / items.len()) as u32
}

/// Evaluates live ISO 21001:2025 compliance readiness across Clauses 4–10.
pub fn compute_eoms_readiness_score(
    conn: &Connection,
    academic_year: &str,
) -> Result<EomsReadinessReport, AppError> {
    let scope_n = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_governance_records WHERE record_kind='scope' AND status='active'",
        &[],
    );
    let context_n = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_governance_records WHERE record_kind='context_issue' AND status='active'",
        &[],
    );
    let parties_n = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_governance_records WHERE record_kind='interested_party' AND status='active'",
        &[],
    );
    let policy_n = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_governance_records WHERE record_kind='policy' AND status='active'",
        &[],
    );
    let raci_n = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_governance_records WHERE record_kind='raci_role' AND status='active'",
        &[],
    );
    let risk_n = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_planning_items WHERE item_kind IN ('risk','opportunity')",
        &[],
    );
    let obj_n = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_planning_items WHERE item_kind='objective'",
        &[],
    );
    let cpd_summary = compute_educator_cpd_summary(conn, academic_year).unwrap_or_default();
    let cpd_ok_n = cpd_summary.iter().filter(|t| t.compliant_50hr).count();
    let cpd_satisfied = !cpd_summary.is_empty() && cpd_ok_n == cpd_summary.len();
    let doc_n = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_documented_info WHERE lifecycle_status='active'",
        &[],
    );
    let provider_n = count_query(conn, "SELECT COUNT(*) FROM external_providers", &[]);
    let iep_n = count_query(
        conn,
        "SELECT COUNT(*) FROM student_ieps WHERE status='active'",
        &[],
    );
    let gate_n = count_query(
        conn,
        "SELECT COUNT(*) FROM assessment_governance WHERE gov_kind IN ('curriculum_gate','moderation','result_release')",
        &[],
    );
    let sat = aggregate_three_group_satisfaction(conn, academic_year)?;
    let audit_n = count_query(conn, "SELECT COUNT(*) FROM eoms_internal_audits", &[]);
    let open_major_nc_count = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_internal_audits WHERE finding_type='major_nc' AND status!='closed'",
        &[],
    );
    let mrm_n = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_management_reviews",
        &[],
    );
    let open_capa_count = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_nonconformities_capa WHERE status!='closed'",
        &[],
    );
    let capa_total = count_query(conn, "SELECT COUNT(*) FROM eoms_nonconformities_capa", &[]);

    let clauses = vec![
        ClauseReadiness {
            clause: "Clause 4".into(),
            title: "Context, Scope & Interested Parties".into(),
            score_pct: 0,
            items: vec![
                ClauseChecklistItem {
                    id: "c4_scope".into(),
                    label: "EOMS Scope defined".into(),
                    satisfied: scope_n > 0,
                    count: scope_n,
                    target_tab: "governance".into(),
                },
                ClauseChecklistItem {
                    id: "c4_context".into(),
                    label: "Internal/external & climate issues logged".into(),
                    satisfied: context_n > 0,
                    count: context_n,
                    target_tab: "governance".into(),
                },
                ClauseChecklistItem {
                    id: "c4_parties".into(),
                    label: "Learners & beneficiaries register active".into(),
                    satisfied: parties_n > 0,
                    count: parties_n,
                    target_tab: "governance".into(),
                },
            ],
        },
        ClauseReadiness {
            clause: "Clause 5".into(),
            title: "Leadership, Policy & Ethical Conduct".into(),
            score_pct: 0,
            items: vec![
                ClauseChecklistItem {
                    id: "c5_policy".into(),
                    label: "Educational Policy approved".into(),
                    satisfied: policy_n > 0,
                    count: policy_n,
                    target_tab: "governance".into(),
                },
                ClauseChecklistItem {
                    id: "c5_raci".into(),
                    label: "EOMS roles & RACI authorities defined".into(),
                    satisfied: raci_n > 0,
                    count: raci_n,
                    target_tab: "governance".into(),
                },
            ],
        },
        ClauseReadiness {
            clause: "Clause 6".into(),
            title: "Risks, Objectives & Change Planning".into(),
            score_pct: 0,
            items: vec![
                ClauseChecklistItem {
                    id: "c6_risk".into(),
                    label: "Risk & Opportunity register populated".into(),
                    satisfied: risk_n > 0,
                    count: risk_n,
                    target_tab: "governance".into(),
                },
                ClauseChecklistItem {
                    id: "c6_obj".into(),
                    label: "SMART Educational Objectives tracked".into(),
                    satisfied: obj_n > 0,
                    count: obj_n,
                    target_tab: "governance".into(),
                },
            ],
        },
        ClauseReadiness {
            clause: "Clause 7".into(),
            title: "Educator CPD & Documented Information".into(),
            score_pct: 0,
            items: vec![
                ClauseChecklistItem {
                    id: "c7_cpd".into(),
                    label: "All educators meet NEP 2020 50-hr CPD".into(),
                    satisfied: cpd_satisfied,
                    count: cpd_ok_n,
                    target_tab: "support".into(),
                },
                ClauseChecklistItem {
                    id: "c7_docs".into(),
                    label: "Documented Information Register active".into(),
                    satisfied: doc_n > 0,
                    count: doc_n,
                    target_tab: "support".into(),
                },
            ],
        },
        ClauseReadiness {
            clause: "Clause 8".into(),
            title: "IEP Accommodations & Assessment Integrity".into(),
            score_pct: 0,
            items: vec![
                ClauseChecklistItem {
                    id: "c8_iep".into(),
                    label: "Inclusive Education (IEP / RPwD) records active".into(),
                    satisfied: iep_n > 0,
                    count: iep_n,
                    target_tab: "operations".into(),
                },
                ClauseChecklistItem {
                    id: "c8_assess".into(),
                    label: "Curriculum gate / moderation / release active".into(),
                    satisfied: gate_n > 0,
                    count: gate_n,
                    target_tab: "operations".into(),
                },
                ClauseChecklistItem {
                    id: "c8_providers".into(),
                    label: "External providers evaluated".into(),
                    satisfied: provider_n > 0,
                    count: provider_n,
                    target_tab: "support".into(),
                },
            ],
        },
        ClauseReadiness {
            clause: "Clause 9".into(),
            title: "Satisfaction, Internal Audit & Management Review".into(),
            score_pct: 0,
            items: vec![
                ClauseChecklistItem {
                    id: "c9_sat".into(),
                    label: "All 3 satisfaction groups surveyed".into(),
                    satisfied: sat.all_groups_covered,
                    count: 3 - sat.missing_groups.len(),
                    target_tab: "audit".into(),
                },
                ClauseChecklistItem {
                    id: "c9_audit".into(),
                    label: "Internal Audit cycle recorded".into(),
                    satisfied: audit_n > 0,
                    count: audit_n,
                    target_tab: "audit".into(),
                },
                ClauseChecklistItem {
                    id: "c9_mrm".into(),
                    label: "Management Review held".into(),
                    satisfied: mrm_n > 0,
                    count: mrm_n,
                    target_tab: "improvement".into(),
                },
            ],
        },
        ClauseReadiness {
            clause: "Clause 10".into(),
            title: "Nonconformity, CAPA & Continual Improvement".into(),
            score_pct: 0,
            items: vec![
                ClauseChecklistItem {
                    id: "c10_no_major".into(),
                    label: "Zero open Major Nonconformities".into(),
                    satisfied: open_major_nc_count == 0,
                    count: open_major_nc_count,
                    target_tab: "improvement".into(),
                },
                ClauseChecklistItem {
                    id: "c10_capa".into(),
                    label: "CAPA workflow active".into(),
                    satisfied: capa_total > 0 || open_major_nc_count == 0,
                    count: capa_total,
                    target_tab: "improvement".into(),
                },
            ],
        },
    ]
    .into_iter()
    .map(|mut c| {
        c.score_pct = clause_score(&c.items);
        c
    })
    .collect::<Vec<_>>();

    let overall_score_pct = if clauses.is_empty() {
        0
    } else {
        clauses.iter().map(|c| c.score_pct).sum::<u32>() / clauses.len() as u32
    };

    let mut top_blockers = Vec::new();
    for c in &clauses {
        for item in &c.items {
            if !item.satisfied && top_blockers.len() < 5 {
                top_blockers.push(format!("{}: {}", c.clause, item.label));
            }
        }
    }

    Ok(EomsReadinessReport {
        academic_year: academic_year.to_string(),
        overall_score_pct,
        clauses,
        top_blockers,
        open_capa_count,
        open_major_nc_count,
        generated_at: Utc::now().to_rfc3339(),
    })
}

/// Clause 8.5.5 / Ethical Conduct: checks if an educator has a declared Conflict of Interest
/// with a student before grading or moderating their assessment.
pub fn check_grader_conflict_of_interest(
    conn: &Connection,
    grader_id: &str,
    student_id: &str,
) -> Result<CoiCheckResult, AppError> {
    if !table_exists(conn, "assessment_governance") {
        return Ok(CoiCheckResult {
            has_conflict: false,
            severity: "none".into(),
            reason: None,
            requires_second_marker: false,
        });
    }
    let mut stmt = conn.prepare(
        "SELECT payload FROM assessment_governance
         WHERE gov_kind = 'coi_declaration' AND status != 'dismissed'",
    )?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    for raw in rows.flatten() {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            let declared_grader = val
                .get("grader_id")
                .or_else(|| val.get("teacher_id"))
                .or_else(|| val.get("target_entity_id"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let declared_student = val
                .get("student_id")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if declared_grader == grader_id && declared_student == student_id {
                let reason = val
                    .get("reason")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Declared conflict of interest between grader and learner")
                    .to_string();
                return Ok(CoiCheckResult {
                    has_conflict: true,
                    severity: "blocked".into(),
                    reason: Some(reason),
                    requires_second_marker: true,
                });
            }
        }
    }
    Ok(CoiCheckResult {
        has_conflict: false,
        severity: "none".into(),
        reason: None,
        requires_second_marker: false,
    })
}

/// Clause 8.5.1.2 (RPwD Act 2016): resolves active IEP exam accommodations for a student.
/// Standard CBSE/NCERT norm: `extra_time_percent = 33` yields +20 mins per 60 mins.
pub fn resolve_student_exam_accommodations(
    conn: &Connection,
    student_id: &str,
    base_duration_mins: u32,
) -> Result<ExamAccommodationPlan, AppError> {
    if !table_exists(conn, "student_ieps") {
        return Ok(ExamAccommodationPlan {
            student_id: student_id.to_string(),
            has_active_iep: false,
            base_duration_mins,
            extra_time_percent: 0,
            adjusted_duration_mins: base_duration_mins,
            requires_scribe: false,
            indic_tts_enabled: false,
            large_print: false,
            modified_rubric_id: None,
            summary_badge: None,
        });
    }

    let row: Option<(i64, i64, String)> = conn
        .query_row(
            "SELECT extra_time_percent, requires_scribe, payload
             FROM student_ieps
             WHERE student_id = ?1 AND status = 'active'
             ORDER BY updated_at DESC LIMIT 1",
            params![student_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok();

    let Some((extra_pct_i64, scribe_i64, payload_str)) = row else {
        return Ok(ExamAccommodationPlan {
            student_id: student_id.to_string(),
            has_active_iep: false,
            base_duration_mins,
            extra_time_percent: 0,
            adjusted_duration_mins: base_duration_mins,
            requires_scribe: false,
            indic_tts_enabled: false,
            large_print: false,
            modified_rubric_id: None,
            summary_badge: None,
        });
    };

    let extra_time_percent = extra_pct_i64.clamp(0, 100) as u32;
    let extra_mins = if extra_time_percent > 0 && base_duration_mins > 0 {
        (base_duration_mins * extra_time_percent + 99) / 100
    } else {
        0
    };
    let adjusted_duration_mins = base_duration_mins + extra_mins;
    let payload: Value = serde_json::from_str(&payload_str).unwrap_or_else(|_| json!({}));
    let requires_scribe = scribe_i64 != 0;
    let indic_tts_enabled = payload
        .get("indic_tts_enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let large_print = payload
        .get("large_print")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let modified_rubric_id = payload
        .get("modified_rubric_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);

    let mut badge_parts = Vec::new();
    if extra_time_percent > 0 {
        badge_parts.push(format!("+{extra_time_percent}% Time"));
    }
    if requires_scribe {
        badge_parts.push("Scribe".into());
    }
    if indic_tts_enabled {
        badge_parts.push("Indic TTS".into());
    }
    if large_print {
        badge_parts.push("Large Print".into());
    }
    let summary_badge = if badge_parts.is_empty() {
        Some("IEP Active".into())
    } else {
        Some(format!("IEP: {}", badge_parts.join(" / ")))
    };

    Ok(ExamAccommodationPlan {
        student_id: student_id.to_string(),
        has_active_iep: true,
        base_duration_mins,
        extra_time_percent,
        adjusted_duration_mins,
        requires_scribe,
        indic_tts_enabled,
        large_print,
        modified_rubric_id,
        summary_badge,
    })
}

/// Clause 7.2: aggregates NEP 2020 50-hour/year CPD hours and qualifications per educator.
pub fn compute_educator_cpd_summary(
    conn: &Connection,
    academic_year: &str,
) -> Result<Vec<EducatorCpdStatus>, AppError> {
    let mut teachers: Vec<(String, String)> = Vec::new();
    if table_exists(conn, "teachers") {
        let mut stmt = conn.prepare("SELECT id, payload FROM teachers ORDER BY id ASC")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for item in rows.flatten() {
            let (id, raw) = item;
            let name = serde_json::from_str::<Value>(&raw)
                .ok()
                .and_then(|v| {
                    v.get("full_name")
                        .or_else(|| v.get("name"))
                        .and_then(|s| s.as_str())
                        .map(String::from)
                })
                .unwrap_or_else(|| id.clone());
            teachers.push((id, name));
        }
    }

    let mut out = Vec::new();
    for (tid, tname) in teachers {
        let total_cpd_hours: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(cpd_hours), 0.0) FROM educator_competencies
                 WHERE teacher_id = ?1 AND academic_year = ?2 AND record_type IN ('cpd_training', 'cpd_workshop')",
                params![tid, academic_year],
                |r| r.get(0),
            )
            .unwrap_or(0.0);
        let qualifications_count = count_query(
            conn,
            "SELECT COUNT(*) FROM educator_competencies WHERE teacher_id = ?1 AND record_type = 'qualification'",
            &[&tid],
        );
        let gap_count = count_query(
            conn,
            "SELECT COUNT(*) FROM educator_competencies WHERE teacher_id = ?1 AND academic_year = ?2 AND record_type = 'competency_gap'",
            &[&tid, &academic_year],
        );
        let compliant_50hr = total_cpd_hours >= 50.0;
        let flagged_reason = if !compliant_50hr {
            Some(format!(
                "CPD {:.1}/50.0 hrs ({:.1} hrs short)",
                total_cpd_hours,
                (50.0 - total_cpd_hours).max(0.0)
            ))
        } else if qualifications_count == 0 {
            Some("Missing B.Ed/TET/CTET verification record".into())
        } else {
            None
        };

        out.push(EducatorCpdStatus {
            teacher_id: tid,
            teacher_name: tname,
            academic_year: academic_year.to_string(),
            total_cpd_hours,
            target_cpd_hours: 50.0,
            compliant_50hr,
            qualifications_count,
            gap_count,
            flagged_reason,
        });
    }
    Ok(out)
}

/// Helper linking flagged Manage Learn classroom observation items directly into
/// an ISO 21001 EOMS Nonconformity & CAPA record payload (Clause 10).
pub fn build_observation_capa_payload(
    observation_id: &str,
    observation_title: &str,
    flagged_items: &[String],
    severity: Option<&str>,
    owner_id: &str,
    due_date: &str,
    created_by: &str,
) -> Value {
    let findings = if flagged_items.is_empty() {
        "Flagged during classroom observation".to_string()
    } else {
        flagged_items.join("; ")
    };
    json!({
        "source_kind": "manage_learn_observation",
        "source_observation_id": observation_id,
        "clause_ref": "Clause 10",
        "title": format!("Observation CAPA: {observation_title}"),
        "description": findings,
        "severity": severity.unwrap_or("minor"),
        "status": "open",
        "owner_id": owner_id,
        "due_date": due_date,
        "root_cause": "",
        "corrective_action": "",
        "created_by": created_by,
    })
}

/// Clause 9.1.2: aggregates satisfaction across Learners, Beneficiaries, and Staff,
/// explicitly flagging any group with zero responses.
pub fn aggregate_three_group_satisfaction(
    conn: &Connection,
    academic_year: &str,
) -> Result<ThreeGroupSatisfactionSummary, AppError> {
    let mut groups = Vec::new();
    let mut missing_groups = Vec::new();

    for grp in ["learner", "beneficiary", "staff"] {
        let mut ratings = Vec::new();
        let mut promoters = 0usize;
        let mut passives = 0usize;
        let mut detractors = 0usize;

        if table_exists(conn, "eoms_satisfaction_surveys") {
            let mut stmt = conn.prepare(
                "SELECT overall_rating, payload FROM eoms_satisfaction_surveys
                 WHERE respondent_group = ?1 AND academic_year = ?2",
            )?;
            let rows = stmt.query_map(params![grp, academic_year], |r| {
                Ok((r.get::<_, f64>(0)?, r.get::<_, String>(1)?))
            })?;
            for item in rows.flatten() {
                let (rating, raw) = item;
                ratings.push(rating);
                let nps = serde_json::from_str::<Value>(&raw)
                    .ok()
                    .and_then(|v| v.get("nps_score").and_then(|n| n.as_i64()));
                if let Some(score) = nps {
                    if score >= 9 {
                        promoters += 1;
                    } else if score >= 7 {
                        passives += 1;
                    } else {
                        detractors += 1;
                    }
                } else if rating >= 4.5 {
                    promoters += 1;
                } else if rating >= 3.5 {
                    passives += 1;
                } else {
                    detractors += 1;
                }
            }
        }

        let response_count = ratings.len();
        let mean_rating = if response_count == 0 {
            0.0
        } else {
            ((ratings.iter().sum::<f64>() / response_count as f64) * 100.0).round() / 100.0
        };
        let missing_responses = response_count == 0;
        if missing_responses {
            missing_groups.push(grp.to_string());
        }

        groups.push(SatisfactionGroupMetric {
            group: grp.to_string(),
            response_count,
            mean_rating,
            missing_responses,
            nps_promoters: promoters,
            nps_passives: passives,
            nps_detractors: detractors,
        });
    }

    Ok(ThreeGroupSatisfactionSummary {
        academic_year: academic_year.to_string(),
        all_groups_covered: missing_groups.is_empty(),
        missing_groups,
        groups,
    })
}

/// Clause 9.2: prevents auditors from auditing processes/documents they own.
pub fn validate_auditor_independence(
    conn: &Connection,
    auditor_id: &str,
    clause_ref: &str,
    owner_id: Option<&str>,
) -> Result<IndependenceCheck, AppError> {
    let trimmed_auditor = auditor_id.trim();
    if trimmed_auditor.is_empty() {
        return Ok(IndependenceCheck {
            independent: false,
            reason: Some("Auditor ID is required for independence check".into()),
        });
    }
    if let Some(owner) = owner_id.map(str::trim).filter(|s| !s.is_empty()) {
        if owner.eq_ignore_ascii_case(trimmed_auditor) {
            return Ok(IndependenceCheck {
                independent: false,
                reason: Some(format!(
                    "Auditor '{trimmed_auditor}' cannot self-audit {clause_ref} (process owner)"
                )),
            });
        }
    }
    if table_exists(conn, "eoms_documented_info") {
        let owns_doc: usize = count_query(
            conn,
            "SELECT COUNT(*) FROM eoms_documented_info
             WHERE clause_ref = ?1 AND lower(json_extract(payload, '$.owner_id')) = lower(?2)",
            &[&clause_ref, &trimmed_auditor],
        );
        if owns_doc > 0 {
            return Ok(IndependenceCheck {
                independent: false,
                reason: Some(format!(
                    "Auditor '{trimmed_auditor}' owns controlled document(s) under {clause_ref}"
                )),
            });
        }
    }
    Ok(IndependenceCheck {
        independent: true,
        reason: None,
    })
}

/// Clause 9.3.2: auto-compiles a Management Review Packet from live SQLCipher KPIs.
pub fn generate_management_review_packet(
    conn: &Connection,
    academic_year: &str,
) -> Result<ManagementReviewPacket, AppError> {
    let readiness = compute_eoms_readiness_score(conn, academic_year)?;
    let satisfaction = aggregate_three_group_satisfaction(conn, academic_year)?;
    let cpd = compute_educator_cpd_summary(conn, academic_year)?;
    let educator_cpd_compliant_count = cpd.iter().filter(|t| t.compliant_50hr).count();

    let context_issues_count = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_governance_records WHERE record_kind='context_issue' AND status='active'",
        &[],
    );
    let climate_issues_count = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_governance_records
         WHERE record_kind='context_issue' AND lower(COALESCE(json_extract(payload,'$.issue_type'),''))='climate'",
        &[],
    );
    let interested_parties_count = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_governance_records WHERE record_kind='interested_party'",
        &[],
    );
    let open_risks_count = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_planning_items WHERE item_kind='risk' AND status!='closed'",
        &[],
    );
    let objectives_count = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_planning_items WHERE item_kind='objective'",
        &[],
    );
    let active_ieps_count = count_query(
        conn,
        "SELECT COUNT(*) FROM student_ieps WHERE status='active'",
        &[],
    );
    let grade_appeals_open = count_query(
        conn,
        "SELECT COUNT(*) FROM assessment_governance WHERE gov_kind='grade_appeal' AND status!='closed'",
        &[],
    );
    let internal_audit_findings_count =
        count_query(conn, "SELECT COUNT(*) FROM eoms_internal_audits", &[]);
    let open_major_ncs = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_internal_audits WHERE finding_type='major_nc' AND status!='closed'",
        &[],
    );
    let open_capas = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_nonconformities_capa WHERE status!='closed'",
        &[],
    );
    let closed_capas = count_query(
        conn,
        "SELECT COUNT(*) FROM eoms_nonconformities_capa WHERE status='closed'",
        &[],
    );
    let external_providers_count = count_query(conn, "SELECT COUNT(*) FROM external_providers", &[]);
    let active_students_count = if table_exists(conn, "students") {
        count_query(conn, "SELECT COUNT(*) FROM students", &[])
    } else {
        0
    };

    let mut recommended_actions = Vec::new();
    if !satisfaction.all_groups_covered {
        recommended_actions.push(format!(
            "Collect satisfaction surveys for missing group(s): {}",
            satisfaction.missing_groups.join(", ")
        ));
    }
    if educator_cpd_compliant_count < cpd.len() {
        recommended_actions.push(format!(
            "Schedule NISHTHA/CPD hours for {} educator(s) below NEP 2020 50-hr target",
            cpd.len() - educator_cpd_compliant_count
        ));
    }
    if open_major_ncs > 0 {
        recommended_actions.push(format!(
            "Prioritize closure of {open_major_ncs} open Major Nonconformity finding(s)"
        ));
    }
    if grade_appeals_open > 0 {
        recommended_actions.push(format!(
            "Review and resolve {grade_appeals_open} pending learner grade appeal(s)"
        ));
    }

    Ok(ManagementReviewPacket {
        academic_year: academic_year.to_string(),
        generated_at: Utc::now().to_rfc3339(),
        readiness_score_pct: readiness.overall_score_pct,
        context_issues_count,
        climate_issues_count,
        interested_parties_count,
        open_risks_count,
        objectives_count,
        educator_cpd_compliant_count,
        educator_total_count: cpd.len(),
        satisfaction,
        active_ieps_count,
        grade_appeals_open,
        internal_audit_findings_count,
        open_major_ncs,
        open_capas,
        closed_capas,
        external_providers_count,
        active_students_count,
        recommended_actions,
    })
}

fn validate_bundle_output_path(output_path: &Path) -> Result<PathBuf, AppError> {
    let raw = output_path.to_string_lossy();
    if raw.trim().is_empty() {
        return Err(AppError::Validation("Audit bundle output path cannot be empty".into()));
    }
    if output_path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(AppError::Security(
            "Audit bundle output path must not contain parent directory traversal ('..')".into(),
        ));
    }
    let lower = raw.replace('\\', "/").to_ascii_lowercase();
    for blocked in ["/system", "/etc", "/usr", "/bin", "/sbin", "/library", "c:/windows"] {
        if lower == blocked || lower.starts_with(&format!("{blocked}/")) {
            return Err(AppError::Security(format!(
                "Audit bundle path cannot target protected OS directory: {blocked}"
            )));
        }
    }
    if (lower == "/var" || lower.starts_with("/var/")) && !lower.starts_with("/var/folders/") {
        return Err(AppError::Security(
            "Audit bundle path cannot target protected OS directory: /var".into(),
        ));
    }
    Ok(output_path.to_path_buf())
}

fn dump_table_rows(conn: &Connection, table: &str) -> Vec<Value> {
    if !table_exists(conn, table) {
        return Vec::new();
    }
    let sql = format!("SELECT id, payload, created_at FROM {table}");
    let Ok(mut stmt) = conn.prepare(&sql) else {
        return Vec::new();
    };
    let Ok(rows) = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    }) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in rows.flatten() {
        let (id, raw, created_at) = item;
        let payload = serde_json::from_str::<Value>(&raw).unwrap_or_else(|_| json!({}));
        out.push(json!({ "id": id, "created_at": created_at, "payload": payload }));
    }
    out
}

/// Exports a SHA-256 checksummed JSON audit evidence bundle covering ISO 21001:2025 Clauses 4–10.
pub fn export_iso21001_audit_bundle(
    conn: &Connection,
    academic_year: &str,
    output_path: &Path,
) -> Result<AuditBundleReceipt, AppError> {
    let safe_path = validate_bundle_output_path(output_path)?;
    if let Some(parent) = safe_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }

    let tables = [
        "eoms_governance_records",
        "eoms_planning_items",
        "educator_competencies",
        "eoms_documented_info",
        "external_providers",
        "student_ieps",
        "assessment_governance",
        "eoms_satisfaction_surveys",
        "eoms_internal_audits",
        "eoms_nonconformities_capa",
        "eoms_management_reviews",
        "audit_logs",
    ];

    let mut data_map = serde_json::Map::new();
    let mut record_counts = Vec::new();
    for tbl in tables {
        let rows = dump_table_rows(conn, tbl);
        record_counts.push((tbl.to_string(), rows.len()));
        data_map.insert(tbl.to_string(), Value::Array(rows));
    }

    let readiness = compute_eoms_readiness_score(conn, academic_year)?;
    let packet = generate_management_review_packet(conn, academic_year)?;
    let exported_at = Utc::now().to_rfc3339();

    let bundle = json!({
        "standard": "ISO 21001:2025 (EOMS Edition 2)",
        "indian_alignment": ["NEP 2020", "CBSE SQAAF", "RPwD Act 2016", "NISHTHA CPD", "DPDP Act 2023"],
        "academic_year": academic_year,
        "exported_at": exported_at,
        "readiness_report": readiness,
        "management_review_packet": packet,
        "evidence_tables": data_map,
    });
    let bytes = serde_json::to_vec_pretty(&bundle)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let sha256_hex = hex::encode(hasher.finalize());

    std::fs::write(&safe_path, &bytes)?;

    Ok(AuditBundleReceipt {
        output_path: safe_path.to_string_lossy().to_string(),
        academic_year: academic_year.to_string(),
        sha256_hex,
        record_counts,
        exported_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::db::init_pool;
    use uuid::Uuid;

    fn setup_pool() -> (PathBuf, crate::storage::db::DbPool) {
        let db = std::env::temp_dir().join(format!("mcraft_iso21001_{}.db", Uuid::new_v4()));
        let pool = init_pool(&db, "0123456789abcdef".repeat(4)).expect("init pool");
        (db, pool)
    }

    #[test]
    fn test_readiness_empty_vs_populated_and_satisfaction() {
        let (db, pool) = setup_pool();
        let conn = pool.get().unwrap();

        let empty = compute_eoms_readiness_score(&conn, "2026-27").unwrap();
        assert!(empty.overall_score_pct < 50);
        assert!(!empty.top_blockers.is_empty());

        let sat_empty = aggregate_three_group_satisfaction(&conn, "2026-27").unwrap();
        assert!(!sat_empty.all_groups_covered);
        assert_eq!(sat_empty.missing_groups.len(), 3);

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO eoms_governance_records (id, payload, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params!["gov_scope", json!({"record_kind":"scope","status":"active","academic_year":"2026-27"}).to_string(), now, now],
        ).unwrap();
        conn.execute(
            "INSERT INTO eoms_satisfaction_surveys (id, payload, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params!["sat_1", json!({"respondent_group":"learner","academic_year":"2026-27","overall_rating":4.6}).to_string(), now, now],
        ).unwrap();
        let sat_partial = aggregate_three_group_satisfaction(&conn, "2026-27").unwrap();
        assert!(!sat_partial.all_groups_covered);
        assert_eq!(sat_partial.missing_groups, vec!["beneficiary", "staff"]);

        let pop = compute_eoms_readiness_score(&conn, "2026-27").unwrap();
        assert!(pop.overall_score_pct >= empty.overall_score_pct);

        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn test_iep_exam_accommodations_and_coi_and_auditor_independence() {
        let (db, pool) = setup_pool();
        let conn = pool.get().unwrap();
        let now = Utc::now().to_rfc3339();

        conn.execute(
            "INSERT INTO student_ieps (id, payload, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params![
                "iep_1",
                json!({
                    "student_id": "stu_rpwd_1",
                    "class_id": "cls_10",
                    "academic_year": "2026-27",
                    "extra_time_percent": 33,
                    "requires_scribe": 1,
                    "indic_tts_enabled": true,
                    "status": "active"
                }).to_string(),
                now,
                now
            ],
        ).unwrap();

        let plan = resolve_student_exam_accommodations(&conn, "stu_rpwd_1", 60).unwrap();
        assert!(plan.has_active_iep);
        assert_eq!(plan.adjusted_duration_mins, 80); // 60 + ceil(60*33/100) = 60 + 20 = 80
        assert!(plan.requires_scribe);
        assert!(plan.indic_tts_enabled);

        conn.execute(
            "INSERT INTO assessment_governance (id, payload, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params![
                "coi_1",
                json!({
                    "gov_kind": "coi_declaration",
                    "grader_id": "tch_1",
                    "student_id": "stu_rpwd_1",
                    "reason": "Parent teaches same class",
                    "status": "active"
                }).to_string(),
                now,
                now
            ],
        ).unwrap();

        let coi = check_grader_conflict_of_interest(&conn, "tch_1", "stu_rpwd_1").unwrap();
        assert!(coi.has_conflict);
        assert!(coi.requires_second_marker);

        let ind_bad = validate_auditor_independence(&conn, "tch_1", "Clause 7", Some("tch_1")).unwrap();
        assert!(!ind_bad.independent);
        let ind_ok = validate_auditor_independence(&conn, "tch_2", "Clause 7", Some("tch_1")).unwrap();
        assert!(ind_ok.independent);

        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn test_management_review_packet_and_bundle_traversal_guard() {
        let (db, pool) = setup_pool();
        let conn = pool.get().unwrap();

        let packet = generate_management_review_packet(&conn, "2026-27").unwrap();
        assert_eq!(packet.academic_year, "2026-27");
        assert!(!packet.recommended_actions.is_empty());

        let bad_path = Path::new("/tmp/../../etc/evil_bundle.json");
        assert!(export_iso21001_audit_bundle(&conn, "2026-27", bad_path).is_err());

        let good_path = std::env::temp_dir().join(format!("mcraft_bundle_{}.json", Uuid::new_v4()));
        let receipt = export_iso21001_audit_bundle(&conn, "2026-27", &good_path).unwrap();
        assert_eq!(receipt.sha256_hex.len(), 64);
        assert!(good_path.exists());
        let _ = std::fs::remove_file(&good_path);
        let _ = std::fs::remove_file(&db);
    }
}
