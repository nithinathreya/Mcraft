use super::deep_remove::{
    clean_rgb_image_deep, is_text_color_hsv, is_text_color_rgb, DeepWatermarkConfig,
    WatermarkColorPreset,
};
use super::fast_remove::clean_pdf_fast;
use super::text_filter::filter_watermark_text_items;
use crate::engines::indic_proofread::RawPdfTextItem;
use image::{Rgb, RgbImage};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use uuid::Uuid;

fn mk_item(text: &str, left: f32, top: f32, font_px: f32, rot: f32, opacity: f32) -> RawPdfTextItem {
    RawPdfTextItem {
        raw_text: text.to_string(),
        font_name: "NotoSans".to_string(),
        style_family: "sans-serif".to_string(),
        left_pct: left,
        right_pct: (left + 12.0).min(100.0),
        top_pct: top,
        height_pct: (font_px / 10.0).max(1.5),
        font_size_px: font_px,
        item_width_px: 80.0,
        rotation_deg: rot,
        opacity,
    }
}

#[test]
fn test_diagonal_and_overlapping_watermarks_stripped_body_preserved() {
    let items = vec![
        // Real horizontal body paragraph
        mk_item("ಭಾರತದ", 10.0, 20.0, 12.0, 0.0, 1.0),
        mk_item("ಇತಿಹಾಸ", 24.0, 20.0, 12.0, 0.0, 1.0),
        mk_item("ಬಹಳ", 38.0, 20.0, 12.0, 0.0, 1.0),
        // 45-degree diagonal NCERT watermark
        mk_item("© NCERT not to be republished", 15.0, 20.0, 18.0, 45.0, 1.0),
        // Low-opacity translucent watermark
        mk_item("CONFIDENTIAL", 20.0, 35.0, 22.0, 0.0, 0.3),
        // Oversized overlapping background watermark (spans across multiple body words)
        RawPdfTextItem {
            raw_text: "DRAFT".to_string(),
            font_name: "NotoSans".to_string(),
            style_family: "sans-serif".to_string(),
            left_pct: 12.0,
            right_pct: 42.0,
            top_pct: 19.0,
            height_pct: 4.8,
            font_size_px: 48.0,
            item_width_px: 220.0,
            rotation_deg: 0.0,
            opacity: 1.0,
        },
        // Standalone chapter heading in whitespace (must be PRESERVED)
        mk_item("Chapter 1", 10.0, 5.0, 28.0, 0.0, 1.0),
        // Page number (must be PRESERVED even if repeated)
        mk_item("12", 50.0, 95.0, 10.0, 0.0, 1.0),
        // Repeated interior watermark across pages
        mk_item("Coaching Academy", 30.0, 50.0, 14.0, 0.0, 1.0),
    ];

    let repeated = vec!["coaching academy".to_string(), "12".to_string()];
    let out = filter_watermark_text_items(&items, &repeated);
    let texts: Vec<&str> = out.kept.iter().map(|i| i.raw_text.as_str()).collect();

    assert!(texts.contains(&"ಭಾರತದ"));
    assert!(texts.contains(&"ಇತಿಹಾಸ"));
    assert!(texts.contains(&"ಬಹಳ"));
    assert!(texts.contains(&"Chapter 1"));
    assert!(texts.contains(&"12"));
    assert!(!texts.contains(&"© NCERT not to be republished"));
    assert!(!texts.contains(&"CONFIDENTIAL"));
    assert!(!texts.contains(&"DRAFT"));
    assert!(!texts.contains(&"Coaching Academy"));
    assert_eq!(out.removed_count, 4);
}

#[test]
fn test_fast_mode_lopdf_strips_watermark_annotation_and_artifact() {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let content = Content {
        operations: vec![
            Operation::new(
                "BDC",
                vec![
                    Object::Name(b"Artifact".to_vec()),
                    Object::Dictionary(dictionary! {
                        "Subtype" => "Watermark",
                    }),
                ],
            ),
            Operation::new("BT", vec![]),
            Operation::new("EMC", vec![]),
            Operation::new("BT", vec![]),
            Operation::new("ET", vec![]),
        ],
    };
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
    let wm_annot_id = doc.add_object(dictionary! {
        "Type" => "Annot",
        "Subtype" => "Watermark",
        "Rect" => vec![0.into(), 0.into(), 100.into(), 20.into()],
    });
    let hl_annot_id = doc.add_object(dictionary! {
        "Type" => "Annot",
        "Subtype" => "Highlight",
        "Rect" => vec![10.into(), 10.into(), 50.into(), 25.into()],
    });
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content_id,
        "Annots" => vec![wm_annot_id.into(), hl_annot_id.into()],
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    let dir = std::env::temp_dir().join(format!("mcraft_wm_test_{}", Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("in.pdf");
    let dst = dir.join("out.pdf");
    doc.save(&src).unwrap();

    let report = clean_pdf_fast(&src, &dst).unwrap();
    assert_eq!(report.annotations_removed, 1);
    assert_eq!(report.artifact_blocks_removed, 1);
    assert!(src.exists());
    assert!(dst.exists());

    // Verify user highlight annotation is preserved
    let cleaned = Document::load(&dst).unwrap();
    let cleaned_page = cleaned.get_pages().into_values().next().unwrap();
    let annots = cleaned
        .get_dictionary(cleaned_page)
        .unwrap()
        .get(b"Annots")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(annots.len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_deep_mode_rgb_hsv_watermark_cleaning() {
    assert!(is_text_color_rgb(25, 25, 25, 140));
    assert!(!is_text_color_rgb(190, 190, 190, 140));
    assert!(is_text_color_hsv(25, 25, 25, 40, 160));
    assert!(!is_text_color_hsv(240, 180, 180, 40, 160));

    let mut img = RgbImage::from_pixel(40, 40, Rgb([255, 255, 255]));
    // Black body text block (2x2 so speckle cleanup preserves it)
    img.put_pixel(10, 10, Rgb([25, 25, 25]));
    img.put_pixel(11, 10, Rgb([25, 25, 25]));
    img.put_pixel(10, 11, Rgb([25, 25, 25]));
    img.put_pixel(11, 11, Rgb([25, 25, 25]));
    // Light gray watermark pixel
    img.put_pixel(20, 20, Rgb([190, 190, 190]));
    // Faint red watermark pixel
    img.put_pixel(25, 25, Rgb([240, 180, 180]));

    let cfg = DeepWatermarkConfig::from_preset(WatermarkColorPreset::Auto);
    let cleaned = clean_rgb_image_deep(&img, &cfg);

    assert_eq!(*cleaned.get_pixel(10, 10), Rgb([25, 25, 25]));
    assert_eq!(*cleaned.get_pixel(20, 20), Rgb([255, 255, 255]));
    assert_eq!(*cleaned.get_pixel(25, 25), Rgb([255, 255, 255]));
}
