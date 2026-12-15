use std::time::Duration;

use reqwest::Url;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryStatus {
    Read,
    Unread,
}

impl EntryStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Unread => "unread",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "read" => Some(Self::Read),
            "unread" => Some(Self::Unread),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: i64,
    pub feed_id: i64,
    pub status: EntryStatus,
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub changed_at: Option<String>,
    #[serde(default)]
    pub starred: bool,
    #[serde(default)]
    pub reading_time: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EntriesResponse {
    pub total: i64,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct User {
    pub id: i64,
    #[serde(default)]
    pub username: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VersionInfo {
    pub version: String,
    #[serde(default)]
    pub commit: Option<String>,
    #[serde(default)]
    pub build_date: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct EntryQuery {
    pub status: Option<EntryStatus>,
    pub starred: Option<bool>,
    pub feed_id: Option<i64>,
    pub category_id: Option<i64>,
    pub search: Option<String>,
    pub changed_after: Option<i64>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
    pub order: Option<String>,
    pub direction: Option<String>,
}

#[derive(Debug, Serialize)]
struct UpdateEntriesRequest<'a> {
    entry_ids: &'a [i64],
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<EntryStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    starred: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct MinifluxClient {
    base_url: String,
    token: String,
    http: reqwest::Client,
}

impl MinifluxClient {
    pub fn new(base_url: impl AsRef<str>, token: impl Into<String>) -> Result<Self> {
        Self::new_with_tls_verification(base_url, token, true)
    }

    /// Creates a client; when `verify_tls` is false, invalid/self-signed server
    /// certificates are accepted. Intended only for explicit homelab/self-hosted
    /// Miniflux setups.
    pub fn new_with_tls_verification(
        base_url: impl AsRef<str>,
        token: impl Into<String>,
        verify_tls: bool,
    ) -> Result<Self> {
        let base_url = base_url.as_ref().trim().trim_end_matches('/').to_string();
        let token = token.into();

        if base_url.is_empty() {
            return Err(CoreError::Config("Miniflux base URL is empty".into()));
        }
        if !base_url.starts_with("http://") && !base_url.starts_with("https://") {
            return Err(CoreError::Config(format!(
                "Miniflux base URL must start with http:// or https://: {base_url}"
            )));
        }
        if token.trim().is_empty() {
            return Err(CoreError::Config("Miniflux API token is empty".into()));
        }

        let mut builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("MinifluxReader/0.1");
        if !verify_tls {
            builder = builder.danger_accept_invalid_certs(true);
        }
        let http = builder.build()?;

        Ok(Self {
            base_url,
            token,
            http,
        })
    }

    fn build_url(&self, path: &str, query: &[(&str, String)]) -> Result<Url> {
        let mut url = Url::parse(&format!("{}{}", self.base_url, path))
            .map_err(|error| CoreError::Config(format!("invalid Miniflux URL: {error}")))?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
    }

    async fn ensure_success(response: reqwest::Response) -> Result<reqwest::Response> {
        if response.status().is_success() {
            return Ok(response);
        }
        let status = response.status().as_u16();
        let message = response.text().await.unwrap_or_default();
        Err(CoreError::Api { status, message })
    }

    async fn get_json<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T> {
        let url = self.build_url(path, query)?;
        let response = self
            .http
            .get(url)
            .header("X-Auth-Token", &self.token)
            .send()
            .await?;
        let response = Self::ensure_success(response).await?;
        Ok(response.json::<T>().await?)
    }

    pub async fn me(&self) -> Result<User> {
        self.get_json("/v1/me", &[]).await
    }

    pub async fn version(&self) -> Result<VersionInfo> {
        self.get_json("/v1/version", &[]).await
    }

    pub async fn entries(&self, query: &EntryQuery) -> Result<EntriesResponse> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(status) = query.status {
            params.push(("status", status.as_str().to_string()));
        }
        if let Some(starred) = query.starred {
            params.push(("starred", starred.to_string()));
        }
        if let Some(feed_id) = query.feed_id {
            params.push(("feed_id", feed_id.to_string()));
        }
        if let Some(category_id) = query.category_id {
            params.push(("category_id", category_id.to_string()));
        }
        if let Some(search) = &query.search {
            params.push(("search", search.clone()));
        }
        if let Some(changed_after) = query.changed_after {
            params.push(("changed_after", changed_after.to_string()));
        }
        if let Some(limit) = query.limit {
            params.push(("limit", limit.to_string()));
        }
        if let Some(offset) = query.offset {
            params.push(("offset", offset.to_string()));
        }
        if let Some(order) = &query.order {
            params.push(("order", order.clone()));
        }
        if let Some(direction) = &query.direction {
            params.push(("direction", direction.clone()));
        }

        self.get_json("/v1/entries", &params).await
    }

    /// Sets desired state for one or more entries.
    ///
    /// Uses the idempotent batch endpoint instead of the bookmark toggle endpoint so
    /// outbox retries cannot flip a value back to its previous state.
    pub async fn update_entries(
        &self,
        entry_ids: &[i64],
        status: Option<EntryStatus>,
        starred: Option<bool>,
    ) -> Result<()> {
        if entry_ids.is_empty() {
            return Err(CoreError::Validation(
                "update_entries requires at least one entry id".into(),
            ));
        }
        if status.is_none() && starred.is_none() {
            return Err(CoreError::Validation(
                "update_entries requires status or starred".into(),
            ));
        }

        let url = self.build_url("/v1/entries", &[])?;
        let body = UpdateEntriesRequest {
            entry_ids,
            status,
            starred,
        };
        let response = self
            .http
            .put(url)
            .header("X-Auth-Token", &self.token)
            .json(&body)
            .send()
            .await?;
        Self::ensure_success(response).await?;
        Ok(())
    }

    pub async fn mark_all_read_by_ids(&self, entry_ids: &[i64]) -> Result<()> {
        self.update_entries(entry_ids, Some(EntryStatus::Read), None)
            .await
    }
}
