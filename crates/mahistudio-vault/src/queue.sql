CREATE TABLE jobs (
    id INTEGER PRIMARY KEY,
    task TEXT NOT NULL,
    request TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'running', 'succeeded', 'failed')),
    detail TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    started_at INTEGER,
    finished_at INTEGER
) STRICT;
CREATE INDEX jobs_waiting ON jobs(id) WHERE status='queued';
CREATE UNIQUE INDEX jobs_active ON jobs(task) WHERE status IN ('queued','running');
PRAGMA user_version = 2;
