//! Chat uses a separate namespace from Git tasks and settings.
use super::{Event, Vault};
use anyhow::{Result, ensure};
use rusqlite::{OptionalExtension, params};

#[derive(Clone, Debug)]
pub struct ChatHead {
    pub id: String,
    pub title: String,
    pub pinned: bool,
    pub archived: bool,
    pub has_draft: bool,
    pub date: String,
}
#[derive(Default, Clone, Debug)]
pub struct ChatContext {
    pub through: i64,
    pub covered: usize,
    pub summary: String,
    pub bytes: usize,
    pub pending: usize,
}
impl Vault {
    /// Summary checkpoints do not alter the original transcript or search results.
    pub fn context_state(&self, id: &str) -> Result<ChatContext> {
        ensure!(id.starts_with("@chat-"), "Bukan ID chat");
        let mut state = self
            .db
            .query_row(
                "SELECT through_id,covered,summary FROM chat_compact WHERE task=?1",
                [id],
                |r| {
                    Ok(ChatContext {
                        through: r.get(0)?,
                        covered: r.get::<_, i64>(1)? as usize,
                        summary: r.get(2)?,
                        ..Default::default()
                    })
                },
            )
            .optional()?
            .unwrap_or_default();
        let (count,bytes):(i64,i64)=self.db.query_row("SELECT count(*),coalesce(sum(length(CAST(body AS BLOB))),0) FROM events WHERE task=?1 AND id>?2 AND kind IN ('user','assistant','plan')",
        params![id,state.through],|r|Ok((r.get(0)?,r.get(1)?)))?;
        state.pending = usize::try_from(count)?;
        state.bytes = usize::try_from(bytes)? + state.summary.len();
        Ok(state)
    }
    pub fn context_page(&self, id: &str, after: i64, through: i64) -> Result<Vec<Event>> {
        ensure!(id.starts_with("@chat-"), "Bukan ID chat");
        let mut stmt=self.db.prepare("SELECT id,task,agent,kind,body,created_at FROM events WHERE task=?1 AND id>?2 AND id<=?3 AND kind IN ('user','assistant','plan') ORDER BY id LIMIT 32")?;
        Ok(stmt
            .query_map(params![id, after, through], Event::from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?)
    }
    pub fn save_context(
        &self,
        id: &str,
        through: i64,
        covered: usize,
        summary: &str,
    ) -> Result<()> {
        ensure!(
            id.starts_with("@chat-")
                && !summary.is_empty()
                && summary.len() <= 16384
                && covered > 0,
            "Ringkasan tidak valid"
        );
        let n=self.db.execute("INSERT INTO chat_compact(task,through_id,covered,summary)
            SELECT task,id,?3,?4 FROM events WHERE task=?1 AND id=?2 AND kind IN ('user','assistant','plan')
            ON CONFLICT(task) DO UPDATE SET through_id=excluded.through_id,covered=excluded.covered,summary=excluded.summary
            WHERE excluded.through_id>=chat_compact.through_id",params![id,through,i64::try_from(covered)?,summary])?;
        ensure!(n == 1, "Konteks sudah berubah. Muat ulang percakapan.");
        Ok(())
    }
    pub fn clear_context(&self, id: &str) -> Result<()> {
        ensure!(id.starts_with("@chat-"), "Bukan ID chat");
        self.db
            .execute("DELETE FROM chat_compact WHERE task=?1", [id])?;
        Ok(())
    }

    pub fn new_chat_id() -> Result<String> {
        let mut random = [0u8; 16];
        getrandom::fill(&mut random)?;
        Ok(format!("@chat-{}", hex::encode(random)))
    }
    pub fn chats(&self, query: &str, offset: usize) -> Result<Vec<ChatHead>> {
        self.chat_page(query, offset, false)
    }
    pub fn chat_page(&self, query: &str, offset: usize, archived: bool) -> Result<Vec<ChatHead>> {
        self.heads(query, offset, Some(archived), None)
    }
    pub fn chat_head(&self, id: &str) -> Result<Option<ChatHead>> {
        ensure!(id.starts_with("@chat-"), "Bukan ID chat");
        Ok(self.heads("", 0, None, Some(id))?.pop())
    }
    fn heads(
        &self,
        query: &str,
        offset: usize,
        archived: Option<bool>,
        id: Option<&str>,
    ) -> Result<Vec<ChatHead>> {
        ensure!(query.len() <= 1024, "Pencarian terlalu panjang");
        let mut stmt=self.db.prepare(
            "WITH heads AS (
               SELECT task,min(id) first,max(id) last FROM events
               WHERE task GLOB '@chat-*' AND (?4 IS NULL OR task=?4)
               GROUP BY task
             )
             SELECT h.task, coalesce((SELECT body FROM events WHERE task=h.task AND kind='rename' ORDER BY id DESC LIMIT 1),
                substr(b.body,1,90)) title,
                coalesce((SELECT body FROM events WHERE task=h.task AND kind='pin' ORDER BY id DESC LIMIT 1),'0') pinned,
                strftime('%d/%m',e.created_at,'unixepoch','localtime'),
                coalesce(s.archived,0),coalesce(s.draft<>'',0)
             FROM heads h JOIN events b ON h.first=b.id JOIN events e ON h.last=e.id LEFT JOIN chat_state s ON s.task=h.task
             WHERE (?3 IS NULL OR coalesce(s.archived,0)=?3) AND
                (?1='' OR EXISTS (SELECT 1 FROM events x WHERE x.task=h.task AND x.kind<>'pin' AND instr(lower(x.body),lower(?1))>0))
             ORDER BY pinned DESC,h.last DESC LIMIT 31 OFFSET ?2")?;
        Ok(stmt
            .query_map(
                params![query.trim(), i64::try_from(offset)?, archived, id],
                |r| {
                    Ok(ChatHead {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        pinned: r.get::<_, String>(2)? == "1",
                        date: r.get(3)?,
                        archived: r.get(4)?,
                        has_draft: r.get(5)?,
                    })
                },
            )?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn archive_chat(&self, id: &str, on: bool) -> Result<()> {
        ensure!(self.chat_head(id)?.is_some(), "Chat tidak ditemukan");
        self.db.execute(
            "INSERT INTO chat_state(task,archived) VALUES(?1,?2)
                ON CONFLICT(task) DO UPDATE SET archived=excluded.archived",
            params![id, on],
        )?;
        Ok(())
    }
    /// The empty key is the unsent New chat composer in this space.
    pub fn save_chat_draft(&self, id: &str, text: &str) -> Result<()> {
        ensure!(id.is_empty() || id.starts_with("@chat-"), "Bukan ID chat");
        ensure!(
            text.len() <= super::MAX_BODY,
            "Draf terlalu panjang untuk disimpan. Batas 256 KiB."
        );
        self.db.execute(
            "INSERT INTO chat_state(task,draft) VALUES(?1,?2)
                ON CONFLICT(task) DO UPDATE SET draft=excluded.draft",
            params![id, text],
        )?;
        Ok(())
    }
    pub fn chat_draft(&self, id: &str) -> Result<String> {
        ensure!(id.is_empty() || id.starts_with("@chat-"), "Bukan ID chat");
        Ok(self
            .db
            .query_row("SELECT draft FROM chat_state WHERE task=?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .unwrap_or_default())
    }
    /// Commit the prompt, clear its draft, and bring an archived chat back in one transaction.
    pub fn submit_chat(&self, id: &str, previous: &str, body: &str) -> Result<()> {
        ensure!(
            id.starts_with("@chat-") && (previous.is_empty() || previous == id),
            "Bukan ID chat"
        );
        ensure!(
            !body.trim().is_empty() && body.len() <= super::MAX_BODY,
            "Pesan tidak valid."
        );
        let tx = self.db.unchecked_transaction()?;
        Self::insert_event(&tx, id, "user", "user", body)?;
        tx.execute("UPDATE chat_state SET draft='' WHERE task=?1", [previous])?;
        tx.execute("UPDATE chat_state SET archived=0 WHERE task=?1", [id])?;
        tx.commit()?;
        Ok(())
    }
    /// Page by conversation turns, independently of how many models reviewed each draft.
    pub fn chat_turns(&self, id: &str) -> Result<Vec<Event>> {
        ensure!(id.starts_with("@chat-"), "Bukan ID chat");
        let mut stmt=self.db.prepare("SELECT id,task,agent,kind,body,created_at FROM events WHERE task=?1 AND kind IN ('user','assistant','plan') ORDER BY id DESC LIMIT 128")?;
        let mut rows = stmt
            .query_map([id], Event::from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.reverse();
        Ok(rows)
    }
    /// Fixed high-water mark so an export cannot grow while new answers arrive.
    pub fn chat_export_page(&self, id: &str, after: i64, end: i64) -> Result<Vec<Event>> {
        ensure!(id.starts_with("@chat-"), "Bukan ID chat");
        let mut stmt=self.db.prepare("SELECT id,task,agent,kind,body,created_at FROM events WHERE task=?1 AND id>?2 AND id<=?3 AND kind NOT IN ('rename','pin') ORDER BY id LIMIT 64")?;
        Ok(stmt
            .query_map(params![id, after, end], Event::from_row)?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn chat_messages(&self, id: &str, before: i64, limit: usize) -> Result<Vec<Event>> {
        self.find_messages(id, "", before, limit)
    }
    pub fn find_messages(
        &self,
        id: &str,
        query: &str,
        before: i64,
        limit: usize,
    ) -> Result<Vec<Event>> {
        ensure!(id.starts_with("@chat-"), "Bukan ID chat");
        ensure!(query.len() <= 1024, "Pencarian terlalu panjang");
        let mut stmt=self.db.prepare("SELECT id,task,agent,kind,body,created_at FROM events WHERE task=?1 AND id<?2 AND kind NOT IN ('rename','pin') AND (?4='' OR instr(lower(body),lower(?4))>0) ORDER BY id DESC LIMIT ?3")?;
        let mut rows = stmt
            .query_map(
                params![id, before, limit.min(128) as i64, query.trim()],
                Event::from_row,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.reverse();
        Ok(rows)
    }
}
#[test]
fn chats_are_paged_scoped_and_reopen() -> Result<()> {
    let d = tempfile::tempdir()?;
    let path = d.path().join("test");
    let id = Vault::new_chat_id()?;
    {
        let v = Vault::open_with_key(&path, &[9; 32])?;
        v.append("code", "coder", "start", "test")?;
        v.append(&id, "user", "user", "pertanyaan unik")?;
        for i in 0..150 {
            v.append(&id, "model", "assistant", &i.to_string())?;
        }
        v.append(&id, "user", "rename", "Rencana")?;
        v.append(&id, "user", "pin", "1")?;
        for _ in 0..33 {
            v.append(&Vault::new_chat_id()?, "user", "user", "lain")?;
        }
    }
    let v = Vault::open_with_key(&path, &[9; 32])?;
    assert_eq!(v.chats("unik", 0)?[0].title, "Rencana");
    assert_eq!(v.chats("", 0)?[0].id, id);
    assert_eq!(v.chats("", 30)?.len(), 4);
    let page = v.chat_messages(&id, i64::MAX, 100)?;
    assert_eq!(v.chat_messages(&id, page[0].id, 100)?.len(), 51);
    assert_eq!(v.tasks(20)?, ["code"]);
    for _ in 0..165 {
        v.append(&id, "critic", "review", "test")?;
    }
    assert_eq!(v.chat_turns(&id)?.last().unwrap().body, "149");
    assert!(
        Vault::open_with_key(&d.path().join("other"), &[7; 32])?
            .chats("", 0)?
            .is_empty()
    );
    Ok(())
}

#[test]
fn draft_archive_and_submit_are_independent_of_history() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("chat.db");
    let open = || Vault::open_with_key(&file, &[21; 32]);
    let v = open()?;
    let id = Vault::new_chat_id()?;
    v.save_chat_draft("", "belum dikirim")?;
    assert!(v.chats("", 0)?.is_empty());
    assert!(v.submit_chat(&id, "", "").is_err());
    assert_eq!(v.chat_draft("")?, "belum dikirim");
    v.submit_chat(&id, "", "pesan awal")?;
    assert!(v.chat_draft("")?.is_empty());
    v.append(&id, "user", "pin", "1")?;
    v.save_chat_draft(&id, "lanjut nanti")?;
    v.save_chat_draft("", "pesan baru")?;
    v.archive_chat(&id, true)?;
    drop(v);
    let v = open()?;
    assert!(v.chats("", 0)?.is_empty());
    let a = v.chat_page("AWAL", 0, true)?;
    assert!(a[0].archived && a[0].has_draft && a[0].pinned);
    assert_eq!(v.chat_messages(&id, i64::MAX, 20)?.len(), 1);
    assert!(v.chat_page("nanti", 0, true)?.is_empty());
    v.archive_chat(&id, false)?;
    assert_eq!(v.chat_draft(&id)?, "lanjut nanti");
    v.archive_chat(&id, true)?;
    v.submit_chat(&id, &id, "kembali")?;
    assert!(!v.chats("", 0)?[0].has_draft);
    assert_eq!(v.chat_draft("")?, "pesan baru");
    assert_eq!(v.chat_turns(&id)?.len(), 2);
    assert!(!std::fs::read(file)?.windows(10).any(|x| x == b"pesan baru"));
    Ok(())
}
#[test]
fn current_head_survives_paging_and_renaming() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let v = Vault::open_with_key(&dir.path().join("history"), &[22; 32])?;
    let id = Vault::new_chat_id()?;
    v.submit_chat(&id, "", "first")?;
    v.append(&id, "user", "rename", "Judul terkini")?;
    for i in 0..63 {
        v.submit_chat(&Vault::new_chat_id()?, "", &format!("chat {i}"))?;
    }
    assert!(v.chats("", 0)?.iter().all(|h| h.id != id));
    assert_eq!(v.chat_head(&id)?.unwrap().title, "Judul terkini");
    assert_eq!(v.chats("terkini", 0)?[0].id, id);
    assert!(v.chat_head("@chat-missing")?.is_none());
    assert!(v.save_chat_draft("@studio", "bad").is_err());
    assert!(v.archive_chat("@chat-missing", true).is_err());
    Ok(())
}

impl Vault {
    /// Fork only what the user can see through the selected message. Do not
    /// inherit private drafts, controls, pin status or the source summary.
    pub fn fork_chat(&self, source: &str, through: i64) -> Result<String> {
        let head = self
            .chat_head(source)?
            .ok_or_else(|| anyhow::anyhow!("Chat asal tidak tersedia."))?;
        let target = Self::new_chat_id()?;
        let tx = self.db.unchecked_transaction()?;
        let mut after = 0;
        while after < through {
            let page = self.chat_export_page(source, after, through)?;
            ensure!(!page.is_empty(), "Pesan tidak ditemukan di chat asal.");
            for m in page {
                Self::insert_event(&tx, &target, &m.agent, &m.kind, &m.body)?;
                after = m.id;
            }
        }
        ensure!(
            after == through && after > 0,
            "Pilih pesan untuk membuat cabang."
        );
        Self::insert_event(
            &tx,
            &target,
            "user",
            "rename",
            &format!(
                "Cabang · {}",
                head.title.chars().take(60).collect::<String>()
            ),
        )?;
        tx.commit()?;
        Ok(target)
    }
}
#[test]
fn branch_is_independent_and_stops_at_selected_event() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let v = Vault::open_with_key(&dir.path().join("db"), &[4; 32])?;
    let id = Vault::new_chat_id()?;
    v.submit_chat(&id, "", "mulai")?;
    for _ in 0..70 {
        v.append(&id, "maker", "assistant", "draft")?;
    }
    let end = v.append(&id, "lead", "plan", "Sampai sini")?;
    v.append(&id, "other", "review", "Rahasia lanjutan")?;
    v.save_chat_draft(&id, "Draf lama")?;
    v.archive_chat(&id, true)?;
    let fork = v.fork_chat(&id, end)?;
    assert_eq!(v.chat_messages(&fork, i64::MAX, 100)?.len(), 72);
    assert_eq!(v.chat_draft(&fork)?, "");
    assert!(!v.chat_head(&fork)?.unwrap().archived);
    assert!(v.find_messages(&fork, "lanjutan", i64::MAX, 20)?.is_empty());
    assert!(v.fork_chat(&id, end + 500).is_err());
    assert_eq!(v.chats("", 0)?.len(), 1);
    Ok(())
}
