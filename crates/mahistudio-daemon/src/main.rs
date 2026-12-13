//! Single-project worker. Its only inbox is the encrypted local queue.
#![forbid(unsafe_code)]

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use clap::Parser;
use mahistudio_adapters::{Provider, check_origin};
use mahistudio_harness::{clip, redact};
use mahistudio_orchestrator::{self as orchestrator, Request};
use mahistudio_vault::{Job, Vault};

#[derive(Parser)]
#[command(
    name = "mahistudiod",
    version,
    about = "Jalankan antrean lokal MahiStudio"
)]
struct Args {
    /// Direktori utama repositori Git.
    #[arg(long)]
    project: PathBuf,

    /// Ambil maksimal satu pekerjaan, lalu keluar.
    #[arg(long)]
    once: bool,
}

static STOP: AtomicBool = AtomicBool::new(false);

fn main() -> Result<()> {
    let args = Args::parse();
    let root = args
        .project
        .canonicalize()
        .context("Proyek tidak ditemukan")?;
    let vault = Vault::open(&root)?;
    let worker = thread::current();
    ctrlc::set_handler(move || {
        // Let the current turn finish. Abrupt termination must not cause a replay.
        STOP.store(true, Ordering::Relaxed);
        worker.unpark();
    })?;
    while !STOP.load(Ordering::Relaxed) {
        let result = process_one(&root, &vault)?;
        if let Some((id, success)) = result {
            let status = if success { "selesai" } else { "gagal" };
            eprintln!("Pekerjaan #{id} {status}");
            ensure!(!args.once || success, "Periksa rincian di antrean lokal");
        }
        if args.once {
            break;
        }
        if result.is_none() {
            thread::park_timeout(Duration::from_secs(1));
        }
    }
    Ok(())
}

fn local_request(job: &Job) -> Result<Request> {
    let request: Request = serde_json::from_str(&job.request)
        .map_err(|_| anyhow::anyhow!("Format permintaan antrean tidak valid"))?;
    ensure!(
        job.task == request.task,
        "ID permintaan tidak sesuai antrean"
    );
    ensure!(
        request.allowed.is_empty(),
        "Daemon tidak menerima izin jaringan eksternal"
    );
    for provider in request.crew.providers.values() {
        if let Provider::Openai { endpoint, .. } = provider {
            check_origin(endpoint, &[]).context("Daemon hanya mendukung endpoint loopback")?;
        }
    }
    Ok(request)
}

fn execute(root: &Path, vault: &Vault, job: &Job) -> Result<String> {
    let request = local_request(job)?;
    let outcome = orchestrator::run(root, vault, &request)?;
    Ok(serde_json::to_string(&outcome)?)
}

fn process_one(root: &Path, vault: &Vault) -> Result<Option<(i64, bool)>> {
    let Some(job) = vault.claim()? else {
        return Ok(None);
    };
    // A malformed request fails only its job. A database error stops the worker.
    let (success, detail) = match execute(root, vault, &job) {
        Ok(summary) => (true, summary),
        Err(error) => {
            let text = redact(&error.to_string());
            let safe: String = clip(&text, 2048)
                .chars()
                .filter(|c| !c.is_control())
                .collect();
            (false, safe)
        }
    };
    vault.finish(job.id, success, &detail)?;
    Ok(Some((job.id, success)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mahistudio_adapters::{PRESET, Registry};
    use serde_json::json;

    #[test]
    fn only_local_matching_requests_are_eligible() -> Result<()> {
        let mut request = json!({
            "task":"fix", "goal":"test", "file":"src/lib.rs", "line":1,
            "crew": Registry::parse(PRESET)?, "allowed":[]
        });
        let mut job = Job {
            id: 1,
            task: "fix".into(),
            request: request.to_string(),
        };
        assert!(local_request(&job).is_ok());
        job.task = "other".into();
        assert!(local_request(&job).is_err());
        job.task = "fix".into();
        request["allowed"] = json!(["example.com"]);
        job.request = request.to_string();
        assert!(local_request(&job).is_err());
        request["allowed"] = json!([]);
        request["crew"]["providers"]["local"]["endpoint"] = json!("https://example.com/test");
        job.request = request.to_string();
        assert!(local_request(&job).is_err());
        Ok(())
    }

    #[test]
    fn invalid_requests_fail_once_without_leaking_input() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let vault = Vault::open_with_key(&dir.path().join("state.db"), &[72; 32])?;
        let id = vault.enqueue("fix", r#"{"internal":"private contents"}"#)?;
        assert_eq!(process_one(dir.path(), &vault)?, Some((id, false)));
        assert!(process_one(dir.path(), &vault)?.is_none());
        let status = &vault.jobs(1)?[0];
        assert_eq!(status.status, "failed");
        assert!(!status.detail.contains("private contents"));
        Ok(())
    }

    #[test]
    fn local_job_reaches_project_preflight_before_any_provider_call() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("project");
        orchestrator::create_project(&root)?;
        let vault = Vault::open_with_key(&dir.path().join("state.db"), &[36; 32])?;
        let request = Request {
            task: "inspect".into(),
            goal: "Periksa tugas".into(),
            file: "src/lib.rs".into(),
            line: usize::MAX,
            crew: Registry::parse(PRESET)?,
            allowed: Vec::new(),
        };
        let id = vault.enqueue(&request.task, &serde_json::to_string(&request)?)?;
        assert_eq!(process_one(&root, &vault)?, Some((id, false)));
        assert!(
            root.join(".mahistudio/worktrees/inspect/coder/src/lib.rs")
                .is_file()
        );
        let events = vault.recent("inspect", 8)?;
        assert!(events.iter().any(|e| e.kind == "error"));
        assert!(!events.iter().any(|e| e.kind == "usage" || e.kind == "turn"));
        Ok(())
    }
}
