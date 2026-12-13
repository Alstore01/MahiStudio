//! Drive the real adapters, worktrees, verification gate and SQLCipher vault.
//! Only the model's HTTP endpoint is supplied by the test.
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use git2::{Oid, Repository, Signature};
use mahistudio_adapters::Registry;
use mahistudio_orchestrator::{Outcome, Request, approve, run};
use mahistudio_protocol::{Role, SystemFact, Turn};
use mahistudio_vault::Vault;
use mahistudio_worktrees::Workspace;
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};

const TASK: &str = "subtraction";
const FILE: &str = "src/lib.rs";
const ORIGINAL: &str = "pub fn subtract(a: i32, b: i32) -> i32 {
    a + b
}

#[test]
fn subtraction() {
    assert_eq!(subtract(5, 2), 3);
}
";

fn patch(expression: &str) -> Value {
    change("patch", "a + b", expression)
}

fn change(op: &str, old: &str, new: &str) -> Value {
    let diff = format!(
        "diff --git a/src/lib.rs b/src/lib.rs
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,3 +1,3 @@
 pub fn subtract(a: i32, b: i32) -> i32 {{
-    {old}
+    {new}
 }}
"
    );
    json!({"op":op, "claim":"Correct the arithmetic operator", "diff":diff})
}

fn ack(evidence: &str) -> Value {
    json!({"op":"ack", "evidence":evidence})
}

// The test server accepts one JSON body per connection on an ephemeral IPv4
// loopback address. An unexpected provider call fails the test immediately.
fn exchange(mut socket: TcpStream, reply: &Value) -> Result<Turn> {
    socket.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(&mut socket);
    let mut lines = reader.by_ref().lines();
    let start = lines.next().context("empty HTTP request")??;
    ensure!(
        start.starts_with("POST /v1/chat/completions "),
        "wrong endpoint"
    );
    let mut length = None;
    for line in lines {
        let line = line?;
        if line.is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(':')
            && key.eq_ignore_ascii_case("content-length")
        {
            length = Some(value.trim().parse::<usize>()?);
        }
    }
    let length = length.context("missing request length")?;
    ensure!(length <= 128 * 1024, "oversized turn");
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes)?;
    let body: Value = serde_json::from_slice(&bytes)?;
    let turn: Turn = serde_json::from_str(
        body["messages"][1]["content"]
            .as_str()
            .context("missing turn")?,
    )?;
    ensure!(
        (if turn.role == Role::Implementer {
            body["model"] == "arithmetic"
        } else {
            matches!(body["model"].as_str(), Some("critic" | "second"))
        }) && body["messages"][1]["role"] == "user"
    );
    let bytes = serde_json::to_vec(&json!({
        "choices": [{"message": {"role": "assistant", "content": reply.to_string()}}],
        "usage": {"total_tokens": 73}
    }))?;
    write!(
        socket,
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    )?;
    socket.write_all(&bytes)?;
    Ok(turn)
}

struct Project {
    repo: Repository,
    vault: Vault,
    initial: Oid,
    _temp: TempDir,
}

