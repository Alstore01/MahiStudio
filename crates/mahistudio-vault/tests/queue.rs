use std::fs;
use std::sync::Barrier;
use std::thread;

use anyhow::Result;
use mahistudio_vault::Vault;
use rusqlite::{Connection, DEFAULT_NAME};
use tempfile::tempdir;

#[test]
fn upgrades_v1_with_history_and_keeps_request_encrypted() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("local.db");
    let key = [73; 32];
    let old = Connection::open(&path)?;
    old.key(DEFAULT_NAME, key, false)?;
    old.execute_batch(include_str!("../src/schema.sql"))?;
    old.execute_batch("INSERT INTO events(task,agent,kind,body) VALUES('job','coder','memory','before migration')")?;
    drop(old);
    let vault = Vault::open_with_key(&path, &key)?;
    assert_eq!(vault.recent("job", 1)?[0].body, "before migration");
    let request = r#"{"goal":"confidential project description"}"#;
    let id = vault.enqueue("job", request)?;
    assert!(
        !fs::read(&path)?
            .windows(request.len())
            .any(|chunk| chunk == request.as_bytes())
    );
    assert!(vault.enqueue("job", request).is_err());
    assert!(vault.enqueue("../bad", request).is_err());
    assert!(vault.finish(id, true, "too early").is_err());
    assert_eq!(vault.jobs(1)?[0].status, "queued");
    let job = vault.claim()?.unwrap();
    assert_eq!(job.request, request);
    assert_eq!(job.id, id);
    assert!(vault.enqueue("job", request).is_err());
    vault.finish(id, true, "reviewed")?;
    assert!(vault.finish(id, false, "too late").is_err());
    let status = &vault.jobs(1)?[0];
    assert_eq!(status.status, "succeeded");
    assert_eq!(status.detail, "reviewed");
    assert_eq!(status.task, "job");
    Ok(())
}

#[test]
fn competing_daemons_only_dispatch_once_and_do_not_retry_on_reopen() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("jobs.db");
    let key = [15; 32];
    let a = Vault::open_with_key(&path, &key)?;
    let b = Vault::open_with_key(&path, &key)?;
    let first = a.enqueue("t1", "first")?;
    let barrier = Barrier::new(2);
    let worker = |vault: Vault| -> Result<Option<i64>> {
        barrier.wait();
        Ok(vault.claim()?.map(|job| job.id))
    };
    let (x, y) = thread::scope(|s| {
        let left = s.spawn(|| worker(a));
        let right = s.spawn(|| worker(b));
        (left.join().unwrap(), right.join().unwrap())
    });
    let claimed: Vec<_> = [x?, y?].into_iter().flatten().collect();
    assert_eq!(claimed, [first]);

    let reopened = Vault::open_with_key(&path, &key)?;
    assert!(reopened.claim()?.is_none());
    assert_eq!(reopened.jobs(1)?[0].status, "running");
    let second = reopened.enqueue("t2", "second")?;
    let third = reopened.enqueue("t3", "third")?;
    assert_eq!(reopened.claim()?.unwrap().id, second);
    reopened.finish(second, false, "cannot complete")?;
    assert_eq!(reopened.jobs(2)?[1].status, "failed");
    assert_eq!(reopened.claim()?.unwrap().id, third);
    assert!(reopened.claim()?.is_none());
    Ok(())
}

#[test]
fn desktop_queue_stays_in_dispatch_order_after_restart() -> Result<()> {
    let d = tempdir()?;
    let path = d.path().join("db");
    let key = [53; 32];
    let vault = Vault::open_with_key(&path, &key)?;
    vault.enqueue("first", "task A")?;
    vault.enqueue("second", "task B")?;
    drop(vault);
    let v = Vault::open_with_key(&path, &key)?;
    assert_eq!(v.worklist()?[0].task, "first");
    let running = v.claim()?.unwrap();
    assert!(v.in_queue("first")?);
    v.finish(running.id, true, "awaiting_approval")?;
    assert!(!v.in_queue("first")?);
    assert_eq!(v.worklist()?[0].task, "second");
    Ok(())
}
