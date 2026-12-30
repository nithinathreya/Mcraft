use crate::error::AppError;
use printpdf::*;
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};

/// Detects the primary Indic script present in a line of text so an appropriate
/// embedded Unicode TrueType font can be selected instead of WinAnsi Helvetica.
pub fn detect_indic_script(text: &str) -> Option<&'static str> {
    for ch in text.chars() {
        let code = ch as u32;
        match code {
            0x0900..=0x097F => return Some("devanagari"),
            0x0980..=0x09FF => return Some("bengali"),
            0x0A00..=0x0A7F => return Some("gurmukhi"),
            0x0A80..=0x0AFF => return Some("gujarati"),
            0x0B00..=0x0B7F => return Some("oriya"),
            0x0B80..=0x0BFF => return Some("tamil"),
            0x0C00..=0x0C7F => return Some("telugu"),
            0x0C80..=0x0CFF => return Some("kannada"),
            0x0D00..=0x0D7F => return Some("malayalam"),
            _ => {}
        }
    }
    None
}

fn candidate_unicode_font_paths(script: Option<&str>) -> Vec<PathBuf> {
    let mut names: Vec<&str> = Vec::new();
    match script {
        Some("devanagari") => names.push("NotoSansDevanagari-Regular.ttf"),
        Some("kannada") => names.push("NotoSansKannada-Regular.ttf"),
        Some("tamil") => names.push("NotoSansTamil-Regular.ttf"),
        Some("telugu") => names.push("NotoSansTelugu-Regular.ttf"),
        Some("bengali") => names.push("NotoSansBengali-Regular.ttf"),
        Some("malayalam") => names.push("NotoSansMalayalam-Regular.ttf"),
        Some("gujarati") => names.push("NotoSansGujarati-Regular.ttf"),
        Some("gurmukhi") => names.push("NotoSansGurmukhi-Regular.ttf"),
        Some("oriya") => names.push("NotoSansOriya-Regular.ttf"),
        _ => {}
    }
    names.push("NotoSans-Regular.ttf");

    let roots = [
        "assets/fonts",
        "src-tauri/assets/fonts",
        "/opt/homebrew/share/fonts",
        "/usr/share/fonts/truetype/noto",
        "/Library/Fonts",
        "/System/Library/Fonts/Supplemental",
    ];
    let mut paths = Vec::new();
    for root in roots {
        for name in &names {
            paths.push(Path::new(root).join(name));
        }
    }
    paths
}

fn try_load_unicode_font(doc: &PdfDocumentReference, script: Option<&str>) -> Option<IndirectFontRef> {
    for path in candidate_unicode_font_paths(script) {
        if path.is_file() {
            if let Ok(file) = File::open(&path) {
                if let Ok(font) = doc.add_external_font(BufReader::new(file)) {
                    return Some(font);
                }
            }
        }
    }
    None
}

