//! Turns are short-lived. Only the local verifier can give a patch an approval ticket.
use anyhow::{Context, Result, ensure};
use mahistudio_adapters::{self as adapters, Adapter, Registry};
use mahistudio_harness::{redact, slice, verify};
use mahistudio_protocol::{Budget, MAX_PATCH, Reply, Role, SystemFact, Turn, VERSION, valid_id};
use mahistudio_vault::Vault;
use mahistudio_worktrees::Workspace;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub task: String,
    pub goal: String,
    pub file: PathBuf,
    pub line: usize,
    pub crew: Registry,
    pub allowed: Vec<String>,
}
#[derive(Debug, Serialize)]
pub struct Outcome {
    pub status: String,
    pub agent: String,
    pub round: u16,
    pub budget: Budget,
}
#[derive(Serialize, Deserialize)]
struct Ticket {
    base: String,
    digest: String,
}

fn lock(vault: &Vault, task: &str) -> Result<fs::File> {
    ensure!(
        valid_id(task) && task.as_bytes()[0].is_ascii_alphanumeric(),
        "ID tugas tidak valid"
    );
    let file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(
            vault
                .path()
                .with_extension(format!("{}.lock", hex::encode(Sha256::digest(task)))),
        )?;
    file.try_lock().context("tugas ini masih dijalankan")?;
    Ok(file)
}

