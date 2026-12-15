use std::str::FromStr;
use std::time::Duration;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};

use crate::error::Result;
use crate::miniflux::{Entry, EntryStatus};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct EntryRecord {
    pub id: i64,
    pub feed_id: i64,
    pub title: String,
    pub url: String,
    pub content_html: String,
    pub author: Option<String>,
    pub published_at: Option<String>,
    pub changed_at: Option<String>,
    pub status: String,
    pub starred: bool,
    pub reading_time: i64,
    pub local_hidden: bool,
}

pub async fn connect(database_url: &str) -> Result<SqlitePool> {
    let options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .busy_timeout(Duration::from_secs(5))
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;
    Ok(pool)
}

pub async fn migrate(pool: &SqlitePool) -> Result<()> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}

pub async fn upsert_entry(pool: &SqlitePool, entry: &Entry) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO entries (
            id, feed_id, title, url, content_html, author,
            published_at, changed_at, status, starred, reading_time
        )
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(id) DO UPDATE SET
            feed_id = excluded.feed_id,
            title = excluded.title,
            url = excluded.url,
            content_html = excluded.content_html,
            author = excluded.author,
            published_at = excluded.published_at,
            changed_at = excluded.changed_at,
            status = excluded.status,
            starred = excluded.starred,
            reading_time = excluded.reading_time,
            updated_at = CURRENT_TIMESTAMP
        "#,
    )
    .bind(entry.id)
    .bind(entry.feed_id)
    .bind(&entry.title)
    .bind(&entry.url)
    .bind(&entry.content)
    .bind(if entry.author.is_empty() {
        None
    } else {
        Some(entry.author.as_str())
    })
    .bind(&entry.published_at)
    .bind(&entry.changed_at)
    .bind(entry.status.as_str())
    .bind(entry.starred)
    .bind(entry.reading_time)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_entries(pool: &SqlitePool) -> Result<Vec<EntryRecord>> {
    let records = sqlx::query_as::<_, EntryRecord>(
        r#"
        SELECT id, feed_id, title, url, content_html, author,
               published_at, changed_at, status, starred, reading_time, local_hidden
        FROM entries
        WHERE local_hidden = 0
        ORDER BY published_at DESC, id DESC
        "#,
    )
    .fetch_all(pool)
    .await?;
    Ok(records)
}

pub async fn set_entry_status(
    pool: &SqlitePool,
    entry_id: i64,
    status: EntryStatus,
) -> Result<bool> {
    let result = sqlx::query("UPDATE entries SET status = ? WHERE id = ?")
        .bind(status.as_str())
        .bind(entry_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn search_entries(pool: &SqlitePool, query: &str) -> Result<Vec<EntryRecord>> {
    let records = sqlx::query_as::<_, EntryRecord>(
        r#"
        SELECT e.id, e.feed_id, e.title, e.url, e.content_html, e.author,
               e.published_at, e.changed_at, e.status, e.starred, e.reading_time, e.local_hidden
        FROM entries e
        JOIN entries_fts ON entries_fts.rowid = e.id
        WHERE entries_fts MATCH ? AND e.local_hidden = 0
        ORDER BY e.published_at DESC, e.id DESC
        "#,
    )
    .bind(query)
    .fetch_all(pool)
    .await?;
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry() -> Entry {
        Entry {
            id: 42,
            feed_id: 7,
            status: EntryStatus::Unread,
            title: "Tauri 2 desktop reader".into(),
            url: "https://example.org/42".into(),
            content: "<p>Miniflux SQLite offline cache</p>".into(),
            author: "Alice".into(),
            published_at: Some("2026-12-01T08:00:00Z".into()),
            changed_at: Some("2026-12-01T08:00:00Z".into()),
            starred: false,
            reading_time: 4,
        }
    }

    #[tokio::test]
    async fn migrates_inserts_updates_and_searches_entries() {
        let temp = tempfile::tempdir().unwrap();
        let db_path = temp.path().join("reader.db");
        let url = format!("sqlite://{}", db_path.display());
        let pool = connect(&url).await.unwrap();
        migrate(&pool).await.unwrap();

        let mut entry = sample_entry();
        upsert_entry(&pool, &entry).await.unwrap();
        let rows = list_entries(&pool).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, 42);
        assert_eq!(rows[0].status, "unread");
        assert!(!rows[0].starred);

        assert!(set_entry_status(&pool, 42, EntryStatus::Read)
            .await
            .unwrap());
        let rows = list_entries(&pool).await.unwrap();
        assert_eq!(rows[0].status, "read");

        let matches = search_entries(&pool, "Miniflux").await.unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].id, 42);

        entry.title = "Updated title".into();
        upsert_entry(&pool, &entry).await.unwrap();
        let matches = search_entries(&pool, "Updated").await.unwrap();
        assert_eq!(matches.len(), 1);

        pool.close().await;
    }

    #[tokio::test]
    async fn delete_removes_entry_from_fts_index() {
        let temp = tempfile::tempdir().unwrap();
        let db_path = temp.path().join("reader.db");
        let url = format!("sqlite://{}", db_path.display());
        let pool = connect(&url).await.unwrap();
        migrate(&pool).await.unwrap();
        upsert_entry(&pool, &sample_entry()).await.unwrap();
        sqlx::query("DELETE FROM entries WHERE id = ?")
            .bind(42)
            .execute(&pool)
            .await
            .unwrap();
        assert!(search_entries(&pool, "Miniflux").await.unwrap().is_empty());
        pool.close().await;
    }
}