/// Export a clean printable A4 PDF document (Question Paper, Study Plan, or Attendance Register).
/// Selects bundled/system Noto Unicode TrueType fonts automatically when Indic script text is detected.
pub fn export_simple_a4_pdf(
    out_path: &Path,
    title: &str,
    subtitle: &str,
    lines: &[String],
) -> Result<(), AppError> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let (doc, page1, layer1) = PdfDocument::new(title, Mm(210.0), Mm(297.0), "Layer 1");
    let fallback_font = doc
        .add_builtin_font(BuiltinFont::Helvetica)
        .map_err(|e| AppError::ExternalTool(e.to_string()))?;
    let fallback_bold = doc
        .add_builtin_font(BuiltinFont::HelveticaBold)
        .map_err(|e| AppError::ExternalTool(e.to_string()))?;

    let mut script_fonts: std::collections::HashMap<Option<&'static str>, Option<IndirectFontRef>> =
        std::collections::HashMap::new();
    let resolve_font = |doc: &PdfDocumentReference,
                        cache: &mut std::collections::HashMap<Option<&'static str>, Option<IndirectFontRef>>,
                        text: &str,
                        bold: bool| {
        let script = detect_indic_script(text);
        if script.is_some() {
            cache
                .entry(script)
                .or_insert_with(|| try_load_unicode_font(doc, script));
            if let Some(Some(ref f)) = cache.get(&script) {
                return f.clone();
            }
        } else if !bold {
            cache
                .entry(None)
                .or_insert_with(|| try_load_unicode_font(doc, None));
            if let Some(Some(ref f)) = cache.get(&None) {
                return f.clone();
            }
        }
        if bold {
            fallback_bold.clone()
        } else {
            fallback_font.clone()
        }
    };

    let mut current_layer = doc.get_page(page1).get_layer(layer1);
    let mut y = 278.0_f32;

    let title_font = resolve_font(&doc, &mut script_fonts, title, true);
    current_layer.use_text(title, 16.0, Mm(18.0), Mm(y), &title_font);
    y -= 8.0;
    let sub_font = resolve_font(&doc, &mut script_fonts, subtitle, false);
    current_layer.use_text(subtitle, 10.0, Mm(18.0), Mm(y), &sub_font);
    y -= 10.0;

    for line in lines {
        if y < 20.0 {
            let (p, l) = doc.add_page(Mm(210.0), Mm(297.0), "Page");
            current_layer = doc.get_page(p).get_layer(l);
            y = 278.0;
        }
        let line_font = resolve_font(&doc, &mut script_fonts, line, false);
        current_layer.use_text(line, 10.0, Mm(18.0), Mm(y), &line_font);
        y -= 6.5;
    }

    let file = File::create(out_path)?;
    doc.save(&mut BufWriter::new(file))
        .map_err(|e| AppError::ExternalTool(format!("PDF save failed: {e}")))?;
    Ok(())
}