pub fn create_project(root: &Path) -> Result<()> {
    // Refuse to initialize over anything the user already has.
    ensure!(
        !root.try_exists()?,
        "pilih nama folder baru untuk proyek contoh"
    );
    fs::create_dir(root)?;
    let repo = git2::Repository::init_opts(
        root,
        git2::RepositoryInitOptions::new().initial_head("main"),
    )?;
    fs::create_dir(root.join("src"))?;
    let mut idx = repo.index()?;
    for (file, body) in [
        (".gitignore", "/target\n/.mahistudio\n.env\n.env.*\n"),
        (
            "Cargo.toml",
            "[package]\nname = \"mahi-lab\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        ),
        (
            "src/lib.rs",
            "pub fn total(a: u32, b: u32) -> u32 {\n    a + b\n}\n\n#[test]\nfn adds_small_numbers() {\n    assert_eq!(total(2, 3), 5);\n}\n",
        ),
    ] {
        fs::File::create_new(root.join(file))?.write_all(body.as_bytes())?;
        idx.add_path(Path::new(file))?;
    }
    idx.write()?;
    let tree = repo.find_tree(idx.write_tree()?)?;
    let author = git2::Signature::now("MahiStudio", "local@localhost")?;
    repo.commit(
        Some("HEAD"),
        &author,
        &author,
        "Proyek latihan MahiStudio",
        &tree,
        &[],
    )?;
    Ok(())
}

struct Room<'a> {
    vault: &'a Vault,
    ws: Workspace,
    req: &'a Request,
    budget: Budget,
    base: String,
}
impl Room<'_> {
    fn record(&self, agent: &str, kind: &str, body: &str) -> Result<()> {
        self.vault.append(&self.req.task, agent, kind, body)?;
        Ok(())
    }
    fn save(&self, agent: &str) -> Result<()> {
        let id = self.ws.snapshot(&self.req.task, agent)?;
        self.record(agent, "checkpoint", &id)
    }
    fn call(&mut self, name: &str, turn: &Turn) -> Result<Reply> {
        Ok(self.batch(&[name], turn)?.pop().context("agen kosong")?.1)
    }
    // Reserve a complete batch before dispatch. Only this thread touches
    // worktrees, the vault or the budget. Join in stable registry order.
    fn batch<'b>(&mut self, names: &[&'b str], turn: &Turn) -> Result<Vec<(&'b str, Reply)>> {
        let conf = &self.req.crew;
        let limit = conf.limits.output;
        let mut budget = self.budget.clone();
        let mut calls = Vec::new();
        for &name in names {
            let agent = &conf.agents[name];
            let provider = &conf.providers[&agent.provider];
            let (system, input) = adapters::messages(agent, turn, provider, self.req.line)?;
            let cost = budget.reserve(name, system.len() + input.len(), limit)?;
            calls.push((
                name,
                cost,
                provider.authorize(self.vault, &self.req.allowed)?,
                system,
                input,
            ));
        }
        for &name in names {
            self.save(name)?;
        }
        for &(name, _, _, ref system, ref input) in &calls {
            let provider = &conf.providers[&conf.agents[name].provider];
            let model = match provider {
                adapters::Provider::Openai { model, .. } => model,
                adapters::Provider::Cli { program, .. } => program,
            };
            self.record(name, "instruction", system)?;
            self.record(name, "context", input)?;
            self.record(
                name,
                "turn",
                &format!(
                    "Ronde {} · {:?} · {} · {model}",
                    turn.round, turn.role, conf.agents[name].provider
                ),
            )?;
        }
        self.budget = budget;
        self.record("system", "usage", &serde_json::to_string(&self.budget)?)?;
        std::thread::scope(|scope| {
            let mut jobs = Vec::new();
            for (name, cost, provider, system, input) in calls {
                let job = std::thread::Builder::new().spawn_scoped(scope, move || {
                    provider.complete(&system, &input, limit, turn.role)
                });
                jobs.push((name, cost, job));
            }
            // Settle every completed call even when another worker fails.
            let mut results = Vec::new();
            for (name, cost, job) in jobs {
                let result = (|| -> Result<_> {
                    let answer = job?
                        .join()
                        .map_err(|_| anyhow::anyhow!("worker {name} berhenti"))??;
                    let reply = self.receive(name, turn, cost, answer)?;
                    Ok((name, reply))
                })();
                results.push(result);
            }
            results.into_iter().collect()
        })
    }
    fn receive(
        &mut self,
        name: &str,
        turn: &Turn,
        cost: u64,
        answer: adapters::Completion,
    ) -> Result<Reply> {
        let meter = self.budget.settle(name, cost, answer.tokens);
        self.record("system", "usage", &serde_json::to_string(&self.budget)?)?;
        self.record(name, "response", &redact(&answer.content))?;
        meter?;
        let reply = answer.reply?;
        let kind = match &reply {
            Reply::Ack { evidence } => {
                ensure!(
                    turn.facts
                        .iter()
                        .any(|f| f.ok && evidence.contains(&f.check)),
                    "ACK harus merujuk nama pemeriksaan yang berhasil"
                );
                "ack"
            }
            Reply::Patch { .. } => "patch",
            Reply::Counter { .. } => "counter",
            Reply::Critique { file, line, .. } => {
                ensure!(
                    !file.starts_with('/')
                        && !file.contains("..")
                        && turn
                            .diff
                            .lines()
                            .any(|s| s.strip_prefix("+++ b/") == Some(file)
                                || s.strip_prefix("--- a/") == Some(file)),
                    "kritik di luar patch {file}:{line}"
                );
                "critique"
            }
        };
        self.record(name, kind, &serde_json::to_string(&reply)?)?;
        Ok(reply)
    }
    fn gate(&self, agent: &str, diff: &str) -> Result<Vec<SystemFact>> {
        let task = &self.req.task;
        ensure!(
            !diff.is_empty() && diff.len() <= MAX_PATCH,
            "delta kosong atau terlalu panjang"
        );
        self.record(agent, "candidate", diff)?;
        self.record(agent, "check", "Pemeriksaan lokal")?;
        let facts = verify(&self.ws.path(task, agent)?)?;
        ensure!(
            self.ws.diff(task, agent)? == diff && self.ws.base(task, agent)? == self.base,
            "berkas berubah selama verifikasi"
        );
        for f in &facts {
            self.record("system", "fact", &serde_json::to_string(f)?)?;
        }
        Ok(facts)
    }
    fn finish(self, agent: &str, round: u16, reviewed: Option<&str>) -> Result<Outcome> {
        let status = if let Some(diff) = reviewed {
            ensure!(
                self.ws.diff(&self.req.task, agent)? == diff,
                "patch berubah sejak tinjauan"
            );
            let t = Ticket {
                base: self.base.clone(),
                digest: hex::encode(Sha256::digest(diff)),
            };
            self.record(agent, "approval", &serde_json::to_string(&t)?)?;
            "awaiting_approval"
        } else {
            "needs_user"
        };
        self.vault.remember(
            &self.req.task,
            agent,
            &format!(
                "Ronde {round}, {status}, {} token tercatat. {}",
                self.budget.spent(),
                redact(&self.req.goal)
            ),
        )?;
        self.record("system", "decision", status)?;
        Ok(Outcome {
            status: status.into(),
            agent: agent.into(),
            round,
            budget: self.budget,
        })
    }
}