impl Project {
    fn new() -> Result<Self> {
        let temp = tempdir()?;
        let vault = Vault::open_with_key(&temp.path().join("history.db"), &[42; 32])?;
        let root = temp.path().join("project");
        let repo = Repository::init(&root)?;
        fs::create_dir(root.join("src"))?;
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname='math'\nversion='0.1.0'\nedition='2024'\n",
        )?;
        fs::write(root.join(FILE), ORIGINAL)?;
        let mut index = repo.index()?;
        index.add_path(Path::new("Cargo.toml"))?;
        index.add_path(Path::new(FILE))?;
        index.write()?;
        let tree = index.write_tree()?;
        let sig = Signature::now("Fixture", "fixture@localhost")?;
        let initial = repo.commit(
            Some("HEAD"),
            &sig,
            &sig,
            "Initial arithmetic",
            &repo.find_tree(tree)?,
            &[],
        )?;
        // The user is editing this very file. Agents must start at HEAD and
        // approval must leave both this version and the user's index intact.
        fs::write(
            root.join(FILE),
            format!("{ORIGINAL}// my unfinished edit\n"),
        )?;
        Ok(Self {
            repo,
            vault,
            initial,
            _temp: temp,
        })
    }

    fn root(&self) -> &Path {
        self.repo.workdir().unwrap()
    }

    fn unchanged(&self) -> Result<()> {
        assert_eq!(self.repo.head()?.target(), Some(self.initial));
        assert_eq!(
            fs::read_to_string(self.root().join(FILE))?,
            format!("{ORIGINAL}// my unfinished edit\n")
        );
        let staged = self
            .repo
            .index()?
            .get_path(Path::new(FILE), 0)
            .context("missing file")?;
        assert_eq!(
            self.repo.find_blob(staged.id)?.content(),
            ORIGINAL.as_bytes()
        );
        Ok(())
    }

    fn exercise(
        &self,
        replies: &[Value],
        rounds: u16,
        tokens: u64,
    ) -> Result<(Result<Outcome>, Vec<Turn>)> {
        self.with_workers(replies, rounds, tokens, 1)
    }
    fn with_workers(
        &self,
        replies: &[Value],
        rounds: u16,
        tokens: u64,
        workers: usize,
    ) -> Result<(Result<Outcome>, Vec<Turn>)> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let endpoint = listener.local_addr()?;
        let mut crew = Registry::parse(&format!(
            r#"
            [limits]
            rounds = {rounds}
            tokens = {tokens}
            output = 1024

            [providers.fixture]
            kind = "openai"
            endpoint = "http://{endpoint}/v1/chat/completions"
            model = "arithmetic"

            [agents.coder]
            role = "implementer"
            provider = "fixture"

            [agents.critic]
            role = "reviewer"
            provider = "fixture"
        "#
        ))?;
        crew.limits.review_workers = workers;
        if workers == 2 {
            crew.agents
                .insert("second".into(), crew.agents["critic"].clone());
        }
        for name in ["critic", "second"] {
            if let Some(agent) = crew.agents.get_mut(name) {
                let mut p = crew.providers["fixture"].clone();
                if let mahistudio_adapters::Provider::Openai { model, .. } = &mut p {
                    *model = name.into();
                }
                agent.provider = name.into();
                crew.providers.insert(name.into(), p);
            }
        }
        let req = Request {
            task: TASK.into(),
            goal: "Fix subtraction of two integers".into(),
            file: FILE.into(),
            line: 2,
            crew,
            allowed: vec![],
        };
        thread::scope(|scope| {
            let (stop, done) = mpsc::channel::<()>();
            let server = scope.spawn(move || -> Result<Vec<Turn>> {
                let mut turns = Vec::new();
                loop {
                    match listener.accept() {
                        Ok((socket, _)) => {
                            if workers == 2 && turns.len() == 1 {
                                // No response until BOTH review requests have connected.
                                let until = std::time::Instant::now() + Duration::from_secs(4);
                                let second = loop {
                                    match listener.accept() {
                                        Ok((next, _)) => break next,
                                        Err(e)
                                            if e.kind() == ErrorKind::WouldBlock
                                                && std::time::Instant::now() < until =>
                                        {
                                            thread::sleep(Duration::from_millis(2))
                                        }
                                        _ => anyhow::bail!("reviewers did not overlap"),
                                    }
                                };
                                turns.push(exchange(second, &replies[1])?);
                            }
                            let reply = replies
                                .get(turns.len())
                                .context("unexpected provider call")?;
                            turns.push(exchange(socket, reply)?);
                        }
                        Err(e) if e.kind() == ErrorKind::WouldBlock => {
                            if done.recv_timeout(Duration::from_millis(2))
                                != Err(RecvTimeoutError::Timeout)
                            {
                                return Ok(turns);
                            }
                        }
                        Err(e) => return Err(e.into()),
                    }
                }
            });
            let outcome = run(self.root(), &self.vault, &req);
            drop(stop);
            Ok((outcome, server.join().expect("local provider thread")?))
        })
    }
}

#[test]
fn verified_review_waits_for_approval_and_commits_only_the_agent_branch() -> Result<()> {
    let project = Project::new()?;
    let replies = [
        patch("a - b"),
        ack("cargo test verifies subtraction of 2 from 5 gives 3"),
    ];
    let (outcome, turns) = project.exercise(&replies, 1, 32_000)?;
    let result = outcome?;
    assert_eq!(result.status, "awaiting_approval");
    assert_eq!(result.agent, "coder");
    assert_eq!(result.budget.spent(), 146);
    for name in ["coder", "critic"] {
        assert_eq!(result.budget.agents[name].reported, Some(73));
        assert_eq!(result.budget.agents[name].calls, 1);
    }
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[0].role, Role::Implementer);
    assert!(turns[0].context.contains("a + b") && !turns[0].context.contains("unfinished"));
    assert_eq!(turns[1].role, Role::Reviewer);
    assert!(turns[1].diff.contains("+    a - b"));
    let facts = &turns[1].facts;
    for check in ["cargo check", "cargo clippy", "cargo test"] {
        assert!(facts.iter().any(|fact| fact.check == check && fact.ok));
    }
    let branch = "refs/heads/mahistudio/subtraction/coder";
    assert_eq!(project.repo.refname_to_id(branch)?, project.initial);
    project.unchanged()?;
    let (retry, calls) = project.exercise(&[], 1, 32_000)?;
    assert!(retry.is_err() && calls.is_empty());
    assert!(
        mahistudio_orchestrator::approve_seen(
            project.root(),
            &project.vault,
            TASK,
            Some(("coder", "a different diff"))
        )
        .is_err()
    );
    let id = approve(project.root(), &project.vault, TASK)?;
    let commit = project
        .repo
        .find_commit(project.repo.refname_to_id(branch)?)?;
    assert_eq!(commit.id().to_string(), id);
    assert_eq!(commit.parent_id(0)?, project.initial);
    let file = commit.tree()?.get_path(Path::new(FILE))?;
    assert_eq!(
        project.repo.find_blob(file.id())?.content(),
        ORIGINAL.replace("a + b", "a - b").as_bytes()
    );
    assert!(approve(project.root(), &project.vault, TASK).is_err());
    project.unchanged()
}

