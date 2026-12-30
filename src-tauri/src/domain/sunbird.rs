//! Sunbird ED-aligned Indian Education Standards domain structs (Schema V21).
//! Clean-room MIT-compatible local-first data structures covering:
//! - Dual Taxonomy Frameworks (Organisational vs Target Frameworks)
//! - Phygital DIAL Codes
//! - Organised Collections & Trackable Course Batches (Cohorts)
//! - Verifiable Credentials (Ed25519 offline signed)
//! - Manage Learn (Programs, Improvement Projects, Surveys & Rubric Observations)
//! - CoKreat Asset Sourcing & Two-Level Review Queue
//! - SB-Forms Declarative Form Configs
//! - DPDP-Compliant Local Telemetry Envelope
//! - Offline Deterministic Chatbot Flows (UCI pattern)

use serde::{Deserialize, Serialize};
use serde_json::Value;

// ---------------------------------------------------------------------------
// 1. Dual Taxonomy Frameworks & Cross-Board Tagging
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct FrameworkRef {
    pub board: String,
    #[serde(default = "default_medium")]
    pub medium: String,
    #[serde(default)]
    pub grade: String,
    #[serde(default)]
    pub subject: String,
}

fn default_medium() -> String {
    "English".to_string()
}

fn default_audience() -> String {
    "student".to_string()
}

