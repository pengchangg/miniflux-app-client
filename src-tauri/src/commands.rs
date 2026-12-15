use miniflux_core::miniflux::EntryStatus;
use miniflux_core::outbox::{DesiredState, Outbox};
use serde::{Deserialize, Serialize};

#[tauri::command]
pub fn ping() -> &'static str {
    "pong"
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryDto {
    pub id: i64,
    pub feed_id: i64,
    pub feed_title: String,
    pub category_id: i64,
    pub category_title: String,
    pub title: String,
    pub url: String,
    pub content_html: String,
    pub author: Option<String>,
    pub published_at: Option<String>,
    pub changed_at: Option<String>,
    pub status: String,
    pub starred: bool,
    pub reading_time: i32,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryQueryDto {
    pub status: Option<String>,
    pub starred: Option<bool>,
    pub feed_id: Option<i64>,
    pub category_id: Option<i64>,
    pub search: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryChangesDto {
    pub status: Option<String>,
    pub starred: Option<bool>,
}

/// Returns cached entries from the local SQLite cache.
///
/// The persistence layer is wired in a follow-up step; the baseline keeps the
/// command boundary stable for the frontend.
#[tauri::command]
pub async fn list_entries(query: Option<EntryQueryDto>) -> Result<Vec<EntryDto>, String> {
    let _ = query;
    Ok(Vec::new())
}

/// Persists the user's desired state into the outbox model.
#[tauri::command]
pub async fn update_entries(entry_ids: Vec<i64>, changes: EntryChangesDto) -> Result<(), String> {
    let status = match changes.status.as_deref() {
        Some(value) => Some(
            EntryStatus::parse(value)
                .ok_or_else(|| format!("unsupported entry status: {value}"))?,
        ),
        None => None,
    };
    let desired = DesiredState::new(status, changes.starred);
    let mut outbox = Outbox::new();
    outbox
        .enqueue_many(&entry_ids, desired)
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn sync_now() -> Result<(), String> {
    Ok(())
}