pub fn run(root: &Path, vault: &Vault, req: &Request) -> Result<Outcome> {
    let _lock = lock(vault, &req.task)?;
    req.crew.validate()?;
    req.crew.require_distinct()?;
    ensure!(
        !req.goal.trim().is_empty() && req.goal.len() <= 2048,
        "isi tugas 1–2048 byte"
    );
    let events = vault.war_room(&req.task)?;
    let pending = events.iter().find(|e| {
        matches!(
            e.kind.as_str(),
            "decision" | "start" | "accepted" | "error" | "restored"
        )
    });
    ensure!(
        !pending.is_some_and(|e| e.kind == "decision" && e.body == "awaiting_approval"),
        "Masih ada patch menunggu persetujuan. Pilih ID tugas baru."
    );
    vault.append(&req.task, "system", "start", &redact(&req.goal))?;
    vault.append(
        &req.task,
        "system",
        "target",
        &serde_json::to_string(&(&req.file, req.line))?,
    )?;
    vault.append(
        &req.task,
        "system",
        "limits",
        &serde_json::to_string(&req.crew.limits)?,
    )?;
    let result = debate(root, vault, req);
    if let Err(e) = &result {
        let _ = vault.append(&req.task, "system", "error", &redact(&e.to_string()));
    }
    result
}

fn debate(root: &Path, vault: &Vault, req: &Request) -> Result<Outcome> {
    let task = &req.task;
    let coder = req
        .crew
        .members(Role::Implementer)
        .next()
        .context("implementer tidak ditemukan")?;
    let ws = Workspace::open(root)?;
    let path = ws.create(task, coder)?;
    let base = ws.base(task, coder)?;
    let context = slice(&path, &req.file, req.line)?;
    for name in req.crew.agents.keys() {
        ws.create(task, name)?;
        ensure!(
            ws.base(task, name)? == base && ws.diff(task, name)?.is_empty(),
            "worktree {name} punya perubahan atau basis berbeda. Gunakan ID tugas baru"
        );
    }
    let mut room = Room {
        ws,
        req,
        vault,
        base,
        budget: Budget::new(req.crew.limits.tokens),
    };
    room.record("system", "base", &room.base)?;
    let mut turn = Turn {
        v: VERSION,
        round: 0,
        role: Role::Implementer,
        goal: req.goal.clone(),
        context,
        diff: String::new(),
        facts: vec![],
        feedback: String::new(),
    };
    let mut review_counter = false;
    for round in 1..=req.crew.limits.rounds {
        turn.round = round;
        if !review_counter {
            turn.role = Role::Implementer;
            if matches!(
                &req.crew.providers[&req.crew.agents[coder].provider],
                adapters::Provider::Openai {
                    line_edit: true,
                    ..
                }
            ) {
                turn.context = slice(&path, &req.file, req.line)?;
            }
            let Reply::Patch { claim, diff } = room.call(coder, &turn)? else {
                anyhow::bail!("agen wajib memberi patch")
            };
            ensure!(
                room.ws.diff(task, coder)? == turn.diff,
                "patch berubah saat agen bekerja"
            );
            if let Err(err) = room.ws.apply(task, coder, &diff) {
                turn.feedback = format!(
                    "Git rejected patch. Use exact Git context. {}",
                    redact(&err.to_string())
                );
                room.record("system", "invalid_patch", &turn.feedback)?;
                continue;
            }
            turn.feedback = claim;
            turn.diff = room.ws.diff(task, coder)?;
        }
        review_counter = false;
        turn.facts = room.gate(coder, &turn.diff)?;
        if turn.facts.iter().any(|f| !f.ok) {
            turn.feedback =
                "Fix the failed local checks first. Patch current files incrementally.".into();
            continue;
        }
        // A review must describe the actual verified file. A deleted target
        // may have no remaining AST slice, in which case rely on the delta.
        turn.context = slice(&path, &req.file, req.line).unwrap_or_default();
        turn.role = Role::Reviewer;
        let reviewers: Vec<_> = req.crew.members(Role::Reviewer).collect();
        let mut objections = Vec::new();
        for batch in reviewers.chunks(req.crew.limits.review_workers) {
            objections.extend(
                room.batch(batch, &turn)?
                    .into_iter()
                    .filter(|(_, r)| !matches!(r, Reply::Ack { .. })),
            );
            if !objections.is_empty() {
                break;
            }
        }
        if objections.is_empty() {
            return room.finish(coder, round, Some(&turn.diff));
        }
        // Never apply competing alternatives to the same base. Forward all
        // objections to the coder, with compact claims for conflicting diffs.
        if objections.len() > 1 {
            let feedback = objections
                .into_iter()
                .map(|(name, reply)| match reply {
                    Reply::Counter { claim, .. } => {
                        serde_json::json!({"agent":name,"counter":claim})
                    }
                    _ => serde_json::json!({"agent":name,"review":reply}),
                })
                .collect::<Vec<_>>();
            turn.feedback = serde_json::to_string(&feedback)?;
        } else if let Some((reviewer, reply)) = objections.pop() {
            match reply {
                Reply::Counter { claim, diff } => {
                    // Test the alternative on the reviewer's fork. Do not silently
                    // change the already reviewed candidate, even on the final round.
                    let before = room.ws.snapshot(task, reviewer)?;
                    ensure!(
                        room.ws.diff(task, reviewer)?.is_empty(),
                        "worktree reviewer berubah"
                    );
                    let mut mine = String::new();
                    let trial = (|| -> Result<_> {
                        room.ws.apply(task, reviewer, &turn.diff)?;
                        mine = turn.diff.clone();
                        room.ws.apply(task, reviewer, &diff)?;
                        let alt = room.ws.diff(task, reviewer)?;
                        mine = alt.clone();
                        let facts = room.gate(reviewer, &alt)?;
                        Ok((alt, facts))
                    })();
                    ensure!(
                        room.ws.diff(task, reviewer)? == mine
                            && room.ws.base(task, reviewer)? == room.base,
                        "worktree {reviewer} berubah. Periksa sebelum memulihkan {before}"
                    );
                    room.ws.restore(task, reviewer, &before)?;
                    let (alt, facts) = trial?;
                    if facts.iter().all(|f| f.ok) && round < req.crew.limits.rounds {
                        room.save(coder)?;
                        ensure!(
                            room.ws.diff(task, coder)? == turn.diff,
                            "berkas coder berubah"
                        );
                        room.ws.apply(task, coder, &diff)?;
                        ensure!(room.ws.diff(task, coder)? == alt, "hasil counter berbeda");
                        turn.diff = alt;
                        review_counter = true;
                    }
                    turn.feedback = format!(
                        "Counter from {reviewer}: {claim}. Checks: {}",
                        serde_json::to_string(&facts)?
                    );
                }
                critique @ Reply::Critique { .. } => {
                    turn.feedback = serde_json::to_string(&critique)?
                }
                _ => anyhow::bail!("respons reviewer tidak valid"),
            }
        }
        if round == req.crew.limits.rounds
            && let Some(arbiter) = req.crew.members(Role::Arbiter).next()
        {
            turn.role = Role::Arbiter;
            if matches!(room.call(arbiter, &turn)?, Reply::Ack { .. }) {
                return room.finish(coder, round, Some(&turn.diff));
            }
        }
    }
    room.finish(coder, turn.round, None)
}