#[test]
fn failing_test_stops_before_review_and_preserves_checkout() -> Result<()> {
    let project = Project::new()?;
    let (result, turns) = project.exercise(&[patch("a * b")], 1, 32_000)?;
    assert_eq!(result?.status, "needs_user");
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].role, Role::Implementer);
    let events = project.vault.recent(TASK, 32)?;
    let failed = events
        .iter()
        .find(|event| event.kind == "fact")
        .context("no local check ran")?;
    let fact: SystemFact = serde_json::from_str(&failed.body)?;
    assert_eq!(failed.agent, "system");
    assert_eq!(fact.check, "cargo test");
    assert!(!fact.ok && fact.detail.contains("subtraction"));
    assert!(approve(project.root(), &project.vault, TASK).is_err());
    project.unchanged()
}

#[test]
fn insufficient_budget_prevents_even_the_first_request() -> Result<()> {
    let project = Project::new()?;
    let (result, turns) = project.exercise(&[], 1, 256)?;
    let error = result.err().context("overspent budget")?;
    assert!(format!("{error:#}").contains("anggaran"), "{error:#}");
    assert!(turns.is_empty());
    project.unchanged()
}

#[test]
fn acknowledgment_cannot_cite_an_unperformed_check() -> Result<()> {
    let project = Project::new()?;
    let replies = [
        patch("a - b"),
        ack("cargo bench demonstrated correct subtraction in every case"),
    ];
    let (result, turns) = project.exercise(&replies, 1, 32_000)?;
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[1].role, Role::Reviewer);
    assert!(
        turns[1]
            .facts
            .iter()
            .all(|fact| fact.check != "cargo bench")
    );
    assert!(result.unwrap_err().to_string().contains("ACK"));
    assert!(approve(project.root(), &project.vault, TASK).is_err());
    project.unchanged()
}

#[test]
fn counter_is_verified_separately_and_reviewed_again() -> Result<()> {
    let project = Project::new()?;
    let replies = [
        patch("a - b"),
        change("counter", "a - b", "a.saturating_sub(b)"),
        ack("cargo test confirms that 5 minus 2 remains 3"),
    ];
    let (outcome, turns) = project.exercise(&replies, 2, 32_000)?;
    let result = outcome?;
    assert_eq!(result.status, "awaiting_approval");
    assert_eq!(result.round, 2);
    assert_eq!(result.budget.agents["coder"].calls, 1);
    assert_eq!(result.budget.agents["critic"].calls, 2);
    assert_eq!(turns.len(), 3);
    assert!(turns[1].diff.contains("+    a - b"));
    let second_review = &turns[2];
    assert_eq!(second_review.role, Role::Reviewer);
    assert_eq!(second_review.round, 2);
    assert!(second_review.diff.contains("+    a.saturating_sub(b)"));
    assert!(
        second_review
            .facts
            .iter()
            .any(|f| f.check == "cargo test" && f.ok)
    );
    let events = project.vault.recent(TASK, 64)?;
    assert!(
        events
            .iter()
            .any(|e| e.agent == "critic" && e.kind == "check")
    );
    let worktrees = Workspace::open(project.root())?;
    assert!(worktrees.diff(TASK, "critic")?.is_empty());
    assert_eq!(worktrees.diff(TASK, "coder")?, second_review.diff);
    project.unchanged()
}

#[test]
fn a_changed_candidate_cannot_use_an_earlier_approval() -> Result<()> {
    let project = Project::new()?;
    let replies = [
        patch("a - b"),
        ack("cargo test verifies the subtraction result"),
    ];
    let (outcome, _) = project.exercise(&replies, 1, 32_000)?;
    assert_eq!(outcome?.status, "awaiting_approval");
    let worktrees = Workspace::open(project.root())?;
    let candidate = worktrees.path(TASK, "coder")?.join(FILE);
    fs::write(candidate, ORIGINAL.replace("a + b", "b - a"))?;
    assert!(approve(project.root(), &project.vault, TASK).is_err());
    assert_eq!(worktrees.base(TASK, "coder")?, project.initial.to_string());
    project.unchanged()
}

