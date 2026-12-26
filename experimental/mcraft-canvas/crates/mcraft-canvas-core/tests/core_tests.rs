use mcraft_canvas_core::binding::update_bound_dependents;
use mcraft_canvas_core::curriculum_library::build_default_indian_curriculum_library;
use mcraft_canvas_core::legacy_migration::convert_legacy_flow_to_elements;
use mcraft_canvas_core::mermaid::parse_mermaid_to_elements;
use mcraft_canvas_core::rough::{rough_hachure_fill, rough_rectangle};
use mcraft_canvas_core::schema::{CanvasElement, CanvasScene, ElementType};
use mcraft_canvas_core::state::{CanvasSession, CanvasTool};
use mcraft_canvas_core::svg_export::export_svg;
use serde_json::json;
use std::collections::HashMap;

#[test]
fn test_lossless_excalidraw_v2_round_trip_with_indic_and_custom_data() {
    let raw = json!({
        "type": "excalidraw",
        "version": 2,
        "elements": [
            {
                "id": "rect_kn",
                "type": "rectangle",
                "x": 100.0,
                "y": 120.0,
                "width": 260.0,
                "height": 72.0,
                "strokeColor": "#4338ca",
                "backgroundColor": "#e0e7ff",
                "fillStyle": "solid",
                "strokeWidth": 2.0,
                "strokeStyle": "solid",
                "roughness": 1.0,
                "opacity": 100.0,
                "seed": 42,
                "version": 3,
                "versionNonce": 999,
                "isDeleted": false,
                "groupIds": [],
                "frameId": null,
                "roundness": { "type": 3 },
                "boundElements": [{ "id": "txt_kn", "type": "text" }],
                "customData": { "curriculumLink": { "board": "KTBS", "chapter": "ಭಾಷಾವಿಜ್ಞಾನ" } }
            },
            {
                "id": "txt_kn",
                "type": "text",
                "x": 112.0,
                "y": 144.0,
                "width": 236.0,
                "height": 24.0,
                "text": "ಮುಖ್ಯರಸ್ತೆ • ಭಾಷಾವಿಜ್ಞಾನ",
                "originalText": "ಮುಖ್ಯರಸ್ತೆ • ಭಾಷಾವಿಜ್ಞಾನ",
                "fontSize": 16.0,
                "fontFamily": 1,
                "textAlign": "center",
                "verticalAlign": "middle",
                "containerId": "rect_kn",
                "lineHeight": 1.25
            }
        ],
        "appState": { "viewBackgroundColor": "#ffffff", "gridSize": 20.0 },
        "files": {}
    });

    let scene: CanvasScene = serde_json::from_value(raw).expect("parse v2 scene");
    assert_eq!(scene.elements.len(), 2);
    assert_eq!(scene.elements[0].extra.get("roundness"), Some(&json!({ "type": 3 })));
    assert_eq!(
        scene.elements[0].custom_data.as_ref().unwrap()["curriculumLink"]["chapter"],
        "ಭಾಷಾವಿಜ್ಞಾನ"
    );
    let back = serde_json::to_value(&scene).expect("serialize back");
    assert_eq!(back["elements"][1]["text"], "ಮುಖ್ಯರಸ್ತೆ • ಭಾಷಾವಿಜ್ಞಾನ");
    assert_eq!(back["elements"][0]["roundness"]["type"], 3);
}

#[test]
fn test_deterministic_rough_geometry_and_hachure() {
    let a = rough_rectangle(10.0, 20.0, 120.0, 60.0, 0.0, 1.0, 12345);
    let b = rough_rectangle(10.0, 20.0, 120.0, 60.0, 0.0, 1.0, 12345);
    assert_eq!(a, b);
    assert!(!a.is_empty());

    let poly = [[0.0, 0.0], [100.0, 0.0], [100.0, 80.0], [0.0, 80.0]];
    let hatch = rough_hachure_fill(&poly, -41.0, 8.0, 1.0, 77);
    assert!(hatch.len() >= 10);
}

