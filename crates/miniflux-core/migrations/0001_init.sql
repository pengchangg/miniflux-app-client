CREATE TABLE IF NOT EXISTS categories (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    hide_globally INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS feeds (
    id INTEGER PRIMARY KEY,
    category_id INTEGER NOT NULL DEFAULT 0,
    title TEXT NOT NULL,
    site_url TEXT NOT NULL DEFAULT '',
    feed_url TEXT NOT NULL DEFAULT '',
    hide_globally INTEGER NOT NULL DEFAULT 0,
    icon_mime_type TEXT,
    icon_data_base64 TEXT,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS entries (
    id INTEGER PRIMARY KEY,
    feed_id INTEGER NOT NULL,
    title TEXT NOT NULL,
    url TEXT NOT NULL,
    content_html TEXT NOT NULL DEFAULT '',
    author TEXT,
    published_at TEXT,
    changed_at TEXT,
    status TEXT NOT NULL DEFAULT 'unread' CHECK (status IN ('read', 'unread')),
    starred INTEGER NOT NULL DEFAULT 0,
    reading_time INTEGER NOT NULL DEFAULT 0,
    local_hidden INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_entries_status_published
    ON entries (status, published_at DESC);
CREATE INDEX IF NOT EXISTS idx_entries_feed_published
    ON entries (feed_id, published_at DESC);
CREATE INDEX IF NOT EXISTS idx_entries_starred_published
    ON entries (starred, published_at DESC);

CREATE VIRTUAL TABLE IF NOT EXISTS entries_fts USING fts5(
    title,
    content_html,
    content='entries',
    content_rowid='id',
    tokenize='trigram'
);

CREATE TRIGGER IF NOT EXISTS entries_ai AFTER INSERT ON entries BEGIN
    INSERT INTO entries_fts(rowid, title, content_html)
    VALUES (new.id, new.title, new.content_html);
END;

CREATE TRIGGER IF NOT EXISTS entries_ad AFTER DELETE ON entries BEGIN
    INSERT INTO entries_fts(entries_fts, rowid, title, content_html)
    VALUES ('delete', old.id, old.title, old.content_html);
END;

CREATE TRIGGER IF NOT EXISTS entries_au AFTER UPDATE ON entries BEGIN
    INSERT INTO entries_fts(entries_fts, rowid, title, content_html)
    VALUES ('delete', old.id, old.title, old.content_html);
    INSERT INTO entries_fts(rowid, title, content_html)
    VALUES (new.id, new.title, new.content_html);
END;

CREATE TABLE IF NOT EXISTS sync_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS outbox (
    entry_id INTEGER PRIMARY KEY,
    desired_status TEXT CHECK (desired_status IN ('read', 'unread')),
    desired_starred INTEGER CHECK (desired_starred IN (0, 1)),
    attempts INTEGER NOT NULL DEFAULT 0,
    next_retry_at INTEGER,
    last_error TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
