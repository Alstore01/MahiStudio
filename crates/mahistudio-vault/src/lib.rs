//! Local encrypted event history and OS-managed per-project credentials.
#![forbid(unsafe_code)]

use std::fs::{self, File, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use keyring::Entry;
use rusqlite::{Connection, DEFAULT_NAME, OpenFlags, Row, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

mod chat;
pub use chat::{ChatContext, ChatHead};
mod history;
mod queue;
mod usage;
pub use history::Session;
pub use queue::{Job, JobStatus};
pub use usage::{Meter, QuotaState, RateWindow};

const SERVICE: &str = "MahiStudio";
const MAX_RESULTS: usize = 256;
const MAX_BODY: usize = 256 * 1024;

/// Events are ordered by monotonically increasing id. Time is Unix seconds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub id: i64,
    pub task: String,
    pub agent: String,
    pub kind: String,
    pub body: String,
    pub created_at: i64,
}

impl Event {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            task: row.get(1)?,
            agent: row.get(2)?,
            kind: row.get(3)?,
            body: row.get(4)?,
            created_at: row.get(5)?,
        })
    }
}

/// One local SQLCipher connection per client. Keys are never stored in the workspace.
pub struct Vault {
    db: Connection,
    path: PathBuf,
    scope: Option<String>,
}

impl Vault {
    /// The canonical project root selects a stable vault outside the agent workspace.
    /// A missing key for an existing database is an error, never a key rotation.
    pub fn open(project: &Path) -> Result<Self> {
        let project = project.canonicalize().context("Cannot locate project")?;
        ensure!(project.is_dir(), "Project must be a directory");
        let scope = hex::encode(Sha256::digest(project.as_os_str().as_encoded_bytes()));
        Self::scoped(Some(&project), scope)
    }

    pub fn global() -> Result<Self> {
        Self::scoped(None, "general".into())
    }

    fn scoped(project: Option<&Path>, scope: String) -> Result<Self> {
        let dir = vault_dir(project, &scope)?;
        let path = dir.join("history.sqlite3");

        // Serialize key generation across parallel CLI and daemon launches.
        let lock = private_file(&dir.join("init.lock"))?;
        lock.lock().context("Cannot lock vault initialization")?;
        let entry = vault_entry(&scope)?;
        let key = match entry.get_secret() {
            Ok(key) => Zeroizing::new(key),
            Err(keyring::Error::NoEntry) => {
                ensure!(
                    !path.try_exists()?,
                    "Vault exists but its OS key is missing. Restore the key before opening it"
                );
                let mut key = Zeroizing::new(vec![0_u8; 32]);
                getrandom::fill(&mut key)?;
                entry.set_secret(&key).context("Cannot store OS key")?;
                key
            }
            Err(_) => bail!("OS keyring unavailable. Unlock the system keyring and try again"),
        };
        let key: &[u8; 32] = key.as_slice().try_into().context("Invalid OS vault key")?;
        let mut vault = Self::open_with_key(&path, key)?;
        vault.scope = Some(scope);
        Ok(vault)
    }

