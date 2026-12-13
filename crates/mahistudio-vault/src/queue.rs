//! Persistent project queue. All writes go through the same SQLCipher connection
//! as the audit trail. There are no request files in the agent's worktree.
use super::{MAX_BODY, MAX_RESULTS, Vault};
use anyhow::{Result, ensure};
use mahistudio_protocol::valid_id;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

/// The request may contain project context. Never display it in status output.
pub struct Job {
    pub id: i64,
    pub task: String,
    pub request: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobStatus {
    pub id: i64,
    pub task: String,
    pub status: String,
    pub detail: String,
}

impl Vault {
    pub fn enqueue(&self, task: &str, request: &str) -> Result<i64> {
        ensure!(valid_id(task), "ID tugas tidak valid");
        ensure!(
            !request.trim().is_empty() && request.len() <= 512 * 1024,
            "Permintaan kosong atau melebihi 512 KiB"
        );
        let inserted = self.db.execute(
            "INSERT INTO jobs(task, request) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
            params![task, request],
        )?;
        ensure!(
            inserted == 1,
            "Tugas ini sudah mengantre atau sedang berjalan"
        );
        Ok(self.db.last_insert_rowid())
    }

    /// Persist ownership before dispatch. A process crash leaves the job running
    /// for manual inspection, avoiding an implicit second run of a partial patch.
    pub fn claim(&self) -> Result<Option<Job>> {
        let tx = self.db.unchecked_transaction()?;
        let job = tx
            .query_row(
                "UPDATE jobs SET status='running', started_at=unixepoch()
             WHERE id=(SELECT id FROM jobs WHERE status='queued' ORDER BY id LIMIT 1)
             RETURNING id, task, request",
                [],
                |row| {
                    Ok(Job {
                        id: row.get(0)?,
                        task: row.get(1)?,
                        request: row.get(2)?,
                    })
                },
            )
            .optional()?;
        tx.commit()?;
        Ok(job)
    }

    pub fn finish(&self, id: i64, success: bool, detail: &str) -> Result<()> {
        ensure!(detail.len() <= MAX_BODY, "Rincian tugas melebihi 256 KiB");
        let status = if success { "succeeded" } else { "failed" };
        let changed = self.db.execute(
            "UPDATE jobs SET status=?2, detail=?3, request='', finished_at=unixepoch()
             WHERE id=?1 AND status='running'",
            params![id, status, detail],
        )?;
        ensure!(changed == 1, "Pekerjaan #{id} tidak sedang berjalan");
        Ok(())
    }

    pub fn jobs(&self, limit: usize) -> Result<Vec<JobStatus>> {
        let mut query = self
            .db
            .prepare("SELECT id, task, status, detail FROM jobs ORDER BY id DESC LIMIT ?1")?;
        let rows = query.query_map([limit.min(MAX_RESULTS) as i64], |row| {
            Ok(JobStatus {
                id: row.get(0)?,
                task: row.get(1)?,
                status: row.get(2)?,
                detail: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

impl Vault {
    pub fn in_queue(&self, task: &str) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM jobs WHERE task=?1 AND status IN ('running','queued'))",
            [task],
            |r| r.get(0),
        )?)
    }
    /// Keep waiting jobs accessible even after a long run of completed tasks.
    pub fn worklist(&self) -> Result<Vec<JobStatus>> {
        let mut query = self.db.prepare(
            "SELECT id,task,status,detail FROM jobs ORDER BY
                CASE status WHEN 'running' THEN 0 WHEN 'queued' THEN 1 ELSE 2 END,
                CASE WHEN status='queued' THEN id ELSE -id END LIMIT 100",
        )?;
        let rows = query.query_map([], |row| {
            Ok(JobStatus {
                id: row.get(0)?,
                task: row.get(1)?,
                status: row.get(2)?,
                detail: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