fn default_primary_category() -> String {
    "Learning Resource".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxonomyMappingPayload {
    pub entity_type: String, // "ncert_book" | "ncert_chapter" | "course_module" | "study_plan" | "question_bank" | "collection" | "exam_paper"
    pub entity_id: String,
    #[serde(default = "default_primary_category")]
    pub primary_category: String,
    #[serde(default)]
    pub additional_categories: Vec<String>,
    #[serde(default = "default_audience")]
    pub audience_type: String, // "student" | "teacher" | "parent" | "administrator"
    #[serde(default)]
    pub program_tags: Vec<String>,
    #[serde(default)]
    pub learning_outcomes: Vec<String>,
    pub organisational_framework: FrameworkRef,
    #[serde(default)]
    pub target_frameworks: Vec<FrameworkRef>,
}

// ---------------------------------------------------------------------------
// 2. Phygital DIAL Codes
// ---------------------------------------------------------------------------

fn default_active_status() -> String {
    "active".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DialCodePayload {
    pub code: String,
    pub target_entity_type: String, // "ncert_chapter" | "ncert_book" | "exam_paper" | "note" | "slide_deck" | "quiz" | "collection"
    pub target_entity_id: String,
    pub label: String,
    #[serde(default)]
    pub board_code: Option<String>,
    #[serde(default)]
    pub grade: Option<String>,
    #[serde(default)]
    pub subject_code: Option<String>,
    #[serde(default = "default_active_status")]
    pub status: String, // "active" | "revoked"
    #[serde(default)]
    pub scan_count: u64,
    #[serde(default)]
    pub last_scanned_at: Option<String>,
}

// ---------------------------------------------------------------------------
// 3. Organised Collections & Trackable Course Batches
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionNode {
    pub id: String,
    pub title: String,
    pub node_kind: String, // "unit" | "chapter" | "topic" | "asset"
    #[serde(default)]
    pub asset_type: Option<String>, // "ncert_book" | "note" | "slide_deck" | "mind_map" | "test" | "scorm"
    #[serde(default)]
    pub asset_id: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub dial_code: Option<String>,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub children: Vec<CollectionNode>,
}

fn default_draft() -> String {
    "draft".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentCollectionPayload {
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub collection_kind: String, // "textbook" | "playlist" | "course" | "cpd_training" | "bridge_course"
    #[serde(default)]
    pub is_trackable: bool,
    #[serde(default = "default_draft")]
    pub review_status: String, // "draft" | "submitted" | "dept_review" | "admin_review" | "published" | "changes_requested" | "rejected"
    #[serde(default)]
    pub owner_id: String,
    #[serde(default)]
    pub board_code: Option<String>,
    #[serde(default)]
    pub grade_level: Option<String>,
    #[serde(default)]
    pub subject_code: Option<String>,
    #[serde(default)]
    pub estimated_hours: f64,
    #[serde(default)]
    pub nodes: Vec<CollectionNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchRule {
    #[serde(default = "default_completion_pct")]
    pub min_progress_percent: f64,
    #[serde(default)]
    pub min_score_percent: Option<f64>,
    #[serde(default)]
    pub auto_issue_credential: bool,
}

fn default_completion_pct() -> f64 {
    100.0
}

impl Default for BatchRule {
    fn default() -> Self {
        Self {
            min_progress_percent: 100.0,
            min_score_percent: None,
            auto_issue_credential: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchLearnerProgress {
    pub learner_id: String,
    #[serde(default = "default_student_type")]
    pub learner_type: String, // "student" | "teacher"
    #[serde(default)]
    pub learner_name: String,
    #[serde(default)]
    pub progress_percent: f64,
    #[serde(default)]
    pub best_score_percent: Option<f64>,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub merit_qualified: bool,
    #[serde(default)]
    pub cpd_hours_logged: bool,
    #[serde(default)]
    pub updated_at: Option<String>,
}

fn default_student_type() -> String {
    "student".to_string()
}

fn default_open_status() -> String {
    "open".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseBatchPayload {
    pub collection_id: String,
    pub name: String,
    #[serde(default = "default_enrollment_open")]
    pub enrollment_type: String, // "open" | "invite_only"
    #[serde(default = "default_open_status")]
    pub status: String, // "upcoming" | "open" | "closed"
    pub start_date: String,
    pub end_date: String,
    #[serde(default)]
    pub mentor_ids: Vec<String>,
    #[serde(default)]
    pub academic_year: String,
    #[serde(default)]
    pub completion_rule: BatchRule,
    #[serde(default)]
    pub merit_rule: Option<BatchRule>,
    #[serde(default)]
    pub learners: Vec<BatchLearnerProgress>,
}

fn default_enrollment_open() -> String {
    "open".to_string()
}

// ---------------------------------------------------------------------------
// 4. Verifiable Credentials (Ed25519 Signed Offline Certificates)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssuedCredentialPayload {
    pub cert_code: String,
    pub credential_type: String, // "completion" | "merit" | "cpd" | "participation"
    #[serde(default = "default_student_type")]
    pub recipient_type: String, // "student" | "teacher"
    pub recipient_id: String,
    pub recipient_name: String,
    pub issuer_name: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub source_batch_id: Option<String>,
    #[serde(default)]
    pub source_collection_id: Option<String>,
    #[serde(default)]
    pub score_percent: Option<f64>,
    #[serde(default)]
    pub cpd_hours: Option<f64>,
    pub issued_at: String,
    pub public_key_b64: String,
    pub canonical_json: String,
    pub signature_b64: String,
    #[serde(default)]
    pub revoked: bool,
    #[serde(default)]
    pub revoked_reason: Option<String>,
    #[serde(default)]
    pub revoked_at: Option<String>,
}

// ---------------------------------------------------------------------------
// 5. Manage Learn: Programs, Projects, Observations & Surveys
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MlProgramPayload {
    pub program_code: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub category: String, // "SQAAF" | "FLN" | "CPD" | "Safety" | "Inclusion" | "General"
    #[serde(default = "default_active_status")]
    pub status: String, // "draft" | "active" | "completed" | "archived"
    pub start_date: String,
    pub end_date: String,
    #[serde(default)]
    pub coordinator_id: Option<String>,
    #[serde(default)]
    pub target_roles: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MlProjectTask {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub status: String, // "todo" | "in_progress" | "done"
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub evidence_note: Option<String>,
    #[serde(default)]
    pub evidence_ref: Option<String>,
}

fn default_not_started() -> String {
    "not_started".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MlProjectPayload {
    #[serde(default)]
    pub program_id: Option<String>,
    #[serde(default)]
    pub linked_observation_id: Option<String>,
    #[serde(default)]
    pub linked_capa_id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub objective: String,
    pub owner_id: String,
    #[serde(default)]
    pub owner_name: Option<String>,
    #[serde(default = "default_not_started")]
    pub status: String, // "not_started" | "in_progress" | "completed" | "blocked"
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub tasks: Vec<MlProjectTask>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MlObservationSurveyPayload {
    pub entry_kind: String, // "observation" | "survey"
    #[serde(default)]
    pub program_id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub form_key: Option<String>,
    #[serde(default)]
    pub observer_id: Option<String>,
    #[serde(default)]
    pub subject_teacher_id: Option<String>,
    #[serde(default)]
    pub subject_teacher_name: Option<String>,
    #[serde(default)]
    pub class_id: Option<String>,
    #[serde(default)]
    pub has_rubric: bool,
    #[serde(default)]
    pub rubric_id: Option<String>,
    #[serde(default)]
    pub rubric_score_pct: Option<f64>,
    #[serde(default)]
    pub rubric_band: Option<String>,
    #[serde(default)]
    pub responses: Value,
    #[serde(default)]
    pub flagged_items: Vec<String>,
    #[serde(default)]
    pub escalated_capa_id: Option<String>,
    #[serde(default)]
    pub linked_project_id: Option<String>,
    #[serde(default = "default_draft")]
    pub status: String, // "draft" | "submitted" | "reviewed"
}

// ---------------------------------------------------------------------------
// 6. CoKreat Asset Sourcing & Two-Level Review Queue
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourcingReviewNote {
    pub actor_id: String,
    pub actor_name: String,
    pub actor_role: String,
    pub from_stage: String,
    pub to_stage: String,
    pub comment: String,
    pub at: String,
}

fn default_submitted() -> String {
    "submitted".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourcingReviewPayload {
    pub entity_type: String, // "collection" | "question" | "question_bank" | "note" | "slide_deck" | "study_plan"
    pub entity_id: String,
    pub title: String,
    #[serde(default = "default_submitted")]
    pub stage: String, // "draft" | "submitted" | "dept_review" | "admin_review" | "published" | "changes_requested" | "rejected"
    pub contributor_id: String,
    #[serde(default)]
    pub contributor_name: String,
    #[serde(default)]
    pub reviewer_id: Option<String>,
    #[serde(default)]
    pub department: Option<String>,
    #[serde(default)]
    pub history: Vec<SourcingReviewNote>,
}

// ---------------------------------------------------------------------------
// 7. Declarative Form Config Engine (SB-Forms Pattern)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormVisibleWhen {
    pub field: String,
    pub equals: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormFieldOption {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormFieldConfig {
    pub key: String,
    pub label: String,
    pub field_type: String, // "text" | "textarea" | "number" | "select" | "multiselect" | "radio" | "checkbox" | "date" | "rating" | "rubric_scale"
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub placeholder: Option<String>,
    #[serde(default)]
    pub help_text: Option<String>,
    #[serde(default)]
    pub options: Vec<FormFieldOption>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub pattern: Option<String>,
    #[serde(default)]
    pub visible_when: Option<FormVisibleWhen>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormConfigPayload {
    pub form_key: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub module_scope: String, // "eoms_observation" | "eoms_survey" | "cpd_reflection" | "general"
    #[serde(default = "default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub fields: Vec<FormFieldConfig>,
}

// ---------------------------------------------------------------------------
// 8. DPDP-Compliant Local Telemetry (Obsrv Envelope Pattern)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryEventInput {
    pub eid: String, // "START" | "INTERACT" | "IMPRESSION" | "ASSESS" | "END" | "SHARE" | "ERROR"
    pub module_id: String,
    #[serde(default)]
    pub object_type: Option<String>,
    #[serde(default)]
    pub object_id: Option<String>,
    #[serde(default)]
    pub duration_ms: i64,
    #[serde(default)]
    pub edata: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_retention_days")]
    pub retention_days: u32,
}

fn default_retention_days() -> u32 {
    180
}

impl Default for TelemetrySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            retention_days: 180,
        }
    }
}

// ---------------------------------------------------------------------------
// 9. Deterministic Offline Chatbot Flows (UCI Pattern)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatbotChoice {
    pub label: String,
    pub next_node_id: String,
    #[serde(default)]
    pub value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatbotNode {
    pub id: String,
    pub kind: String, // "message" | "choice" | "quiz_question" | "dial_lookup" | "branch" | "end"
    pub text: String,
    #[serde(default)]
    pub choices: Vec<ChatbotChoice>,
    #[serde(default)]
    pub next_node_id: Option<String>,
    #[serde(default)]
    pub correct_option: Option<String>,
    #[serde(default)]
    pub explanation: Option<String>,
    #[serde(default)]
    pub branch_contains: Option<String>,
    #[serde(default)]
    pub branch_false_node_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatbotFlowPayload {
    pub flow_key: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_audience")]
    pub audience_type: String, // "student" | "teacher" | "parent" | "all"
    #[serde(default = "default_true")]
    pub is_active: bool,
    pub start_node_id: String,
    #[serde(default)]
    pub nodes: Vec<ChatbotNode>,
}
