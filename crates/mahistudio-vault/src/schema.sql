CREATE TABLE events (
    id INTEGER PRIMARY KEY,
    task TEXT NOT NULL,
    agent TEXT NOT NULL,
    kind TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;
CREATE INDEX events_by_task ON events(task, id DESC);
CREATE VIRTUAL TABLE events_fts USING fts5(body, content='events', content_rowid='id');
PRAGMA user_version = 1;
