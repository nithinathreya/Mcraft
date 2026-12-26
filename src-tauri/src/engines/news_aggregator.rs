use crate::domain::news::{BoardFeedSource, BoardNewsPayload};
use crate::error::AppError;
use crate::security::crypto::sha256_hex;
use crate::security::sanitize::strip_html_to_text;
use chrono::Utc;
use scraper::{Html, Selector};
use std::sync::OnceLock;

static HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

fn shared_client() -> Result<&'static reqwest::Client, AppError> {
    let res = HTTP_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(12))
            .pool_max_idle_per_host(6)
            .user_agent("MCraft-LMS/0.1 (Indian Teacher Desktop Suite)")
            .build()
            .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
    });
    res.as_ref().map_err(|e| AppError::Network(e.clone()))
}

/// Fetch and sanitize circulars from a Central or State education board feed.
pub async fn fetch_board_source(source: &BoardFeedSource) -> Result<Vec<BoardNewsPayload>, AppError> {
    let client = shared_client()?;

    let resp = client
        .get(&source.feed_url)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Failed to fetch {}: {e}", source.board_code)))?;

    let body = resp
        .text()
        .await
        .map_err(|e| AppError::Network(e.to_string()))?;

    if source.adapter_type == "rss_atom" {
        return parse_rss_atom(source, body.as_bytes());
    }

    Ok(parse_html_circulars(source, &body))
}

fn parse_rss_atom(
    source: &BoardFeedSource,
    bytes: &[u8],
) -> Result<Vec<BoardNewsPayload>, AppError> {
    let feed = feed_rs::parser::parse(bytes)
        .map_err(|e| AppError::Network(format!("RSS parse error for {}: {e}", source.board_code)))?;

    let mut out = Vec::new();
    for entry in feed.entries.into_iter().take(25) {
        let title = strip_html_to_text(
            entry
                .title
                .as_ref()
                .map(|t| t.content.as_str())
                .unwrap_or("Board Circular"),
        );
        let summary_raw = entry
            .summary
            .as_ref()
            .map(|s| s.content.as_str())
            .unwrap_or("");
        let summary_text = strip_html_to_text(summary_raw);
        let circular_url = entry
            .links
            .first()
            .map(|l| l.href.clone())
            .unwrap_or_else(|| source.feed_url.clone());
        let published_at = entry
            .published
            .or(entry.updated)
            .map(|d| d.to_rfc3339())
            .unwrap_or_else(|| Utc::now().to_rfc3339());

        let content_hash = sha256_hex(
            format!("{}{}{}", source.board_code, title, circular_url).as_bytes(),
        );
        out.push(BoardNewsPayload {
            board_code: source.board_code.clone(),
            board_name: source.board_name.clone(),
            board_tier: source.board_tier.clone(),
            state_code: source.state_code.clone(),
            state_name: source.state_name.clone(),
            region: source.region.clone(),
            title,
            summary_text,
            circular_url,
            content_hash,
            published_at,
            class_tags: vec![],
            is_bookmarked: 0,
        });
    }
    Ok(out)
}

pub fn parse_html_circulars(source: &BoardFeedSource, html_raw: &str) -> Vec<BoardNewsPayload> {
    let safe_html = crate::security::sanitize::sanitize_html_to_safe(html_raw);
    let doc = Html::parse_document(&safe_html);
    let sel_str = source.item_selector.as_deref().unwrap_or("a");
    let selector = Selector::parse(sel_str)
        .or_else(|_| Selector::parse("a"))
        .ok();
    let Some(selector) = selector else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let now = Utc::now().to_rfc3339();
    for el in doc.select(&selector).take(30) {
        let raw_title: String = el.text().collect::<Vec<_>>().join(" ");
        let title = strip_html_to_text(&raw_title).trim().to_string();
        if title.len() < 8 {
            continue;
        }
        let href = el.value().attr("href").unwrap_or(&source.feed_url);
        let circular_url = if href.starts_with("http") {
            href.to_string()
        } else {
            url::Url::parse(&source.feed_url)
                .and_then(|base| base.join(href))
                .map(|u| u.to_string())
                .unwrap_or_else(|_| source.feed_url.clone())
        };

        let content_hash = sha256_hex(
            format!("{}{}{}", source.board_code, title, circular_url).as_bytes(),
        );
        out.push(BoardNewsPayload {
            board_code: source.board_code.clone(),
            board_name: source.board_name.clone(),
            board_tier: source.board_tier.clone(),
            state_code: source.state_code.clone(),
            state_name: source.state_name.clone(),
            region: source.region.clone(),
            title,
            summary_text: format!("Official circular from {}", source.board_name),
            circular_url,
            content_hash,
            published_at: now.clone(),
            class_tags: vec![],
            is_bookmarked: 0,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitizer_strips_script_tags_in_circulars() {
        let source = BoardFeedSource {
            board_code: "CBSE_ACAD".into(),
            board_name: "CBSE Academics".into(),
            board_tier: "central".into(),
            state_code: None,
            state_name: Some("Central (All India)".into()),
            region: Some("Central".into()),
            adapter_type: "html_selector".into(),
            feed_url: "https://cbseacademic.nic.in/circulars.html".into(),
            item_selector: Some("a".into()),
        };
        let malicious_html = r#"<html><body><a href="/cir/1.pdf">CBSE Sample Paper 2026 <script>alert('xss')</script>Released</a></body></html>"#;
        let items = parse_html_circulars(&source, malicious_html);
        assert_eq!(items.len(), 1);
        assert!(!items[0].title.contains("<script>"));
        assert!(!items[0].title.contains("alert"));
    }
}
