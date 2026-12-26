use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardFeedSource {
    pub board_code: String,
    pub board_name: String,
    pub board_tier: String, // 'central' | 'state'
    pub state_code: Option<String>,
    #[serde(default)]
    pub state_name: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    pub adapter_type: String, // 'rss_atom' | 'html_selector' | 'custom_teacher_feed'
    pub feed_url: String,
    #[serde(default)]
    pub item_selector: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardNewsPayload {
    pub board_code: String,
    pub board_name: String,
    pub board_tier: String,
    #[serde(default)]
    pub state_code: Option<String>,
    #[serde(default)]
    pub state_name: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    pub title: String,
    pub summary_text: String,
    pub circular_url: String,
    pub content_hash: String,
    pub published_at: String,
    #[serde(default)]
    pub class_tags: Vec<String>,
    #[serde(default)]
    pub is_bookmarked: i32,
}
