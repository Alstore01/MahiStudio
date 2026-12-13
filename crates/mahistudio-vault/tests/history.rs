use anyhow::Result;
use mahistudio_vault::Vault;
#[test]
fn old_sessions_are_complete_searchable_and_separate_after_reopen() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("history.db");
    let key = [59; 32];
    {
        let v = Vault::open_with_key(&path, &key)?;
        v.append("@studio", "system", "crew", "private config")?;
        v.append("calc", "system", "start", "first request")?;
        for i in 0..300 {
            v.append("calc", "critic", "critique", &format!("defect #{i}"))?;
            if i == 48 {
                v.append("other", "system", "start", "Simultaneous")?;
            }
        }
        v.append("calc", "coder", "candidate", "diff --git old version")?;
        v.append("calc", "system", "decision", "needs_user")?;
        v.append("calc", "system", "start", "repeated request")?;
        v.append("calc", "system", "error", "specific failure")?;
        for i in 0..135 {
            v.append(&format!("task-{i}"), "system", "start", "extra")?;
        }
    }
    let v = Vault::open_with_key(&path, &key)?;
    assert_eq!(v.sessions("", 128, 14)?.len(), 10);
    assert!(v.sessions("private config", 0, 10)?.is_empty());
    let sessions = v.sessions("CALC", 0, 10)?;
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[0].status, "error");
    let old = &sessions[1];
    assert_eq!(old.goal, "first request");
    assert_eq!(old.status, "needs_user");
    assert_eq!(old.count, 303);
    let mut all = v.timeline(old, "", 0, 256)?;
    all.extend(v.timeline(old, "", 256, 256)?);
    assert_eq!(all.len(), 303);
    assert!(all.iter().all(|e| e.task == "calc"));
    assert_eq!(all.last().unwrap().kind, "start");
    assert_eq!(
        v.timeline(old, "CANDIDATE", 0, 2)?[0].body,
        "diff --git old version"
    );
    assert_eq!(v.sessions("defect #0", 0, 10)?[0].first, old.first);
    assert!(v.sessions("' OR 1=1 --", 0, 10)?.is_empty());
    Ok(())
}

#[test]
fn live_view_keeps_target_for_long_tasks_and_archive_filters_by_session() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let v = Vault::open_with_key(&temp.path().join("history.db"), &[73; 32])?;
    v.append("task", "system", "start", "first")?;
    v.append("task", "coder", "candidate", "initial")?;
    v.append("task", "system", "start", "last")?;
    v.append("task", "system", "target", "file data")?;
    v.append("task", "coder", "candidate", "updated")?;
    for _ in 0..115 {
        v.append("task", "system", "fact", "test")?;
    }
    let live = v.war_room("task")?;
    assert!(live.iter().any(|e| e.kind == "target"));
    assert!(live.iter().any(|e| e.body == "last"));
    assert!(!live.iter().any(|e| e.body == "first"));
    let session = &v.sessions("task", 0, 1)?[0];
    assert_eq!(session.target.as_deref(), Some("file data"));
    let patch = v.filtered(session, "", "patch", 0, 16)?;
    assert_eq!(patch.len(), 1);
    assert_eq!(patch[0].body, "updated");
    assert_eq!(v.filtered(session, "test", "checks", 112, 16)?.len(), 3);
    Ok(())
}
