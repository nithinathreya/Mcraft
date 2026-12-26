//! All-India Class 10, 11, 12 & JEE/NEET Board Registry, Official Blueprints,
//! and Canonical NCERT Chapter Weightage Seeds.
//! Zero-network static registry covering National Boards, Competitive Entrance Exams,
//! and all 28 States + 8 Union Territories.

use crate::domain::exam_prep::{NegativeMarkingRule, SyllabusChapterPayload};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndianExamBoardSpec {
    pub code: String,
    pub state_code: Option<String>,
    pub name: String,
    pub category: String, // "national" | "competitive" | "state" | "ut"
    pub board_code_10: String,
    pub board_code_12: String,
    pub grades_supported: Vec<String>,
    pub syllabus_base: String,
    pub ncert_alignment_pct: u8,
    pub primary_languages: Vec<String>,
    pub official_pyq_portal: String,
    pub answer_key_portal: Option<String>,
    /// "direct_html_pdf" | "portal_assist"
    pub adapter_mode: String,
    pub paper_blueprint_id: String,
    pub blueprint_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectionBlueprint {
    pub label: String,
    pub title: String,
    pub instruction: String,
    pub question_type: String,
    pub question_count: usize,
    pub marks_per_question: f64,
    pub or_choice_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamBlueprint {
    pub id: String,
    pub label: String,
    pub total_marks: f64,
    pub duration_minutes: u32,
    pub negative_marking: Option<NegativeMarkingRule>,
    pub sections: Vec<SectionBlueprint>,
}

fn s(v: &str) -> String {
    v.to_string()
}

fn sv(items: &[&str]) -> Vec<String> {
    items.iter().map(|i| (*i).to_string()).collect()
}

pub fn list_all_indian_exam_boards() -> Vec<IndianExamBoardSpec> {
    vec![
        // --- 7 National Boards & Competitive Entrance Exams ---
        IndianExamBoardSpec {
            code: s("CBSE"),
            state_code: None,
            name: s("Central Board of Secondary Education"),
            category: s("national"),
            board_code_10: s("CBSE"),
            board_code_12: s("CBSE"),
            grades_supported: sv(&["10", "11", "12"]),
            syllabus_base: s("NCERT"),
            ncert_alignment_pct: 100,
            primary_languages: sv(&["en", "hi"]),
            official_pyq_portal: s("https://www.cbse.gov.in/cbsenew/question-paper.html"),
            answer_key_portal: Some(s("https://www.cbse.gov.in/cbsenew/samplepaper.html")),
            adapter_mode: s("direct_html_pdf"),
            paper_blueprint_id: s("cbse_80m"),
            blueprint_summary: s("80M Theory (20% MCQ/A-R, 30% Competency/Case, 50% SA/LA) + 20M Internal • 180 min"),
        },
        IndianExamBoardSpec {
            code: s("CISCE"),
            state_code: None,
            name: s("Council for the Indian School Certificate Examinations (ICSE / ISC)"),
            category: s("national"),
            board_code_10: s("ICSE"),
            board_code_12: s("ISC"),
            grades_supported: sv(&["10", "11", "12"]),
            syllabus_base: s("CISCE"),
            ncert_alignment_pct: 85,
            primary_languages: sv(&["en"]),
            official_pyq_portal: s("https://cisce.org/archive-question-papers-icse/"),
            answer_key_portal: Some(s("https://cisce.org/regulations-and-syllabuses-2026/")),
            adapter_mode: s("portal_assist"),
            paper_blueprint_id: s("cbse_80m"),
            blueprint_summary: s("80M/70M Theory (Sec A Compulsory + Sec B Choice) + 20M/30M Practical • 120–180 min"),
        },
        IndianExamBoardSpec {
            code: s("NIOS"),
            state_code: None,
            name: s("National Institute of Open Schooling"),
            category: s("national"),
            board_code_10: s("NIOS_SEC"),
            board_code_12: s("NIOS_SR"),
            grades_supported: sv(&["10", "12"]),
            syllabus_base: s("NCERT + NIOS"),
            ncert_alignment_pct: 90,
            primary_languages: sv(&["en", "hi"]),
            official_pyq_portal: s("https://www.nios.ac.in/student-information-section/question-paper-of-previous-year-examination-academic.aspx"),
            answer_key_portal: None,
            adapter_mode: s("portal_assist"),
            paper_blueprint_id: s("cbse_80m"),
            blueprint_summary: s("80M/100M Theory + TMA (20%) • 180 min"),
        },
        IndianExamBoardSpec {
            code: s("NCERT"),
            state_code: None,
            name: s("NCERT Textbooks, Exemplar & DIKSHA Digital Packs"),
            category: s("national"),
            board_code_10: s("NCERT"),
            board_code_12: s("NCERT"),
            grades_supported: sv(&["10", "11", "12"]),
            syllabus_base: s("NCERT Canonical"),
            ncert_alignment_pct: 100,
            primary_languages: sv(&["en", "hi", "ur"]),
            official_pyq_portal: s("https://ncert.nic.in/model-question-papers.php"),
            answer_key_portal: Some(s("https://ncert.nic.in/exemplar-problems.php")),
            adapter_mode: s("direct_html_pdf"),
            paper_blueprint_id: s("cbse_80m"),
            blueprint_summary: s("Canonical NCERT Chapters, Exemplar Problems, Rationalized Syllabus & Model Papers"),
        },
        IndianExamBoardSpec {
            code: s("JEE_MAIN"),
            state_code: None,
            name: s("NTA JEE (Main) Paper 1 (B.E./B.Tech)"),
            category: s("competitive"),
            board_code_10: s("JEE_MAIN"),
            board_code_12: s("JEE_MAIN"),
            grades_supported: sv(&["JEE_MAIN"]),
            syllabus_base: s("NCERT Class 11 & 12 PCM"),
            ncert_alignment_pct: 100,
            primary_languages: sv(&["en", "hi", "kn", "ta", "te", "mr", "bn", "gu", "ml", "pa", "or", "ur", "as"]),
            official_pyq_portal: s("https://nta.ac.in/Downloads"),
            answer_key_portal: Some(s("https://nta.ac.in/Downloads")),
            adapter_mode: s("direct_html_pdf"),
            paper_blueprint_id: s("jee_main_300m"),
            blueprint_summary: s("75 Qs (20 MCQ + 5 Numerical per subject) • 300 Marks • +4/-1 • 180 min NTA CBT"),
        },
        IndianExamBoardSpec {
            code: s("JEE_ADV"),
            state_code: None,
            name: s("IIT JEE (Advanced) Paper 1 & Paper 2"),
            category: s("competitive"),
            board_code_10: s("JEE_ADV"),
            board_code_12: s("JEE_ADV"),
            grades_supported: sv(&["JEE_ADV"]),
            syllabus_base: s("NCERT+ Analytical PCM"),
            ncert_alignment_pct: 95,
            primary_languages: sv(&["en", "hi"]),
            official_pyq_portal: s("https://jeeadv.ac.in/archive.html"),
            answer_key_portal: Some(s("https://jeeadv.ac.in/archive.html")),
            adapter_mode: s("direct_html_pdf"),
            paper_blueprint_id: s("jee_adv_180m"),
            blueprint_summary: s("Single/Multi-Correct, Numerical & Matrix-Match • 180 Marks per Paper • 180 min"),
        },
        IndianExamBoardSpec {
            code: s("NEET_UG"),
            state_code: None,
            name: s("NTA NEET (UG) Medical Entrance"),
            category: s("competitive"),
            board_code_10: s("NEET_UG"),
            board_code_12: s("NEET_UG"),
            grades_supported: sv(&["NEET_UG"]),
            syllabus_base: s("Strict NCERT Class 11 & 12 PCB"),
            ncert_alignment_pct: 100,
            primary_languages: sv(&["en", "hi", "kn", "ta", "te", "mr", "bn", "gu", "ml", "pa", "or", "ur", "as"]),
            official_pyq_portal: s("https://nta.ac.in/Downloads"),
            answer_key_portal: Some(s("https://nta.ac.in/Downloads")),
            adapter_mode: s("direct_html_pdf"),
            paper_blueprint_id: s("neet_ug_720m"),
            blueprint_summary: s("180 Qs (45 Phy + 45 Chem + 90 Bio) • 720 Marks • +4/-1 • 180 min"),
        },
        // --- 28 States + 8 Union Territories ---
        state("AP", "Andhra Pradesh", "state", "BSEAP (SSC)", "BIEAP (Inter)", "NCERT + AP SCERT", 92, &["te", "en", "ur"], "https://bse.ap.gov.in", "portal_assist", "cbse_80m"),
        state("AR", "Arunachal Pradesh", "state", "CBSE / DSE AR", "CBSE", "NCERT", 100, &["en", "hi"], "https://www.cbse.gov.in/cbsenew/question-paper.html", "direct_html_pdf", "cbse_80m"),
        state("AS", "Assam", "state", "ASSEB Div-I (SEBA)", "ASSEB Div-II (AHSEC)", "NCERT + Assam SCERT", 90, &["as", "en", "bn", "brx"], "https://ahsec.assam.gov.in", "portal_assist", "cbse_80m"),
        state("BR", "Bihar", "state", "BSEB (Matric)", "BSEB (Inter)", "NCERT + Bihar SCERT", 92, &["hi", "en", "ur"], "https://biharboardonline.bihar.gov.in", "portal_assist", "bihar_omr_100m"),
        state("CG", "Chhattisgarh", "state", "CGBSE", "CGBSE", "NCERT + CG SCERT", 95, &["hi", "en"], "https://cgbse.nic.in", "direct_html_pdf", "cbse_80m"),
        state("GA", "Goa", "state", "GBSHSE (SSC)", "GBSHSE (HSSC)", "NCERT", 98, &["en", "kok", "mr"], "https://www.gbshse.in", "portal_assist", "cbse_80m"),
        state("GJ", "Gujarat", "state", "GSEB (SSC)", "GSHSEB (HSC)", "NCERT (100% Sci/Math)", 100, &["gu", "en", "hi"], "https://www.gseb.org", "portal_assist", "cbse_80m"),
        state("HR", "Haryana", "state", "HBSE / BSEH", "HBSE / BSEH", "NCERT", 100, &["hi", "en"], "https://bseh.org.in", "portal_assist", "cbse_80m"),
        state("HP", "Himachal Pradesh", "state", "HPBOSE", "HPBOSE", "NCERT", 100, &["hi", "en"], "https://www.hpbose.org", "portal_assist", "cbse_80m"),
        state("JH", "Jharkhand", "state", "JAC", "JAC", "NCERT", 100, &["hi", "en"], "https://jac.jharkhand.gov.in", "portal_assist", "cbse_80m"),
        state("KA", "Karnataka", "state", "KSEAB (SSLC)", "KSEAB / DPUE (PUC)", "NCERT (100% PUC Sci/Math) + KTBS", 100, &["kn", "en", "hi", "ur"], "https://kseab.karnataka.gov.in", "direct_html_pdf", "cbse_80m"),
        state("KL", "Kerala", "state", "KBPE (SSLC)", "DHSE Kerala (Plus 1/2)", "Kerala SCERT + NCERT", 90, &["ml", "en", "ta", "kn"], "https://dhsekerala.gov.in", "direct_html_pdf", "cbse_80m"),
        state("MP", "Madhya Pradesh", "state", "MPBSE", "MPBSE", "NCERT", 100, &["hi", "en"], "https://mpbse.nic.in", "direct_html_pdf", "cbse_80m"),
        state("MH", "Maharashtra", "state", "MSBSHSE (SSC)", "MSBSHSE (HSC)", "Balbharati / Maharashtra SCERT", 85, &["mr", "en", "hi", "ur"], "https://www.mahahsscboard.in", "portal_assist", "cbse_80m"),
        state("MN", "Manipur", "state", "BSEM", "COHSEM", "NCERT + Manipur", 95, &["en", "mni"], "https://cohsem.nic.in", "portal_assist", "cbse_80m"),
        state("ML", "Meghalaya", "state", "MBOSE", "MBOSE", "NCERT + MBOSE", 92, &["en"], "https://www.mbose.in", "portal_assist", "cbse_80m"),
        state("MZ", "Mizoram", "state", "MBSE", "MBSE", "NCERT", 95, &["en", "lus"], "https://www.mbse.edu.in", "portal_assist", "cbse_80m"),
        state("NL", "Nagaland", "state", "NBSE", "NBSE", "NCERT", 95, &["en"], "https://nbsenl.edu.in", "portal_assist", "cbse_80m"),
        state("OR", "Odisha", "state", "BSE Odisha (HSC)", "CHSE Odisha (+2)", "Odisha SCERT + NCERT", 92, &["or", "en"], "https://chseodisha.nic.in", "portal_assist", "cbse_80m"),
        state("PB", "Punjab", "state", "PSEB", "PSEB", "NCERT + PSEB", 95, &["pa", "en", "hi"], "https://www.pseb.ac.in", "portal_assist", "cbse_80m"),
        state("RJ", "Rajasthan", "state", "RBSE (BSER)", "RBSE (BSER)", "NCERT", 100, &["hi", "en"], "https://rajeduboard.rajasthan.gov.in", "direct_html_pdf", "cbse_80m"),
        state("SK", "Sikkim", "state", "CBSE (Sikkim)", "CBSE (Sikkim)", "NCERT", 100, &["en", "ne"], "https://www.cbse.gov.in/cbsenew/question-paper.html", "direct_html_pdf", "cbse_80m"),
        state("TN", "Tamil Nadu", "state", "TNDGE (SSLC)", "TNDGE (Plus 1/2)", "TN Samacheer Kalvi SCERT", 82, &["ta", "en"], "https://www.dge.tn.gov.in", "direct_html_pdf", "cbse_80m"),
        state("TS", "Telangana", "state", "BSE Telangana (SSC)", "TSBIE (Inter)", "NCERT + TS SCERT", 92, &["te", "en", "ur"], "https://tsbie.cgg.gov.in", "portal_assist", "cbse_80m"),
        state("TR", "Tripura", "state", "TBSE", "TBSE", "NCERT", 95, &["bn", "en"], "https://tbse.tripura.gov.in", "portal_assist", "cbse_80m"),
        state("UP", "Uttar Pradesh", "state", "UPMSP", "UPMSP", "NCERT (20 OMR + Descriptive)", 100, &["hi", "en"], "https://upmsp.edu.in", "direct_html_pdf", "upmsp_70m"),
        state("UK", "Uttarakhand", "state", "UBSE", "UBSE", "NCERT", 100, &["hi", "en"], "https://ubse.uk.gov.in", "direct_html_pdf", "cbse_80m"),
        state("WB", "West Bengal", "state", "WBBSE (Madhyamik)", "WBCHSE (HS Sem I-IV)", "WB SCERT", 84, &["bn", "en", "hi", "ur"], "https://wbchse.wb.gov.in", "direct_html_pdf", "cbse_80m"),
        // --- 8 Union Territories ---
        state("AN", "Andaman & Nicobar Islands", "ut", "CBSE", "CBSE", "NCERT", 100, &["en", "hi"], "https://www.cbse.gov.in/cbsenew/question-paper.html", "direct_html_pdf", "cbse_80m"),
        state("CH", "Chandigarh", "ut", "CBSE", "CBSE", "NCERT", 100, &["en", "hi", "pa"], "https://www.cbse.gov.in/cbsenew/question-paper.html", "direct_html_pdf", "cbse_80m"),
        state("DN", "Dadra & Nagar Haveli and Daman & Diu", "ut", "GSEB / CBSE", "GSHSEB / CBSE", "NCERT", 100, &["gu", "en", "hi"], "https://www.gseb.org", "portal_assist", "cbse_80m"),
        state("DL", "Delhi (NCT)", "ut", "CBSE", "CBSE", "NCERT + DoE Support Material", 100, &["en", "hi", "ur", "pa"], "https://www.edudel.nic.in", "direct_html_pdf", "cbse_80m"),
        state("JK", "Jammu & Kashmir", "ut", "JKBOSE", "JKBOSE", "NCERT", 100, &["en", "ur", "hi"], "https://jkbose.nic.in", "direct_html_pdf", "cbse_80m"),
        state("LA", "Ladakh", "ut", "CBSE / JKBOSE", "CBSE / JKBOSE", "NCERT", 100, &["en", "hi"], "https://jkbose.nic.in", "direct_html_pdf", "cbse_80m"),
        state("LD", "Lakshadweep", "ut", "KBPE / CBSE", "DHSE Kerala / CBSE", "Kerala SCERT / NCERT", 92, &["ml", "en"], "https://dhsekerala.gov.in", "direct_html_pdf", "cbse_80m"),
        state("PY", "Puducherry", "ut", "TNDGE / CBSE", "TNDGE / CBSE", "TN SCERT / NCERT", 90, &["ta", "en", "te", "ml"], "https://www.dge.tn.gov.in", "direct_html_pdf", "cbse_80m"),
    ]
}

#[allow(clippy::too_many_arguments)]
fn state(
    code: &str,
    name: &str,
    category: &str,
    b10: &str,
    b12: &str,
    syllabus_base: &str,
    ncert_alignment_pct: u8,
    langs: &[&str],
    portal: &str,
    adapter_mode: &str,
    blueprint_id: &str,
) -> IndianExamBoardSpec {
    IndianExamBoardSpec {
        code: s(code),
        state_code: Some(s(code)),
        name: s(name),
        category: s(category),
        board_code_10: s(b10),
        board_code_12: s(b12),
        grades_supported: sv(&["10", "11", "12"]),
        syllabus_base: s(syllabus_base),
        ncert_alignment_pct,
        primary_languages: sv(langs),
        official_pyq_portal: s(portal),
        answer_key_portal: None,
        adapter_mode: s(adapter_mode),
        paper_blueprint_id: s(blueprint_id),
        blueprint_summary: format!("{b10} / {b12} • {syllabus_base} ({ncert_alignment_pct}% NCERT)"),
    }
}

pub fn find_board(code: &str) -> Option<IndianExamBoardSpec> {
    let upper = code.trim().to_ascii_uppercase();
    list_all_indian_exam_boards()
        .into_iter()
        .find(|b| b.code.eq_ignore_ascii_case(&upper))
}

pub fn resolve_blueprint(board_code: &str, grade_or_exam: &str, pattern_mode: &str) -> ExamBlueprint {
    if pattern_mode.eq_ignore_ascii_case("rapid_30min") {
        let neg = matches!(
            grade_or_exam.to_ascii_uppercase().as_str(),
            "JEE_MAIN" | "JEE_ADV" | "NEET_UG"
        )
        .then_some(NegativeMarkingRule {
            correct_marks: 4.0,
            wrong_penalty: 1.0,
            unattempted_penalty: 0.0,
        });
        let mpq = if neg.is_some() { 4.0 } else { 1.0 };
        return ExamBlueprint {
            id: s("rapid_30min"),
            label: s("Rapid 30-Min Drill"),
            total_marks: 15.0 * mpq,
            duration_minutes: 30,
            negative_marking: neg,
            sections: vec![SectionBlueprint {
                label: s("Section A"),
                title: s("High-Yield Timed Drill"),
                instruction: s("Answer all 15 questions within 30 minutes."),
                question_type: s("mcq_single"),
                question_count: 15,
                marks_per_question: mpq,
                or_choice_count: 0,
            }],
        };
    }

    match grade_or_exam.to_ascii_uppercase().as_str() {
        "JEE_MAIN" => ExamBlueprint {
            id: s("jee_main_300m"),
            label: s("NTA JEE Main Paper 1 (B.E./B.Tech)"),
            total_marks: 300.0,
            duration_minutes: 180,
            negative_marking: Some(NegativeMarkingRule {
                correct_marks: 4.0,
                wrong_penalty: 1.0,
                unattempted_penalty: 0.0,
            }),
            sections: vec![
                SectionBlueprint {
                    label: s("Physics A"),
                    title: s("Physics — Multiple Choice (MCQ)"),
                    instruction: s("All 20 questions are compulsory. +4 / -1."),
                    question_type: s("mcq_single"),
                    question_count: 20,
                    marks_per_question: 4.0,
                    or_choice_count: 0,
                },
                SectionBlueprint {
                    label: s("Physics B"),
                    title: s("Physics — Numerical Value"),
                    instruction: s("All 5 numerical questions are compulsory. +4 / -1."),
                    question_type: s("numerical"),
                    question_count: 5,
                    marks_per_question: 4.0,
                    or_choice_count: 0,
                },
                SectionBlueprint {
                    label: s("Chemistry A"),
                    title: s("Chemistry — Multiple Choice (MCQ)"),
                    instruction: s("All 20 questions are compulsory. +4 / -1."),
                    question_type: s("mcq_single"),
                    question_count: 20,
                    marks_per_question: 4.0,
                    or_choice_count: 0,
                },
                SectionBlueprint {
                    label: s("Chemistry B"),
                    title: s("Chemistry — Numerical Value"),
                    instruction: s("All 5 numerical questions are compulsory. +4 / -1."),
                    question_type: s("numerical"),
                    question_count: 5,
                    marks_per_question: 4.0,
                    or_choice_count: 0,
                },
                SectionBlueprint {
                    label: s("Mathematics A"),
                    title: s("Mathematics — Multiple Choice (MCQ)"),
                    instruction: s("All 20 questions are compulsory. +4 / -1."),
                    question_type: s("mcq_single"),
                    question_count: 20,
                    marks_per_question: 4.0,
                    or_choice_count: 0,
                },
                SectionBlueprint {
                    label: s("Mathematics B"),
                    title: s("Mathematics — Numerical Value"),
                    instruction: s("All 5 numerical questions are compulsory. +4 / -1."),
                    question_type: s("numerical"),
                    question_count: 5,
                    marks_per_question: 4.0,
                    or_choice_count: 0,
                },
            ],
        },
        "JEE_ADV" => ExamBlueprint {
            id: s("jee_adv_180m"),
            label: s("IIT JEE Advanced (Single Paper Pattern)"),
            total_marks: 180.0,
            duration_minutes: 180,
            negative_marking: Some(NegativeMarkingRule {
                correct_marks: 4.0,
                wrong_penalty: 1.0,
                unattempted_penalty: 0.0,
            }),
            sections: vec![
                SectionBlueprint {
                    label: s("Section 1"),
                    title: s("Single-Correct Analytical MCQ"),
                    instruction: s("Only one option is correct (+3 / -1)."),
                    question_type: s("mcq_single"),
                    question_count: 18,
                    marks_per_question: 3.0,
                    or_choice_count: 0,
                },
                SectionBlueprint {
                    label: s("Section 2"),
                    title: s("One or More Than One Correct"),
                    instruction: s("Partial marking applies (+4 / -2)."),
                    question_type: s("mcq_multi"),
                    question_count: 18,
                    marks_per_question: 4.0,
                    or_choice_count: 0,
                },
                SectionBlueprint {
                    label: s("Section 3"),
                    title: s("Numerical Value / Non-Negative Integer"),
                    instruction: s("Enter exact numerical value (+3 / 0)."),
                    question_type: s("numerical"),
                    question_count: 18,
                    marks_per_question: 3.0,
                    or_choice_count: 0,
                },
            ],
        },
        "NEET_UG" => ExamBlueprint {
            id: s("neet_ug_720m"),
            label: s("NTA NEET (UG) Medical Entrance"),
            total_marks: 720.0,
            duration_minutes: 180,
            negative_marking: Some(NegativeMarkingRule {
                correct_marks: 4.0,
                wrong_penalty: 1.0,
                unattempted_penalty: 0.0,
            }),
            sections: vec![
                SectionBlueprint {
                    label: s("Physics"),
                    title: s("Physics (Strict NCERT 11 & 12)"),
                    instruction: s("45 compulsory MCQs. +4 / -1."),
                    question_type: s("mcq_single"),
                    question_count: 45,
                    marks_per_question: 4.0,
                    or_choice_count: 0,
                },
                SectionBlueprint {
                    label: s("Chemistry"),
                    title: s("Chemistry (Strict NCERT 11 & 12)"),
                    instruction: s("45 compulsory MCQs. +4 / -1."),
                    question_type: s("mcq_single"),
                    question_count: 45,
                    marks_per_question: 4.0,
                    or_choice_count: 0,
                },
                SectionBlueprint {
                    label: s("Botany"),
                    title: s("Biology — Botany"),
                    instruction: s("45 compulsory MCQs. +4 / -1."),
                    question_type: s("mcq_single"),
                    question_count: 45,
                    marks_per_question: 4.0,
                    or_choice_count: 0,
                },
                SectionBlueprint {
                    label: s("Zoology"),
                    title: s("Biology — Zoology"),
                    instruction: s("45 compulsory MCQs. +4 / -1."),
                    question_type: s("mcq_single"),
                    question_count: 45,
                    marks_per_question: 4.0,
                    or_choice_count: 0,
                },
            ],
        },
        _ => {
            let bp_id = find_board(board_code)
                .map(|b| b.paper_blueprint_id)
                .unwrap_or_else(|| s("cbse_80m"));
            match bp_id.as_str() {
                "bihar_omr_100m" => ExamBlueprint {
                    id: s("bihar_omr_100m"),
                    label: s("BSEB 50% OMR + 50% Subjective"),
                    total_marks: 100.0,
                    duration_minutes: 195,
                    negative_marking: None,
                    sections: vec![
                        SectionBlueprint {
                            label: s("Section A"),
                            title: s("Objective Type Questions (OMR)"),
                            instruction: s("Answer all 50 MCQs on the OMR sheet."),
                            question_type: s("mcq_single"),
                            question_count: 50,
                            marks_per_question: 1.0,
                            or_choice_count: 0,
                        },
                        SectionBlueprint {
                            label: s("Section B"),
                            title: s("Short Answer Questions"),
                            instruction: s("Answer each question briefly."),
                            question_type: s("short_answer"),
                            question_count: 15,
                            marks_per_question: 2.0,
                            or_choice_count: 3,
                        },
                        SectionBlueprint {
                            label: s("Section C"),
                            title: s("Long Answer Questions"),
                            instruction: s("Detailed step-wise derivations/solutions."),
                            question_type: s("long_answer"),
                            question_count: 4,
                            marks_per_question: 5.0,
                            or_choice_count: 2,
                        },
                    ],
                },
                "upmsp_70m" => ExamBlueprint {
                    id: s("upmsp_70m"),
                    label: s("UPMSP 20 OMR + 50 Descriptive"),
                    total_marks: 70.0,
                    duration_minutes: 195,
                    negative_marking: None,
                    sections: vec![
                        SectionBlueprint {
                            label: s("Section A"),
                            title: s("Objective (OMR Sheet)"),
                            instruction: s("20 compulsory multiple-choice questions."),
                            question_type: s("mcq_single"),
                            question_count: 20,
                            marks_per_question: 1.0,
                            or_choice_count: 0,
                        },
                        SectionBlueprint {
                            label: s("Section B"),
                            title: s("Descriptive Short Answer"),
                            instruction: s("Show clear steps and formulas."),
                            question_type: s("short_answer"),
                            question_count: 5,
                            marks_per_question: 4.0,
                            or_choice_count: 1,
                        },
                        SectionBlueprint {
                            label: s("Section C"),
                            title: s("Descriptive Long Answer"),
                            instruction: s("Answer in detail with diagrams where required."),
                            question_type: s("long_answer"),
                            question_count: 5,
                            marks_per_question: 6.0,
                            or_choice_count: 2,
                        },
                    ],
                },
                _ => ExamBlueprint {
                    id: s("cbse_80m"),
                    label: s("CBSE / NCERT Standard 80 Marks"),
                    total_marks: 80.0,
                    duration_minutes: 180,
                    negative_marking: None,
                    sections: vec![
                        SectionBlueprint {
                            label: s("Section A"),
                            title: s("Multiple Choice & Assertion-Reasoning"),
                            instruction: s("18 MCQ + 2 Assertion-Reasoning questions. All compulsory."),
                            question_type: s("mcq_single"),
                            question_count: 20,
                            marks_per_question: 1.0,
                            or_choice_count: 0,
                        },
                        SectionBlueprint {
                            label: s("Section B"),
                            title: s("Very Short Answer"),
                            instruction: s("2 internal choices provided."),
                            question_type: s("short_answer"),
                            question_count: 5,
                            marks_per_question: 2.0,
                            or_choice_count: 2,
                        },
                        SectionBlueprint {
                            label: s("Section C"),
                            title: s("Short Answer"),
                            instruction: s("2 internal choices provided."),
                            question_type: s("short_answer"),
                            question_count: 6,
                            marks_per_question: 3.0,
                            or_choice_count: 2,
                        },
                        SectionBlueprint {
                            label: s("Section D"),
                            title: s("Long Answer"),
                            instruction: s("2 internal choices provided."),
                            question_type: s("long_answer"),
                            question_count: 4,
                            marks_per_question: 5.0,
                            or_choice_count: 2,
                        },
                        SectionBlueprint {
                            label: s("Section E"),
                            title: s("Case-Study / Competency-Based"),
                            instruction: s("Read the scenario carefully and answer sub-parts."),
                            question_type: s("case_study"),
                            question_count: 3,
                            marks_per_question: 4.0,
                            or_choice_count: 0,
                        },
                    ],
                },
            }
        }
    }
}

/// Canonical NCERT Class 10, 11, and 12 chapter tree with realistic mark weightages,
/// PYQ frequencies, and rationalized chapter indicators.
pub fn seed_syllabus_chapters(board_code: &str, grade: &str, subject_code: &str) -> Vec<SyllabusChapterPayload> {
    let subj = subject_code.trim().to_ascii_uppercase();
    let g = match grade.trim() {
        "10" => "10",
        "11" => "11",
        "12" | "JEE_MAIN" | "JEE_ADV" | "NEET_UG" => "12",
        _ => "12",
    };
    let raw: Vec<(u32, u32, &str, &str, f64, u32, &[&str])> = match (g, subj.as_str()) {
        ("12", "PHY") => vec![
            (1, 1, "Electric Charges and Fields", "ncert_core", 8.0, 18, &["Coulomb's Law", "Gauss's Law", "Electric Dipole"]),
            (1, 2, "Electrostatic Potential and Capacitance", "ncert_core", 8.0, 21, &["Equipotential Surfaces", "Capacitors", "Dielectrics"]),
            (2, 3, "Current Electricity", "ncert_core", 7.0, 24, &["Ohm's Law", "Kirchhoff's Rules", "Wheatstone Bridge"]),
            (3, 4, "Moving Charges and Magnetism", "ncert_core", 8.0, 19, &["Biot-Savart Law", "Ampere's Circuital Law", "Moving Coil Galvanometer"]),
            (3, 5, "Magnetism and Matter", "ncert_core", 5.0, 10, &["Magnetic Dipole", "Para/Dia/Ferromagnetism"]),
            (4, 6, "Electromagnetic Induction", "ncert_core", 6.0, 15, &["Faraday's Law", "Lenz's Law", "Self & Mutual Inductance"]),
            (4, 7, "Alternating Current", "ncert_core", 7.0, 17, &["LCR Series Circuit", "Resonance", "Transformer"]),
            (5, 8, "Electromagnetic Waves", "ncert_core", 4.0, 11, &["Displacement Current", "EM Spectrum"]),
            (6, 9, "Ray Optics and Optical Instruments", "ncert_core", 9.0, 26, &["Total Internal Reflection", "Lens Maker's Formula", "Microscope & Telescope"]),
            (6, 10, "Wave Optics", "ncert_core", 6.0, 16, &["Huygens Principle", "Young's Double Slit", "Diffraction"]),
            (7, 11, "Dual Nature of Radiation and Matter", "ncert_core", 5.0, 14, &["Photoelectric Effect", "de Broglie Wavelength"]),
            (8, 12, "Atoms", "ncert_core", 4.0, 12, &["Bohr Model", "Hydrogen Spectrum"]),
            (8, 13, "Nuclei", "ncert_core", 4.0, 11, &["Mass Defect", "Binding Energy", "Fission & Fusion"]),
            (9, 14, "Semiconductor Electronics", "ncert_core", 7.0, 22, &["p-n Junction", "Rectifiers", "Logic Gates"]),
            (10, 15, "Communication Systems (Legacy)", "rationalized_deleted", 0.0, 4, &["Modulation", "Propagation of EM Waves"]),
        ],
        ("12", "CHEM") => vec![
            (1, 1, "Solutions", "ncert_core", 7.0, 19, &["Raoult's Law", "Colligative Properties", "van 't Hoff Factor"]),
            (2, 2, "Electrochemistry", "ncert_core", 9.0, 25, &["Nernst Equation", "Conductance", "Fuel Cells"]),
            (3, 3, "Chemical Kinetics", "ncert_core", 7.0, 22, &["Order & Molecularity", "Arrhenius Equation"]),
            (4, 4, "d and f Block Elements", "ncert_core", 7.0, 16, &["Lanthanoid Contraction", "KMnO4 & K2Cr2O7"]),
            (5, 5, "Coordination Compounds", "ncert_core", 7.0, 24, &["CFT", "VBT", "Isomerism"]),
            (6, 6, "Haloalkanes and Haloarenes", "ncert_core", 6.0, 18, &["SN1 & SN2", "Elimination"]),
            (7, 7, "Alcohols, Phenols and Ethers", "ncert_core", 6.0, 17, &["Kolbe & Reimer-Tiemann", "Williamson Synthesis"]),
            (8, 8, "Aldehydes, Ketones and Carboxylic Acids", "ncert_core", 8.0, 28, &["Aldol", "Cannizzaro", "Tollens Test"]),
            (9, 9, "Amines", "ncert_core", 6.0, 15, &["Diazonium Salts", "Gabriel Phthalimide"]),
            (10, 10, "Biomolecules", "ncert_core", 7.0, 14, &["Glucose", "Proteins", "Nucleic Acids"]),
            (11, 11, "Solid State (Legacy)", "rationalized_deleted", 0.0, 5, &["Unit Cell", "Packing Efficiency"]),
        ],
        ("12", "MATH") => vec![
            (1, 1, "Relations and Functions", "ncert_core", 4.0, 12, &["Equivalence Relations", "Bijective Functions"]),
            (1, 2, "Inverse Trigonometric Functions", "ncert_core", 4.0, 11, &["Principal Value Branch"]),
            (2, 3, "Matrices", "ncert_core", 5.0, 18, &["Transpose", "Symmetric & Skew-Symmetric"]),
            (2, 4, "Determinants", "ncert_core", 5.0, 19, &["Adjoint & Inverse", "Martin's Rule"]),
            (3, 5, "Continuity and Differentiability", "ncert_core", 9.0, 25, &["Chain Rule", "Logarithmic Differentiation"]),
            (3, 6, "Applications of Derivatives", "ncert_core", 8.0, 22, &["Maxima & Minima", "Rate of Change"]),
            (3, 7, "Integrals", "ncert_core", 10.0, 31, &["Integration by Parts", "Definite Integral Properties"]),
            (3, 8, "Applications of the Integrals", "ncert_core", 5.0, 14, &["Area under Curves"]),
            (3, 9, "Differential Equations", "ncert_core", 6.0, 17, &["Variable Separable", "Linear DE"]),
            (4, 10, "Vector Algebra", "ncert_core", 7.0, 19, &["Dot & Cross Product"]),
            (4, 11, "Three Dimensional Geometry", "ncert_core", 7.0, 20, &["Shortest Distance", "Direction Cosines"]),
            (5, 12, "Linear Programming", "ncert_core", 5.0, 10, &["Graphical Method"]),
            (6, 13, "Probability", "ncert_core", 5.0, 16, &["Conditional Probability", "Bayes' Theorem"]),
        ],
        ("12", "BIO") | ("12", "BOT") | ("12", "ZOO") => vec![
            (1, 1, "Sexual Reproduction in Flowering Plants", "ncert_core", 8.0, 24, &["Double Fertilization", "Apomixis"]),
            (1, 2, "Human Reproduction", "ncert_core", 8.0, 26, &["Gametogenesis", "Menstrual Cycle"]),
            (1, 3, "Reproductive Health", "ncert_core", 4.0, 11, &["ART", "Contraception"]),
            (2, 4, "Principles of Inheritance and Variation", "ncert_core", 10.0, 32, &["Mendel's Laws", "Linkage", "Pedigree"]),
            (2, 5, "Molecular Basis of Inheritance", "ncert_core", 10.0, 35, &["DNA Replication", "Transcription", "Lac Operon"]),
            (2, 6, "Evolution", "ncert_core", 5.0, 14, &["Hardy-Weinberg Principle", "Adaptive Radiation"]),
            (3, 7, "Human Health and Disease", "ncert_core", 8.0, 22, &["Immunity", "Cancer", "HIV"]),
            (4, 8, "Biotechnology: Principles and Processes", "ncert_core", 7.0, 27, &["Restriction Enzymes", "PCR"]),
            (4, 9, "Biotechnology and its Applications", "ncert_core", 5.0, 18, &["Bt Cotton", "Gene Therapy"]),
            (5, 10, "Ecosystem & Biodiversity Conservation", "ncert_core", 5.0, 15, &["Energy Flow", "Hotspots"]),
        ],
        ("10", "MATH") => vec![
            (1, 1, "Real Numbers", "ncert_core", 6.0, 18, &["Fundamental Theorem of Arithmetic", "Irrationality"]),
            (2, 2, "Polynomials", "ncert_core", 5.0, 16, &["Zeroes & Coefficients"]),
            (2, 3, "Pair of Linear Equations in Two Variables", "ncert_core", 6.0, 19, &["Substitution", "Elimination"]),
            (2, 4, "Quadratic Equations", "ncert_core", 6.0, 22, &["Discriminant", "Nature of Roots"]),
            (2, 5, "Arithmetic Progressions", "ncert_core", 6.0, 20, &["nth Term", "Sum of n Terms"]),
            (3, 6, "Coordinate Geometry", "ncert_core", 6.0, 17, &["Distance Formula", "Section Formula"]),
            (4, 7, "Triangles", "ncert_core", 8.0, 24, &["BPT / Thales Theorem", "Similarity"]),
            (4, 8, "Circles", "ncert_core", 7.0, 18, &["Tangents to a Circle"]),
            (5, 9, "Introduction to Trigonometry", "ncert_core", 8.0, 26, &["Trigonometric Identities"]),
            (5, 10, "Some Applications of Trigonometry", "ncert_core", 4.0, 15, &["Heights and Distances"]),
            (6, 11, "Areas Related to Circles", "ncert_core", 5.0, 13, &["Sector & Segment Area"]),
            (6, 12, "Surface Areas and Volumes", "ncert_core", 5.0, 16, &["Combinations of Solids"]),
            (7, 13, "Statistics & Probability", "ncert_core", 8.0, 21, &["Mean, Median, Mode", "Classical Probability"]),
            (4, 14, "Constructions (Legacy)", "rationalized_deleted", 0.0, 6, &["Tangent Construction"]),
        ],
        _ => vec![
            (1, 1, "Core Concepts & Fundamentals", "ncert_core", 16.0, 20, &["Definitions", "Core Laws", "Applications"]),
            (2, 2, "Analytical & Numerical Problem Solving", "ncert_core", 20.0, 26, &["Derivations", "Formula Applications"]),
            (3, 3, "Applied Case Studies & Experimental Skills", "ncert_core", 18.0, 19, &["Data Interpretation", "Lab Protocols"]),
            (4, 4, "Regional / Board-Specific Enrichment", "state_addition", 10.0, 9, &["State SCERT Addition"]),
            (5, 5, "Higher-Order Synthesis & Revision", "ncert_core", 16.0, 18, &["Long Answer Synthesis", "Previous Year Trends"]),
        ],
    };

    raw.into_iter()
        .map(|(unit, ch, title, status, wt, freq, topics)| SyllabusChapterPayload {
            board_code: board_code.to_ascii_uppercase(),
            grade: g.to_string(),
            subject_code: subj.clone(),
            unit_number: unit,
            chapter_number: ch,
            title: title.to_string(),
            ncert_canonical_id: Some(format!("NCERT_{g}_{subj}_CH{ch:02}")),
            syllabus_status: status.to_string(),
            weightage_marks: wt,
            pyq_frequency_count: freq,
            topics: sv(topics),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_covers_all_28_states_and_8_uts_plus_national() {
        let boards = list_all_indian_exam_boards();
        for required in [
            "CBSE", "CISCE", "NIOS", "NCERT", "JEE_MAIN", "JEE_ADV", "NEET_UG",
            "AP", "AR", "AS", "BR", "CG", "GA", "GJ", "HR", "HP", "JH", "KA", "KL",
            "MP", "MH", "MN", "ML", "MZ", "NL", "OR", "PB", "RJ", "SK", "TN", "TS",
            "TR", "UP", "UK", "WB", "AN", "CH", "DN", "DL", "JK", "LA", "LD", "PY",
        ] {
            assert!(
                boards.iter().any(|b| b.code == required),
                "missing board/state code {required}"
            );
        }
        assert_eq!(boards.len(), 43);
        let state_count = boards.iter().filter(|b| b.category == "state").count();
        let ut_count = boards.iter().filter(|b| b.category == "ut").count();
        assert_eq!(state_count, 28);
        assert_eq!(ut_count, 8);
    }

    #[test]
    fn test_blueprints_match_official_marks_and_counts() {
        let jee = resolve_blueprint("JEE_MAIN", "JEE_MAIN", "full");
        let jee_q: usize = jee.sections.iter().map(|s| s.question_count).sum();
        assert_eq!(jee_q, 75);
        assert_eq!(jee.total_marks, 300.0);
        assert_eq!(jee.negative_marking.as_ref().unwrap().wrong_penalty, 1.0);

        let neet = resolve_blueprint("NEET_UG", "NEET_UG", "full");
        let neet_q: usize = neet.sections.iter().map(|s| s.question_count).sum();
        assert_eq!(neet_q, 180);
        assert_eq!(neet.total_marks, 720.0);

        let cbse = resolve_blueprint("CBSE", "12", "full");
        assert_eq!(cbse.total_marks, 80.0);
    }
}