pub fn approve(root: &Path, vault: &Vault, task: &str) -> Result<String> {
    approve_seen(root, vault, task, None)
}

pub fn approve_seen(
    root: &Path,
    vault: &Vault,
    task: &str,
    seen: Option<(&str, &str)>,
) -> Result<String> {
    let _lock = lock(vault, task)?;
    let events = vault.war_room(task)?;
    let latest = events
        .iter()
        .find(|e| {
            matches!(
                e.kind.as_str(),
                "decision" | "start" | "accepted" | "error" | "restored"
            )
        })
        .context("tidak ada hasil tinjauan")?;
    ensure!(
        latest.kind == "decision" && latest.body == "awaiting_approval",
        "belum ada persetujuan tertunda"
    );
    let record = events
        .iter()
        .find(|e| e.kind == "approval" && e.id < latest.id)
        .context("tiket tidak ditemukan")?;
    let ticket: Ticket = serde_json::from_str(&record.body)?;
    let ws = Workspace::open(root)?;
    let diff = ws.diff(task, &record.agent)?;
    if let Some((agent, shown)) = seen {
        ensure!(
            agent == record.agent && shown == diff,
            "Isi telah berubah. Periksa kembali diff."
        );
    }
    ensure!(
        ticket.base == ws.base(task, &record.agent)?
            && hex::encode(Sha256::digest(&diff)) == ticket.digest,
        "patch atau HEAD berbeda dari yang ditinjau"
    );
    let commit = ws.accept_at(task, &record.agent, &ticket.base, &diff)?;
    vault.append(task, &record.agent, "accepted", &commit)?;
    Ok(commit)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn project_never_overwrites_existing_files() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("lab");
        create_project(&p)?;
        Workspace::open(&p)?;
        assert!(create_project(&p).is_err());
        Ok(())
    }
}
