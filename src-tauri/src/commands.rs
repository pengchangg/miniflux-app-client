use miniflux_core::miniflux::{Entry, EntryQuery, EntryStatus, MinifluxClient};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::settings::{self, ReaderSettings};

#[tauri::command]
pub fn ping() -> &'static str {
    "pong"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaderSettingsDto {
    pub base_url: String,
    pub api_key: String,
    #[serde(default)]
    pub allow_invalid_certs: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInfoDto {
    pub base_url: String,
    pub username: String,
    pub version: String,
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

fn normalize_settings(settings: ReaderSettingsDto) -> ReaderSettings {
    ReaderSettings {
        base_url: settings.base_url.trim().trim_end_matches('/').to_string(),
        api_key: settings.api_key.trim().to_string(),
        allow_invalid_certs: settings.allow_invalid_certs,
    }
}

async fn verify_connection(settings: &ReaderSettings) -> Result<ConnectionInfoDto, String> {
    let client = MinifluxClient::new_with_tls_verification(
        &settings.base_url,
        &settings.api_key,
        !settings.allow_invalid_certs,
    )
    .map_err(|error| error.to_string())?;
    let user = client
        .me()
        .await
        .map_err(|error| format!("连接失败: {error}"))?;
    let version = client
        .version()
        .await
        .map(|info| info.version)
        .unwrap_or_else(|_| "unknown".to_string());

    Ok(ConnectionInfoDto {
        base_url: settings.base_url.clone(),
        username: user.username,
        version,
    })
}

fn load_client(app: &AppHandle) -> Result<MinifluxClient, String> {
    let settings = settings::load(app)?;
    if settings.base_url.trim().is_empty() || settings.api_key.trim().is_empty() {
        return Err("尚未配置 Miniflux 服务器地址和 API Key，请先打开“设置”".to_string());
    }
    MinifluxClient::new_with_tls_verification(
        &settings.base_url,
        &settings.api_key,
        !settings.allow_invalid_certs,
    )
    .map_err(|error| error.to_string())
}

fn parse_status(value: Option<&str>) -> Result<Option<EntryStatus>, String> {
    match value {
        Some(value) => EntryStatus::parse(value)
            .map(Some)
            .ok_or_else(|| format!("unsupported entry status: {value}")),
        None => Ok(None),
    }
}

fn entry_to_dto(entry: Entry) -> EntryDto {
    EntryDto {
        id: entry.id,
        feed_id: entry.feed_id,
        feed_title: format!("Feed #{}", entry.feed_id),
        category_id: 0,
        category_title: String::new(),
        title: entry.title,
        url: entry.url,
        content_html: entry.content,
        author: if entry.author.trim().is_empty() {
            None
        } else {
            Some(entry.author)
        },
        published_at: entry.published_at,
        changed_at: entry.changed_at,
        status: entry.status.as_str().to_string(),
        starred: entry.starred,
        reading_time: entry.reading_time,
    }
}

#[tauri::command]
pub async fn get_settings(app: AppHandle) -> Result<ReaderSettingsDto, String> {
    let settings = settings::load(&app)?;
    Ok(ReaderSettingsDto {
        base_url: settings.base_url,
        api_key: settings.api_key,
        allow_invalid_certs: settings.allow_invalid_certs,
    })
}

#[tauri::command]
pub async fn test_connection(settings: ReaderSettingsDto) -> Result<ConnectionInfoDto, String> {
    let normalized = normalize_settings(settings);
    verify_connection(&normalized).await
}

#[tauri::command]
pub async fn save_settings(
    app: AppHandle,
    settings: ReaderSettingsDto,
) -> Result<ConnectionInfoDto, String> {
    let normalized = normalize_settings(settings);
    let info = verify_connection(&normalized).await?;
    settings::save(&app, &normalized)?;
    Ok(info)
}

#[tauri::command]
pub async fn list_entries(
    app: AppHandle,
    query: Option<EntryQueryDto>,
) -> Result<Vec<EntryDto>, String> {
    let stored = settings::load(&app)?;
    if stored.base_url.trim().is_empty() || stored.api_key.trim().is_empty() {
        return Ok(Vec::new());
    }
    let client = MinifluxClient::new_with_tls_verification(
        &stored.base_url,
        &stored.api_key,
        !stored.allow_invalid_certs,
    )
    .map_err(|error| error.to_string())?;
    let query = query.unwrap_or_default();
    let entries_query = EntryQuery {
        status: parse_status(query.status.as_deref())?,
        starred: query.starred,
        feed_id: query.feed_id,
        category_id: query.category_id,
        search: query.search,
        limit: Some(query.limit.unwrap_or(100)),
        offset: query.offset,
        ..EntryQuery::default()
    };
    let response = client
        .entries(&entries_query)
        .await
        .map_err(|error| format!("加载文章失败: {error}"))?;
    Ok(response.entries.into_iter().map(entry_to_dto).collect())
}

#[tauri::command]
pub async fn update_entries(
    app: AppHandle,
    entry_ids: Vec<i64>,
    changes: EntryChangesDto,
) -> Result<(), String> {
    let client = load_client(&app)?;
    let status = parse_status(changes.status.as_deref())?;
    if status.is_none() && changes.starred.is_none() {
        return Err("缺少要更新的状态".to_string());
    }
    client
        .update_entries(&entry_ids, status, changes.starred)
        .await
        .map_err(|error| format!("更新文章状态失败: {error}"))
}

#[tauri::command]
pub async fn sync_now() -> Result<(), String> {
    Ok(())
}