#[test]
fn implementer_receives_failed_facts_and_repairs_the_current_delta() -> Result<()> {
    let project = Project::new()?;
    let replies = [
        patch("a * b"),
        change("patch", "a * b", "a - b"),
        ack("cargo test verifies subtraction after correcting the operator"),
    ];
    let (outcome, turns) = project.exercise(&replies, 2, 32_000)?;
    assert_eq!(outcome?.status, "awaiting_approval");
    assert_eq!(turns.len(), 3);
    let retry = &turns[1];
    assert_eq!(retry.role, Role::Implementer);
    assert_eq!(retry.round, 2);
    assert!(retry.diff.contains("+    a * b"));
    assert!(retry.facts.iter().any(|f| f.check == "cargo test" && !f.ok));
    let review = &turns[2];
    assert_eq!(review.role, Role::Reviewer);
    assert!(review.diff.contains("+    a - b"));
    assert!(review.facts.iter().any(|f| f.check == "cargo test" && f.ok));
    project.unchanged()
}

/// Opt in explicitly. Never send source code from the developer's own project.
#[test]
#[ignore = "requires a configured local model and MAHI_TEST_CREW"]
fn local_model_reviews_its_patch() -> Result<()> {
    let config =
        std::env::var_os("MAHI_TEST_CREW").context("set MAHI_TEST_CREW to a local TOML file")?;
    let project = Project::new()?;
    let crew = Registry::load(Path::new(&config))?;
    let req = Request {
        task: TASK.into(),
        goal: "The function subtract should return the difference. Fix the operator.".into(),
        file: FILE.into(),
        line: 2,
        crew,
        allowed: vec![],
    };
    let outcome = run(project.root(), &project.vault, &req)?;
    println!("{}", serde_json::to_string_pretty(&outcome)?);
    for event in project
        .vault
        .recent(TASK, 64)?
        .into_iter()
        .rev()
        .filter(|e| {
            matches!(
                e.kind.as_str(),
                "turn" | "critique" | "ack" | "fact" | "invalid_patch"
            )
        })
    {
        println!("{} {} {}", event.agent, event.kind, event.body);
    }
    ensure!(
        outcome.status == "awaiting_approval",
        "model did not produce a reviewable result"
    );
    let diff = Workspace::open(project.root())?.diff(TASK, &outcome.agent)?;
    ensure!(
        diff.contains("a - b"),
        "arithmetic change was not the expected correction"
    );
    ensure!(outcome.budget.agents.len() >= 2, "missing reviewer");
    project.unchanged()
}

#[test]
fn parallel_reviews_overlap_and_a_single_objection_blocks_approval() -> Result<()> {
    for agree in [true, false] {
        let project = Project::new()?;
        let ok = ack("cargo test confirms subtraction of positive integers");
        let other = if agree {
            ok.clone()
        } else {
            json!({"op":"critique","file":FILE,"line":2,"issue":"Check signed overflow","evidence":"No boundary test for i32::MIN"})
        };
        let (outcome, turns) = project.with_workers(&[patch("a - b"), ok, other], 1, 32000, 2)?;
        let outcome = outcome?;
        assert_eq!(turns.len(), 3);
        assert_eq!(turns[1].diff, turns[2].diff);
        assert_eq!(outcome.budget.spent(), 219);
        assert_eq!(outcome.budget.agents.len(), 3);
        assert_eq!(
            outcome.status,
            if agree {
                "awaiting_approval"
            } else {
                "needs_user"
            }
        );
        let sessions = project.vault.sessions("subtract", 0, 1)?;
        let events = project.vault.timeline(&sessions[0], "", 0, 100)?;
        for kind in ["instruction", "context", "response"] {
            assert_eq!(events.iter().filter(|e| e.kind == kind).count(), 3);
        }
        assert!(
            events
                .iter()
                .any(|e| e.kind == "candidate" && e.body == turns[1].diff)
        );
        if !agree {
            assert!(approve(project.root(), &project.vault, TASK).is_err());
        }
        project.unchanged()?;
    }
    Ok(())
}
#[test]
fn parallel_group_preflights_its_whole_budget() -> Result<()> {
    let project = Project::new()?;
    let (outcome, turns) = project.with_workers(&[patch("a - b")], 1, 3800, 2)?;
    assert_eq!(turns.len(), 1);
    assert!(outcome.unwrap_err().to_string().contains("anggaran"));
    assert_eq!(project.vault.search(TASK, "Ronde", 100)?.len(), 1);
    project.unchanged()
}
