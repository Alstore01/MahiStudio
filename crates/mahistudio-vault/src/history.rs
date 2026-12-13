//! Historical views are immutable ranges of events. Legacy projects work
//! without a migration, including tasks created before the first run.
use super::{Event, MAX_RESULTS, Vault};
use anyhow::{Result, ensure};
use rusqlite::params;

#[derive(Debug, Clone)]
pub struct Session {
    pub task: String,
    pub first: i64,
    pub last: i64,
    pub count: i64,
    pub time: String,
    pub goal: String,
    pub status: String,
    pub target: Option<String>,
}

impl Vault {
    /// Range boundaries include events between runs but never events belonging
    /// to a different task. Only load the page of session summaries requested.
    pub fn sessions(&self, query: &str, offset: usize, limit: usize) -> Result<Vec<Session>> {
        ensure!(query.len() <= 1024, "Pencarian terlalu panjang");
        let mut stmt = self.db.prepare(
            "WITH starts AS (
                SELECT task, min(id) AS first FROM events WHERE task NOT LIKE '@%' GROUP BY task
                UNION SELECT task, id FROM events WHERE kind='start' AND task NOT LIKE '@%'
            ), ranges AS (
                SELECT task, first, lead(first,1,9223372036854775807)
                    OVER(PARTITION BY task ORDER BY first) AS stop FROM starts
            ), page AS (
                SELECT r.task, r.first, max(e.id) AS last, count(*) AS total
                FROM ranges r JOIN events e ON e.task=r.task AND e.id>=r.first AND e.id<r.stop
                GROUP BY r.task,r.first,r.stop
                HAVING ?1='' OR instr(lower(r.task),lower(?1)) OR EXISTS (
                    SELECT 1 FROM events x WHERE x.task=r.task AND x.id>=r.first AND x.id<r.stop
                    AND (instr(lower(x.agent),lower(?1)) OR instr(lower(x.kind),lower(?1))
                    OR instr(lower(x.body),lower(?1))))
                ORDER BY last DESC LIMIT ?2 OFFSET ?3
            )
            SELECT p.task,p.first,p.last,p.total,datetime(b.created_at,'unixepoch','localtime'),
                CASE WHEN b.kind='start' THEN b.body ELSE '' END,
                coalesce((SELECT CASE WHEN kind='decision' THEN body ELSE kind END FROM events
                    WHERE task=p.task AND id BETWEEN p.first AND p.last
                    AND kind IN ('decision','accepted','restored','error')
                    ORDER BY id DESC LIMIT 1),CASE WHEN b.kind='manual' THEN 'manual' ELSE 'start' END),
                (SELECT body FROM events WHERE task=p.task AND id BETWEEN p.first AND p.last AND kind='target' LIMIT 1)
            FROM page p JOIN events b ON b.id=p.first ORDER BY p.last DESC",
        )?;
        let rows = stmt.query_map(
            params![query.trim(), limit.min(MAX_RESULTS) as i64, offset as i64],
            |r| {
                Ok(Session {
                    task: r.get(0)?,
                    first: r.get(1)?,
                    last: r.get(2)?,
                    count: r.get(3)?,
                    time: r.get(4)?,
                    goal: r.get(5)?,
                    status: r.get(6)?,
                    target: r.get(7)?,
                })
            },
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn timeline(
        &self,
        session: &Session,
        filter: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<Event>> {
        self.filtered(session, filter, "all", offset, limit)
    }
    pub fn filtered(
        &self,
        session: &Session,
        filter: &str,
        group: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<Event>> {
        ensure!(filter.len() <= 1024, "Pencarian terlalu panjang");
        let mut stmt=self.db.prepare(
            "SELECT id,task,agent,kind,body,created_at FROM events
            WHERE task=?1 AND id BETWEEN ?2 AND ?3 AND
            (?4='' OR instr(lower(kind),lower(?4)) OR instr(lower(agent),lower(?4)) OR instr(lower(body),lower(?4)))
            AND (?7='all'
                OR (?7='patch' AND kind IN ('candidate','patch','counter','invalid_patch'))
                OR (?7='review' AND kind IN ('ack','critique','decision','accepted','counter'))
                OR (?7='checks' AND kind IN ('manual','fact','error'))
                OR (?7='messages' AND kind IN ('instruction','context','response','turn','start')))
            ORDER BY id DESC LIMIT ?5 OFFSET ?6")?;
        let rows = stmt.query_map(
            params![
                session.task,
                session.first,
                session.last,
                filter.trim(),
                limit.min(MAX_RESULTS) as i64,
                offset as i64,
                group
            ],
            Event::from_row,
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

impl Vault {
    /// Keep the current goal and target accessible even when a long debate
    /// has scrolled off the live view. The archive retains every event.
    pub fn war_room(&self, task: &str) -> Result<Vec<Event>> {
        let mut stmt=self.db.prepare(
            "WITH run AS (SELECT coalesce(max(id),0) AS first FROM events WHERE task=?1 AND kind='start'),
                visible AS (SELECT id FROM events WHERE task=?1 AND id>=(SELECT first FROM run)
                AND kind NOT IN ('context','instruction','response','limits','base','candidate')
                ORDER BY id DESC LIMIT 100)
            SELECT id,task,agent,kind,body,created_at FROM events WHERE task=?1 AND id>=(SELECT first FROM run)
            AND (id IN visible OR kind IN ('start','target','decision','approval','accepted','restored','error'))
            ORDER BY id DESC")?;
        let rows = stmt.query_map([task], Event::from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