/// Export an offline Ed25519-signed certificate as a printable landscape A4 PDF.
#[allow(clippy::too_many_arguments)]
pub fn export_certificate_pdf(
    out_path: &Path,
    issuer_name: &str,
    credential_type: &str,
    recipient_name: &str,
    title: &str,
    description: &str,
    cert_code: &str,
    issued_date: &str,
    score_line: &str,
    signature_prefix: &str,
    verify_url: &str,
) -> Result<(), AppError> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let (doc, page1, layer1) = PdfDocument::new(
        &format!("{recipient_name} — {title}"),
        Mm(297.0),
        Mm(210.0),
        "Certificate",
    );
    let fallback_font = doc
        .add_builtin_font(BuiltinFont::Helvetica)
        .map_err(|e| AppError::ExternalTool(e.to_string()))?;
    let fallback_bold = doc
        .add_builtin_font(BuiltinFont::HelveticaBold)
        .map_err(|e| AppError::ExternalTool(e.to_string()))?;

    let mut script_fonts: std::collections::HashMap<Option<&'static str>, Option<IndirectFontRef>> =
        std::collections::HashMap::new();
    let resolve_font = |doc: &PdfDocumentReference,
                        cache: &mut std::collections::HashMap<Option<&'static str>, Option<IndirectFontRef>>,
                        text: &str,
                        bold: bool| {
        let script = detect_indic_script(text);
        if script.is_some() {
            cache
                .entry(script)
                .or_insert_with(|| try_load_unicode_font(doc, script));
            if let Some(Some(ref f)) = cache.get(&script) {
                return f.clone();
            }
        }
        if bold {
            fallback_bold.clone()
        } else {
            fallback_font.clone()
        }
    };

    let layer = doc.get_page(page1).get_layer(layer1);
    let badge = match credential_type {
        "merit" => "CERTIFICATE OF MERIT",
        "cpd" => "NEP 2020 CPD CERTIFICATE",
        "participation" => "CERTIFICATE OF PARTICIPATION",
        _ => "CERTIFICATE OF COMPLETION",
    };

    let f_issuer = resolve_font(&doc, &mut script_fonts, issuer_name, true);
    layer.use_text(issuer_name.to_uppercase(), 14.0, Mm(24.0), Mm(182.0), &f_issuer);
    layer.use_text(badge, 26.0, Mm(24.0), Mm(162.0), &fallback_bold);
    layer.use_text("This is to certify that", 12.0, Mm(24.0), Mm(142.0), &fallback_font);

    let f_rec = resolve_font(&doc, &mut script_fonts, recipient_name, true);
    layer.use_text(recipient_name, 30.0, Mm(24.0), Mm(124.0), &f_rec);

    let desc_line = if description.trim().is_empty() {
        "has fulfilled the academic requirements for"
    } else {
        description.trim()
    };
    let f_desc = resolve_font(&doc, &mut script_fonts, desc_line, false);
    layer.use_text(desc_line, 12.0, Mm(24.0), Mm(106.0), &f_desc);

    let f_title = resolve_font(&doc, &mut script_fonts, title, true);
    layer.use_text(title, 20.0, Mm(24.0), Mm(92.0), &f_title);

    let f_score = resolve_font(&doc, &mut script_fonts, score_line, false);
    layer.use_text(score_line, 13.0, Mm(24.0), Mm(78.0), &f_score);

    layer.use_text(
        format!("Certificate Code: {cert_code}"),
        10.0,
        Mm(24.0),
        Mm(46.0),
        &fallback_bold,
    );
    layer.use_text(
        format!("Ed25519 Signature: {signature_prefix}..."),
        9.0,
        Mm(24.0),
        Mm(39.0),
        &fallback_font,
    );
    layer.use_text(
        format!("Verify offline: {verify_url}"),
        9.0,
        Mm(24.0),
        Mm(32.0),
        &fallback_font,
    );
    layer.use_text(
        format!("Issued: {issued_date}  |  MCraft Offline Verifiable Credential"),
        9.0,
        Mm(24.0),
        Mm(24.0),
        &fallback_font,
    );

    let file = File::create(out_path)?;
    doc.save(&mut BufWriter::new(file))
        .map_err(|e| AppError::ExternalTool(format!("Certificate PDF save failed: {e}")))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn test_export_certificate_pdf() {
        let out = std::env::temp_dir().join(format!("mcraft_cert_{}.pdf", Uuid::new_v4()));
        export_certificate_pdf(
            &out,
            "Vidya Public School",
            "merit",
            "Aarav Sharma",
            "Class 10 Science Mastery",
            "Completed with distinction",
            "MC-MRT-2345-ABCD",
            "2026-12-30",
            "Achieved 91.5%",
            "a1b2c3d4e5f6",
            "http://192.168.1.5:8421/verify/MC-MRT-2345-ABCD",
        )
        .unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.len() > 200);
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn test_indic_script_detection_and_mixed_pdf_export() {
        assert_eq!(detect_indic_script("Hello World"), None);
        assert_eq!(detect_indic_script("नमस्ते भारत"), Some("devanagari"));
        assert_eq!(detect_indic_script("ಕನ್ನಡ ಪಠ್ಯ"), Some("kannada"));
        assert_eq!(detect_indic_script("தமிழ்"), Some("tamil"));

        let out = std::env::temp_dir().join(format!("mcraft_indic_{}.pdf", Uuid::new_v4()));
        let lines = vec![
            "English: Newton's Second Law".to_string(),
            "Hindi: न्यूटन का दूसरा नियम".to_string(),
            "Kannada: ನ್ಯೂಟನ್‌ನ ಎರಡನೇ ನಿಯಮ".to_string(),
        ];
        export_simple_a4_pdf(&out, "MCraft Mixed Test", "CBSE Class 10", &lines).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.len() > 200);
        let _ = std::fs::remove_file(&out);
    }
}
