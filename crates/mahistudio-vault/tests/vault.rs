use anyhow::Result;
use mahistudio_vault::Vault;
use rusqlite::Connection;
use std::fs;
use tempfile::tempdir;

#[test]
fn task_history_orders_distinct_ids_and_excludes_ui_settings() -> Result<()> {
    let dir = tempdir()?;
    let vault = Vault::open_with_key(&dir.path().join("history.db"), &[12; 32])?;
    for task in ["one", "two", "three", "one", "@ui", "@crew"] {
        vault.append(task, "system", "memory", "event")?;
    }
    assert_eq!(vault.tasks(100)?, ["one", "three", "two"]);
    assert_eq!(vault.tasks(2)?, ["one", "three"]);
    assert!(vault.tasks(0)?.is_empty());
    for i in 0..130 {
        vault.append(&format!("extra-{i}"), "system", "memory", "event")?;
    }
    assert_eq!(vault.tasks(usize::MAX)?.len(), 128);
    Ok(())
}

#[test]
fn encrypted_history_survives_reopen_and_rejects_plaintext_and_wrong_key() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("test.db");
    let key = [0x31; 32];
    let text = "unique project evidence 171847291";
    let first = Vault::open_with_key(&path, &key)?;
    first.append("build", "reviewer", "audit", text)?;
    drop(first);
    let bytes = fs::read(&path)?;
    assert!(!bytes.starts_with(b"SQLite format 3"));
    assert!(!bytes.windows(text.len()).any(|w| w == text.as_bytes()));
    assert!(
        Connection::open(&path)?
            .execute_batch("SELECT * FROM events")
            .is_err()
    );
    assert!(Vault::open_with_key(&path, &[0x35; 32]).is_err());
    assert_eq!(fs::read(&path)?, bytes);
    let second = Vault::open_with_key(&path, &key)?;
    assert_eq!(second.recent("build", 1)?[0].body, text);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o077, 0);
    }
    Ok(())
}

#[test]
fn encrypted_fts_scopes_by_task_and_quotes_operators() -> Result<()> {
    let dir = tempdir()?;
    let vault = Vault::open_with_key(&dir.path().join("events.db"), &[0; 32])?;
    let memo_id = vault.remember("task-1", "critic", "parser rusak pada input kosong")?;
    vault.append("task-2", "coder", "audit", "perbaiki parser rusak")?;
    vault.append("task-1", "coder", "fact", "tes lulus")?;
    let hits = vault.search("task-1", "parser rusak", 8)?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, memo_id);
    assert_eq!(hits[0].kind, "memory");
    assert_eq!(hits[0].agent, "critic");
    assert!(vault.search("task-1", r#"parser" OR "tes"#, 8)?.is_empty());
    assert_eq!(vault.recent("task-1", 1)?[0].body, "tes lulus");
    assert_eq!(vault.recent("task-1", 10)?.len(), 2);
    assert!(vault.recent("task-1", 0)?.is_empty());
    assert!(
        vault
            .remember("task-1", "coder", &"a".repeat(4097))
            .is_err()
    );
    assert!(vault.get_secret("unused").is_err());
    Ok(())
}

#[test]
fn concurrent_clients_observe_same_encrypted_log() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("events.db");
    let key = [42; 32];
    let sender = Vault::open_with_key(&path, &key)?;
    let reviewer = Vault::open_with_key(&path, &key)?;
    sender.append("gate", "coder", "proposal", "check parser")?;
    assert_eq!(reviewer.recent("gate", 1)?[0].body, "check parser");
    reviewer.append("gate", "reviewer", "ack", "verified by test")?;
    assert_eq!(sender.search("gate", "verified", 1)?[0].agent, "reviewer");
    Ok(())
}

#[cfg(unix)]
#[test]
fn refuses_symlink_database() -> Result<()> {
    let dir = tempdir()?;
    let target = dir.path().join("target");
    let link = dir.path().join("vault.db");
    fs::write(&target, b"unchanged")?;
    std::os::unix::fs::symlink(&target, &link)?;
    assert!(Vault::open_with_key(&link, &[9; 32]).is_err());
    assert_eq!(fs::read(&target)?, b"unchanged");
    Ok(())
}
