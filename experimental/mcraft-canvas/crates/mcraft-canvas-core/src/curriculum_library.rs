use crate::schema::{CanvasElement, ElementType};
use crate::skeleton::{expand_skeletons, BindingEndpointSpec, ElementSkeleton, LabelSpec};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryItem {
    pub id: String,
    pub status: String,
    pub name: String,
    pub created: i64,
    pub elements: Vec<CanvasElement>,
}

fn shape(
    id: &str,
    kind: ElementType,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    bg: &str,
    stroke: &str,
    label: &str,
    fs: f64,
) -> ElementSkeleton {
    ElementSkeleton {
        id: Some(id.to_string()),
        kind,
        x,
        y,
        width: Some(w),
        height: Some(h),
        background_color: Some(bg.to_string()),
        stroke_color: Some(stroke.to_string()),
        fill_style: Some("solid".to_string()),
        stroke_width: Some(2.0),
        stroke_style: None,
        roughness: Some(1.0),
        opacity: None,
        label: Some(LabelSpec {
            text: label.to_string(),
            font_size: Some(fs),
            font_family: Some(1),
            stroke_color: Some("#1e293b".to_string()),
        }),
        text: None,
        font_size: None,
        font_family: None,
        points: None,
        start: None,
        end: None,
        start_arrowhead: None,
        end_arrowhead: None,
        name: None,
    }
}

fn arrow_link(id: &str, from: &str, to: &str) -> ElementSkeleton {
    ElementSkeleton {
        id: Some(id.to_string()),
        kind: ElementType::Arrow,
        x: 0.0,
        y: 0.0,
        width: None,
        height: None,
        background_color: None,
        stroke_color: Some("#4f46e5".to_string()),
        fill_style: None,
        stroke_width: Some(2.0),
        stroke_style: Some("solid".to_string()),
        roughness: Some(1.0),
        opacity: None,
        label: None,
        text: None,
        font_size: None,
        font_family: None,
        points: None,
        start: Some(BindingEndpointSpec { id: from.to_string() }),
        end: Some(BindingEndpointSpec { id: to.to_string() }),
        start_arrowhead: None,
        end_arrowhead: Some("arrow".to_string()),
        name: None,
    }
}

pub fn build_default_indian_curriculum_library() -> Vec<LibraryItem> {
    vec![
        LibraryItem {
            id: "mcraft_lib_hub".to_string(),
            status: "published".to_string(),
            name: "Central Mind Map Hub".to_string(),
            created: 1734400000000,
            elements: expand_skeletons(&[
                shape("hub_c", ElementType::Ellipse, 160.0, 120.0, 180.0, 84.0, "#e0e7ff", "#4338ca", "Core Topic", 17.0),
                shape("hub_1", ElementType::Rectangle, 0.0, 0.0, 140.0, 54.0, "#fef3c7", "#b45309", "Definition", 14.0),
                shape("hub_2", ElementType::Rectangle, 360.0, 0.0, 140.0, 54.0, "#dcfce7", "#15803d", "Formula / Rule", 14.0),
                shape("hub_3", ElementType::Rectangle, 0.0, 250.0, 140.0, 54.0, "#fce7f3", "#be185d", "Examples", 14.0),
                shape("hub_4", ElementType::Rectangle, 360.0, 250.0, 140.0, 54.0, "#e0f2fe", "#0369a1", "NCERT Qs", 14.0),
                arrow_link("he1", "hub_c", "hub_1"),
                arrow_link("he2", "hub_c", "hub_2"),
                arrow_link("he3", "hub_c", "hub_3"),
                arrow_link("he4", "hub_c", "hub_4"),
            ]),
        },
        LibraryItem {
            id: "mcraft_lib_ncert_card".to_string(),
            status: "published".to_string(),
            name: "NCERT Chapter Summary Card".to_string(),
            created: 1734400000000,
            elements: expand_skeletons(&[shape(
                "nc_card",
                ElementType::Rectangle,
                0.0,
                0.0,
                300.0,
                160.0,
                "#f8fafc",
                "#1e293b",
                "NCERT Chapter Summary\n• Key Formula\n• Important Dates\n• Exam Tip",
                14.0,
            )]),
        },
        LibraryItem {
            id: "mcraft_lib_cycle".to_string(),
            status: "published".to_string(),
            name: "4-Step Process Cycle".to_string(),
            created: 1734400000000,
            elements: expand_skeletons(&[
                shape("c1", ElementType::Rectangle, 120.0, 0.0, 130.0, 50.0, "#dcfce7", "#15803d", "1. Stage", 14.0),
                shape("c2", ElementType::Rectangle, 280.0, 90.0, 130.0, 50.0, "#e0f2fe", "#0369a1", "2. Stage", 14.0),
                shape("c3", ElementType::Rectangle, 120.0, 180.0, 130.0, 50.0, "#fef3c7", "#b45309", "3. Stage", 14.0),
                shape("c4", ElementType::Rectangle, -40.0, 90.0, 130.0, 50.0, "#fce7f3", "#be185d", "4. Stage", 14.0),
                arrow_link("ce1", "c1", "c2"),
                arrow_link("ce2", "c2", "c3"),
                arrow_link("ce3", "c3", "c4"),
                arrow_link("ce4", "c4", "c1"),
            ]),
        },
        LibraryItem {
            id: "mcraft_lib_timeline".to_string(),
            status: "published".to_string(),
            name: "History / Polity Timeline Strip".to_string(),
            created: 1734400000000,
            elements: expand_skeletons(&[
                shape("t1", ElementType::Rectangle, 0.0, 0.0, 140.0, 56.0, "#fef3c7", "#92400e", "Event 1", 14.0),
                shape("t2", ElementType::Rectangle, 190.0, 0.0, 140.0, 56.0, "#fed7aa", "#9a3412", "Event 2", 14.0),
                shape("t3", ElementType::Rectangle, 380.0, 0.0, 140.0, 56.0, "#fecaca", "#991b1b", "Event 3", 14.0),
                arrow_link("te1", "t1", "t2"),
                arrow_link("te2", "t2", "t3"),
            ]),
        },
    ]
}
