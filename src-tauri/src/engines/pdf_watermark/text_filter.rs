//! Stage 0B: Pre-Proofread Vector & Text-Item Watermark Filter (< 1 ms/page).
//!
//! Runs immediately before `indic_proofread` Stage 1 line clustering so Clean Reading (`flow`)
//! and Text Layout (`layout`) never receive diagonal overlays, low-opacity stamps, oversized
//! overlapping background text, or cross-page repeated watermarks.

use crate::engines::indic_proofread::RawPdfTextItem;
use std::collections::HashSet;

const KNOWN_WATERMARK_PHRASES: &[&str] = &[
    "not to be republished",
    "@ktbs",
    "ncert not to be",
    "rationalised 2023-24",
    "rationalized 2023-24",
    "downloaded from",
    "sample copy",
    "specimen copy",
    "draft copy",
    "confidential",
    "do not distribute",
    "for review only",
    "watermark",
    "http://",
    "https://",
    "www.",
];

fn normalize_text_key(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_pure_page_number_or_label(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() {
        return false;
    }
    if t.chars()
        .all(|c| c.is_ascii_digit() || ('\u{0966}'..='\u{096F}').contains(&c) || ('\u{0CE6}'..='\u{0CEF}').contains(&c))
    {
        return true;
    }
    let lower = t.to_ascii_lowercase();
    (lower.starts_with("page ") || lower.starts_with("p.")) && lower.chars().any(|c| c.is_ascii_digit())
}

fn matches_known_watermark_phrase(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    KNOWN_WATERMARK_PHRASES.iter().any(|p| lower.contains(p))
}

fn is_diagonal_angle(rotation_deg: f32) -> bool {
    if !rotation_deg.is_finite() {
        return false;
    }
    let a = rotation_deg.abs() % 180.0;
    // Allow horizontal (0° ± 8° or 180° ± 8°) and vertical chart axis labels (90° ± 8°).
    let near_horiz = a <= 8.0 || a >= 172.0;
    let near_vert = (a - 90.0).abs() <= 8.0;
    !near_horiz && !near_vert
}

fn boxes_overlap(a: &RawPdfTextItem, b: &RawPdfTextItem) -> bool {
    let a_bot = a.top_pct + a.height_pct;
    let b_bot = b.top_pct + b.height_pct;
    a.left_pct < b.right_pct && b.left_pct < a.right_pct && a.top_pct < b_bot && b.top_pct < a_bot
}

fn median_body_font(items: &[RawPdfTextItem]) -> f32 {
    let mut sizes: Vec<f32> = items
        .iter()
        .filter(|it| it.font_size_px.is_finite() && it.font_size_px > 2.0 && !is_diagonal_angle(it.rotation_deg))
        .map(|it| it.font_size_px)
        .collect();
    if sizes.is_empty() {
        return 12.0;
    }
    sizes.sort_by(|a, b| a.total_cmp(b));
    sizes[sizes.len() / 2]
}

pub struct TextFilterOutput {
    pub kept: Vec<RawPdfTextItem>,
    pub removed_count: u32,
}

/// Five-signal conservative watermark filter preserving all normal horizontal body text.
pub fn filter_watermark_text_items(
    items: &[RawPdfTextItem],
    repeated_watermarks: &[String],
) -> TextFilterOutput {
    if items.is_empty() {
        return TextFilterOutput {
            kept: Vec::new(),
            removed_count: 0,
        };
    }

    let repeated_set: HashSet<String> = repeated_watermarks
        .iter()
        .map(|s| normalize_text_key(s))
        .filter(|s| !s.is_empty())
        .collect();

    let med_font = median_body_font(items).max(6.0);
    let body_items: Vec<&RawPdfTextItem> = items
        .iter()
        .filter(|it| !is_diagonal_angle(it.rotation_deg) && it.font_size_px <= med_font * 1.35)
        .collect();

    let mut kept = Vec::with_capacity(items.len());
    let mut removed_count = 0u32;

    for it in items {
        let txt = it.raw_text.trim();
        if txt.is_empty() {
            continue;
        }

        let norm = normalize_text_key(txt);
        let diagonal = is_diagonal_angle(it.rotation_deg);
        let opacity = if it.opacity.is_finite() { it.opacity } else { 1.0 };
        let low_opacity = opacity < 0.55;
        let in_interior = it.top_pct > 10.0 && it.top_pct < 90.0;
        let is_margin = !in_interior;

        // Signal 1: Oblique/diagonal rotated overlay (100% precision)
        if diagonal {
            removed_count += 1;
            continue;
        }

        // Signal 3: Translucent low-opacity text
        if low_opacity {
            removed_count += 1;
            continue;
        }

        // Signal 2: Oversized background text overlapping >= 2 normal body items
        if it.font_size_px >= med_font * 2.4 {
            let mut overlap_hits = 0usize;
            for b in &body_items {
                if !std::ptr::eq(*b, it) && boxes_overlap(it, b) {
                    overlap_hits += 1;
                    if overlap_hits >= 2 {
                        break;
                    }
                }
            }
            if overlap_hits >= 2 {
                removed_count += 1;
                continue;
            }
        }

        // Safety guard: keep pure page numbers
        if is_pure_page_number_or_label(txt) {
            kept.push(it.clone());
            continue;
        }

        // Signal 4: Cross-page repeated watermark fingerprint
        if !repeated_set.is_empty()
            && repeated_set.contains(&norm)
            && (in_interior || matches_known_watermark_phrase(txt))
        {
            removed_count += 1;
            continue;
        }

        // Signal 5: Known textbook/exam watermark stamp corroborated by margin/watermark phrase cue
        if matches_known_watermark_phrase(txt)
            && (is_margin || txt.contains("@KTBS") || txt.to_ascii_lowercase().contains("not to be republished"))
        {
            removed_count += 1;
            continue;
        }

        kept.push(it.clone());
    }

    TextFilterOutput {
        kept,
        removed_count,
    }
}

/// Cross-page repeated watermark fingerprint profiler (runs in Rust on sampled page items).
pub fn build_document_watermark_profile(sampled_pages: &[Vec<RawPdfTextItem>]) -> Vec<String> {
    use std::collections::HashMap;

    let num_pages = sampled_pages.len();
    if num_pages < 3 {
        return Vec::new();
    }

    let mut counts: HashMap<String, (String, HashSet<usize>, bool)> = HashMap::new();
    for (p_idx, items) in sampled_pages.iter().enumerate() {
        for it in items {
            let norm = normalize_text_key(&it.raw_text);
            if norm.chars().count() < 3 || is_pure_page_number_or_label(&norm) {
                continue;
            }
            let rot_bucket = (it.rotation_deg / 5.0).round() as i32;
            let grid_key = format!(
                "{}_{}_{}_{norm}",
                (it.left_pct / 2.0).round() as i32,
                (it.top_pct / 2.0).round() as i32,
                rot_bucket
            );
            let interior = it.top_pct > 10.0 && it.top_pct < 90.0;
            let entry = counts
                .entry(grid_key)
                .or_insert_with(|| (norm.clone(), HashSet::new(), interior));
            entry.1.insert(p_idx);
            entry.2 |= interior;
        }
    }

    let threshold = ((num_pages as f32) * 0.6).ceil().max(3.0) as usize;
    let mut found: HashSet<String> = HashSet::new();
    for (norm, pages, interior) in counts.into_values() {
        if pages.len() >= threshold && (interior || matches_known_watermark_phrase(&norm)) {
            found.insert(norm);
        }
    }
    let mut out: Vec<String> = found.into_iter().collect();
    out.sort();
    out
}