    /// Open a database with an explicit binary key. This constructor never reads
    /// OS credentials and cannot resolve provider secrets. It is not a fallback.
    pub fn open_with_key(path: &Path, key: &[u8; 32]) -> Result<Self> {
        // Set permissions at creation rather than after the first write.
        drop(private_file(path)?);
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW;
        let mut db = Connection::open_with_flags(path, flags)?;
        db.key(DEFAULT_NAME, key, false)?;
        let version: String = db.pragma_query_one(DEFAULT_NAME, "cipher_version")?;
        ensure!(!version.is_empty(), "SQLCipher required");
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch("PRAGMA temp_store=MEMORY; PRAGMA trusted_schema=OFF;")?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .context("Cannot unlock project database")?;
        let schema: i64 = tx.pragma_query_one(DEFAULT_NAME, "user_version")?;
        ensure!(
            (0..=2).contains(&schema),
            "Unsupported vault schema version {schema}"
        );
        if schema == 0 {
            tx.execute_batch(include_str!("schema.sql"))?;
        }
        if schema < 2 {
            tx.execute_batch(include_str!("queue.sql"))?;
        }
        // Settings contain the model catalogue and imported skill text. Keep one
        // encrypted snapshot instead of indexing full copies on every UI change.
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS studio_settings (
            id INTEGER PRIMARY KEY CHECK(id=1), body TEXT NOT NULL
        ) STRICT;",
        )?;
        // Drafts never enter the message log, full-text index or exported transcript.
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS chat_state(
            task TEXT PRIMARY KEY, draft TEXT NOT NULL DEFAULT '',
            archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN(0,1))
        ) STRICT;
        CREATE TABLE IF NOT EXISTS chat_compact(
            task TEXT PRIMARY KEY, through_id INTEGER NOT NULL,
            covered INTEGER NOT NULL, summary TEXT NOT NULL
        ) STRICT;
        CREATE TABLE IF NOT EXISTS chat_agent(task TEXT PRIMARY KEY, session TEXT UNIQUE NOT NULL) STRICT;
        CREATE TABLE IF NOT EXISTS agent_credits(day TEXT NOT NULL,provider TEXT NOT NULL,model TEXT NOT NULL,credits REAL NOT NULL,PRIMARY KEY(day,provider,model)) STRICT;
        CREATE TABLE IF NOT EXISTS account_caps(provider TEXT PRIMARY KEY, cap INTEGER NOT NULL CHECK(cap>0)) STRICT;
        CREATE TABLE IF NOT EXISTS account_rates(provider TEXT NOT NULL, unit TEXT NOT NULL, remaining INTEGER NOT NULL, total INTEGER NOT NULL, updated INTEGER NOT NULL, reset INTEGER, PRIMARY KEY(provider,unit)) STRICT;
        CREATE TABLE IF NOT EXISTS chat_meter(
            day TEXT NOT NULL, provider TEXT NOT NULL, model TEXT NOT NULL, calls INTEGER NOT NULL,
            answered INTEGER NOT NULL DEFAULT 0, measured INTEGER NOT NULL DEFAULT 0,
            tokens INTEGER NOT NULL DEFAULT 0, UNIQUE(day,provider,model)
        ) STRICT;",
        )?;
        tx.commit()?;
        Ok(Self {
            db,
            path: path.to_owned(),
            scope: None,
        })
    }

    pub fn save_preferences(&self, data: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO studio_settings(id,body) VALUES(1,?1)
          ON CONFLICT(id) DO UPDATE SET body=excluded.body",
            [data],
        )?;
        Ok(())
    }

    pub fn preferences(&self) -> Result<Option<String>> {
        use rusqlite::OptionalExtension;
        Ok(self
            .db
            .query_row("SELECT body FROM studio_settings WHERE id=1", [], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Persist a chat event, fact, memory, or audit record atomically with its index.
    pub fn append(&self, task: &str, agent: &str, kind: &str, body: &str) -> Result<i64> {
        for value in [task, agent, kind] {
            ensure!(
                !value.trim().is_empty() && value.len() <= 256,
                "Invalid event metadata"
            );
        }
        ensure!(body.len() <= MAX_BODY, "Event exceeds 256 KiB");
        let tx = self.db.unchecked_transaction()?;
        let id = Self::insert_event(&tx, task, agent, kind, body)?;
        tx.commit()?;
        Ok(id)
    }

    fn insert_event(
        tx: &rusqlite::Transaction<'_>,
        task: &str,
        agent: &str,
        kind: &str,
        body: &str,
    ) -> Result<i64> {
        tx.execute(
            "INSERT INTO events(task, agent, kind, body) VALUES (?1, ?2, ?3, ?4)",
            params![task, agent, kind, body],
        )?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO events_fts(rowid, body) VALUES (?1,?2)",
            params![id, body],
        )?;
        Ok(id)
    }

    pub fn remember(&self, task: &str, agent: &str, summary: &str) -> Result<i64> {
        ensure!(summary.len() <= 4096, "Memory summary exceeds 4 KiB");
        self.append(task, agent, "memory", summary)
    }

    /// Distinct tasks by most recent event. Internal UI preferences use the @ namespace.
    pub fn tasks(&self, limit: usize) -> Result<Vec<String>> {
        let mut stmt = self.db.prepare(
            "SELECT task FROM events WHERE task NOT LIKE '@%'
             GROUP BY task ORDER BY max(id) DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit.min(128) as i64], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Newest first, at most 256 rows.
    pub fn recent(&self, task: &str, limit: usize) -> Result<Vec<Event>> {
        let mut stmt = self.db.prepare(
            "SELECT id, task, agent, kind, body, created_at FROM events
             WHERE task=?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(
            params![task, limit.min(MAX_RESULTS) as i64],
            Event::from_row,
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Treat the query as a literal FTS phrase, never as SQL or an FTS expression.
    pub fn search(&self, task: &str, query: &str, limit: usize) -> Result<Vec<Event>> {
        let query = query.trim();
        ensure!(
            !query.is_empty() && query.len() <= 1024,
            "Invalid search phrase"
        );
        let phrase = format!("\"{}\"", query.replace('"', "\"\""));
        let mut stmt = self.db.prepare(
            "SELECT e.id, e.task, e.agent, e.kind, e.body, e.created_at
             FROM events_fts AS f JOIN events AS e ON e.id=f.rowid
             WHERE e.task=?1 AND events_fts MATCH ?2 ORDER BY e.id DESC LIMIT ?3",
        )?;
        let rows = stmt.query_map(
            params![task, phrase, limit.min(MAX_RESULTS) as i64],
            Event::from_row,
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn secret_entry(&self, name: &str) -> Result<Entry> {
        ensure!(
            !name.trim().is_empty() && name.len() <= 256,
            "Invalid secret reference"
        );
        let scope = self
            .scope
            .as_ref()
            .context("No OS credential scope for explicit key")?;
        let id = hex::encode(Sha256::digest(name));
        Ok(Entry::new(SERVICE, &format!("secret-{scope}-{id}"))?)
    }

    pub fn set_secret(&self, name: &str, value: &str) -> Result<()> {
        ensure!(!value.is_empty(), "Empty secret");
        self.secret_entry(name)?
            .set_secret(value.as_bytes())
            .map_err(|_| anyhow::anyhow!("OS keyring could not save credential"))
    }

    pub fn get_secret(&self, name: &str) -> Result<Zeroizing<String>> {
        let bytes = Zeroizing::new(
            self.secret_entry(name)?
                .get_secret()
                .map_err(|_| anyhow::anyhow!("OS credential missing or inaccessible"))?,
        );
        Ok(Zeroizing::new(std::str::from_utf8(&bytes)?.to_owned()))
    }

    pub fn delete_secret(&self, name: &str) -> Result<()> {
        self.secret_entry(name)?
            .delete_credential()
            .map_err(|_| anyhow::anyhow!("OS credential missing or inaccessible"))
    }
}

fn vault_entry(scope: &str) -> Result<Entry> {
    Ok(Entry::new(SERVICE, &format!("vault-{scope}"))?)
}

fn private_file(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.create_new(true).open(path) {
        Ok(file) => Ok(file),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            ensure!(path.symlink_metadata()?.is_file(), "Invalid vault file");
            Ok(options.create_new(false).open(path)?)
        }
        Err(e) => Err(e.into()),
    }
}

fn vault_dir(project: Option<&Path>, scope: &str) -> Result<PathBuf> {
    let base = dirs::data_local_dir().context("Missing OS local data directory")?;
    fs::create_dir_all(&base)?;
    let mut path = base.canonicalize()?;
    ensure!(
        project.is_none_or(|p| !path.starts_with(p)),
        "Vault must be outside the workspace"
    );
    for part in ["mahistudio", "vaults", scope] {
        path.push(part);
        let builder = fs::DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut private = builder;
            private.mode(0o700);
            private
        };
        if let Err(e) = builder.create(&path) {
            ensure!(
                e.kind() == ErrorKind::AlreadyExists && path.symlink_metadata()?.is_dir(),
                "Unsafe or inaccessible data directory"
            );
        }
        ensure!(
            project.is_none_or(|p| !path.starts_with(p)),
            "Vault must be outside the workspace"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            path.metadata()?.permissions().mode() & 0o077 == 0,
            "Vault directory must be private"
        );
    }
    Ok(path)
}