#[test]
fn test_curriculum_library_and_legacy_migration_bindings() {
    let lib = build_default_indian_curriculum_library();
    assert_eq!(lib.len(), 4);
    let hub = &lib[0];
    let arrows: Vec<&CanvasElement> = hub.elements.iter().filter(|e| e.kind == ElementType::Arrow).collect();
    assert_eq!(arrows.len(), 4);
    for a in arrows {
        assert_eq!(a.elbowed, Some(false));
        assert!(a.width >= 1.0 && a.height >= 1.0);
    }

    let nodes = vec![
        json!({ "id": "n1", "position": { "x": 0.0, "y": 0.0 }, "data": { "label": "Force", "nodeType": "root_topic" } }),
        json!({ "id": "n2", "position": { "x": 320.0, "y": 0.0 }, "data": { "label": "Acceleration" } }),
    ];
    let edges = vec![json!({ "id": "e1", "source": "n1", "target": "n2" })];
    let mut els = convert_legacy_flow_to_elements(&nodes, &edges);
    let n1 = els.iter().find(|e| e.id == "n1").unwrap();
    let n2 = els.iter().find(|e| e.id == "n2").unwrap();
    assert!(n1.bound_elements.as_ref().unwrap().iter().any(|b| b.id == "e1" && b.kind == "arrow"));
    assert!(n2.bound_elements.as_ref().unwrap().iter().any(|b| b.id == "e1" && b.kind == "arrow"));

    let orig_arrow_x = els.iter().find(|e| e.id == "e1").unwrap().x;
    if let Some(el) = els.iter_mut().find(|e| e.id == "n1") {
        el.x += 50.0;
    }
    update_bound_dependents(&mut els, "n1");
    let moved_arrow_x = els.iter().find(|e| e.id == "e1").unwrap().x;
    assert!((moved_arrow_x - (orig_arrow_x + 50.0)).abs() < 1e-6);
}

#[test]
fn test_mermaid_flowchart_sugiyama_with_indic_and_subgraph() {
    let src = r#"
flowchart TD
    subgraph "Ch 4"
        root["ವರ್ಗ ಸಮೀಕರಣಗಳು"] --> std["ax² + bx + c = 0"]
        root --> disc{"D = b² - 4ac"}
    end
    disc -->|D >= 0| real((Real Roots))
"#;
    let els = parse_mermaid_to_elements(src);
    assert!(els.iter().any(|e| e.kind == ElementType::Frame && e.name.as_deref() == Some("Ch 4")));
    assert!(els.iter().any(|e| e.kind == ElementType::Diamond));
    assert!(els.iter().any(|e| e.kind == ElementType::Ellipse));
    assert!(els.iter().filter(|e| e.kind == ElementType::Arrow).count() == 3);
    assert!(els.iter().any(|e| e.text.as_deref() == Some("ವರ್ಗ ಸಮೀಕರಣಗಳು")));

    let svg = export_svg(&els, &HashMap::new(), "#ffffff", 24.0);
    assert!(svg.starts_with("<svg "));
    assert!(svg.contains("ವರ್ಗ ಸಮೀಕರಣಗಳು"));
    assert!(svg.ends_with("</svg>\n"));
}

#[test]
fn test_interactive_session_draw_drag_undo_redo() {
    let mut s = CanvasSession::new();
    s.set_tool(CanvasTool::Rectangle);
    s.pointer_down(100.0, 100.0, false);
    s.pointer_move(260.0, 180.0);
    s.pointer_up();
    assert_eq!(s.elements.len(), 1);
    assert_eq!(s.tool, CanvasTool::Select);

    // Draw arrow starting on rectangle
    s.set_tool(CanvasTool::Arrow);
    s.pointer_down(258.0, 140.0, false);
    s.pointer_move(400.0, 140.0);
    s.pointer_up();
    assert_eq!(s.elements.len(), 2);
    assert!(s.elements[1].start_binding.is_some());

    // Drag rectangle -> bound arrow updates
    let arrow_before_x = s.elements[1].x;
    s.pointer_down(150.0, 140.0, false);
    s.pointer_move(190.0, 160.0);
    s.pointer_up();
    assert!(s.elements[1].x > arrow_before_x);

    // Undo / Redo
    let batch = s.render_frame(1200.0, 800.0);
    assert!(!batch.ops.is_empty());
    assert!(s.undo());
    assert!(s.redo());

    // Text editing overlay
    s.double_click(500.0, 300.0);
    let editor = s.get_active_text_editor_rect().expect("text editor active");
    s.commit_text_edit(&editor.element_id, "नमस्ते ಕನ್ನಡ".to_string(), 140.0, 26.0);
    assert!(s.elements.iter().any(|e| e.text.as_deref() == Some("नमस्ते ಕನ್ನಡ")));
}
