//! Shared command line for mstudio and the desktop client.
pub mod tui;

use std::{
    io::{self, IsTerminal, Write},
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use clap::{Args, Parser, Subcommand};
use mahistudio_adapters::{PRESET, Provider, Registry};
use mahistudio_harness as harness;
use mahistudio_orchestrator::{self as studio, Request};
use mahistudio_protocol::valid_id;
use mahistudio_vault::Vault;
use mahistudio_worktrees::Workspace;
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(
    name = "mstudio",
    version,
    about = "MahiStudio · Kolaborasi agen AI di proyek Git lokal"
)]
struct Cli {
    /// Direktori utama proyek Git
    #[arg(long, global = true, default_value = ".", value_name = "DIR")]
    project: PathBuf,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Buat proyek contoh Rust dengan commit awal
    New { path: PathBuf },
    /// Buka proyek Git yang ada dan siapkan vault terenkripsi
    Init,
    /// Periksa HEAD Git dan akses vault
    Status,
    /// Tampilkan atau validasi konfigurasi tim
    Crew {
        #[command(subcommand)]
        command: Crew,
    },
    /// Masukkan kredensial secara tersembunyi ke keyring sistem
    KeySet { name: String },
    /// Jalankan debat dan verifikasi tanpa menyetujui hasil secara otomatis
    Run(Job),
    /// Tampilkan status antrean mahistudiod dari tugas terbaru
    Jobs {
        /// Jumlah tugas yang ditampilkan (1–256)
        #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u16).range(1..=256))]
        limit: u16,
    },
    /// Pantau percakapan dan hasil verifikasi di War Room
    Tui { task: String },
    /// Baca log lokal dalam urutan waktu
    Log {
        task: String,
        /// Cari frasa dalam log tugas ini
        #[arg(long)]
        find: Option<String>,
    },
    /// Buat atau buka direktori kerja terisolasi milik agen
    Worktree { task: String, agent: String },
    /// Simpan checkpoint dan cetak ID untuk pemulihan
    Snapshot { task: String, agent: String },
    /// Kembalikan berkas dan staging area agen ke checkpoint
    Restore {
        task: String,
        agent: String,
        id: String,
    },
    /// Tampilkan perubahan agen terhadap HEAD cabang agen
    Diff { task: String, agent: String },
    /// Jalankan pemeriksaan Cargo di sandbox
    Check { task: String, agent: String },
    /// Cari teks di kode sumber proyek
    Search { query: String },
    /// Buka shell sandbox sementara. Perubahan hilang ketika shell berakhir
    Terminal { task: String, agent: String },
    /// Setujui hasil tinjauan dan commit hanya ke cabang agen
    Approve { task: String },
}

#[derive(Subcommand)]
enum Crew {
    /// Cetak TOML tim lokal bawaan ke stdout
    Example,
    /// Periksa berkas TOML tanpa menjalankan provider
    #[command(alias = "check")]
    Validate { path: PathBuf },
}

#[derive(Args)]
struct Job {
    /// ID tugas unik
    task: String,
    /// Tujuan perubahan
    #[arg(long)]
    goal: String,
    /// Berkas sumber relatif terhadap direktori proyek
    #[arg(long)]
    file: PathBuf,
    /// Baris awal untuk potongan konteks
    #[arg(long, default_value_t = 1)]
    line: usize,
    /// TOML yang dipercaya. Tanpa opsi ini, gunakan tim lokal bawaan
    #[arg(long)]
    config: Option<PathBuf>,
    /// Izinkan satu domain HTTPS untuk tugas ini, boleh diulang
    #[arg(long = "allow-host", value_name = "DOMAIN", conflicts_with = "queue")]
    allowed: Vec<String>,
    /// Masukkan tugas lokal ke antrean mahistudiod
    #[arg(long)]
    queue: bool,
}

impl Job {
    fn request(self) -> Result<Request> {
        ensure!(
            valid_id(&self.task) && self.task.as_bytes()[0].is_ascii_alphanumeric(),
            "ID tugas tidak valid"
        );
        ensure!(
            !self.goal.trim().is_empty() && self.goal.len() <= 2048 && self.line > 0,
            "isi tujuan 1–2048 byte dan gunakan nomor baris mulai 1"
        );
        ensure!(
            !self.file.as_os_str().is_empty()
                && self
                    .file
                    .components()
                    .all(|c| matches!(c, Component::Normal(_))),
            "gunakan jalur berkas relatif di dalam proyek"
        );
        let crew = match self.config {
            Some(path) => Registry::load(&path)?,
            None => Registry::parse(PRESET)?,
        };
        crew.require_distinct()?;
        if self.queue {
            ensure!(
                self.allowed.is_empty(),
                "antrean hanya untuk provider lokal"
            );
            for provider in crew.providers.values() {
                if let Provider::Openai { endpoint, .. } = provider {
                    mahistudio_adapters::check_origin(endpoint, &[])
                        .context("antrean hanya menerima endpoint loopback")?;
                }
            }
        }
        Ok(Request {
            task: self.task,
            goal: self.goal,
            file: self.file,
            line: self.line,
            crew,
            allowed: self.allowed,
        })
    }
}

pub fn run() -> Result<()> {
    execute(Cli::parse())
}

fn jobs(vault: &Vault, limit: u16) -> Result<String> {
    Ok(serde_json::to_string_pretty(
        &vault.jobs(usize::from(limit))?,
    )?)
}

fn project_status(root: &Path) -> Result<()> {
    Workspace::open(root)?;
    let repo = git2::Repository::open(root)?;
    let head = repo.head()?;
    let vault = Vault::open(root)?;
    println!("Proyek  {}", root.display());
    println!(
        "HEAD    {} ({})",
        head.peel_to_commit()?.id(),
        head.shorthand().unwrap_or("detached")
    );
    println!("Vault   SQLCipher · {}", vault.path().display());
    Ok(())
}

// A patch may contain terminal control sequences. Preserve the original bytes
// when piped to another local tool, escape control codes in an interactive TTY.
fn output(text: &str) -> Result<()> {
    let mut out = io::stdout().lock();
    if out.is_terminal() {
        let clean: String = text
            .chars()
            .map(|c| {
                if c.is_control() && !matches!(c, '\n' | '\t') {
                    '�'
                } else {
                    c
                }
            })
            .collect();
        out.write_all(clean.as_bytes())?;
    } else {
        out.write_all(text.as_bytes())?;
    }
    Ok(())
}

fn execute(cli: Cli) -> Result<()> {
    let root = &cli.project;
    let workspace = || Workspace::open(root);
    match cli.action {
        Action::New { path } => {
            let dir = root.join(path);
            studio::create_project(&dir)?;
            println!("Proyek dibuat di {}", dir.canonicalize()?.display());
        }
        Action::Init | Action::Status => project_status(root)?,
        Action::Crew {
            command: Crew::Example,
        } => output(PRESET)?,
        Action::Crew {
            command: Crew::Validate { path },
        } => {
            let team = Registry::load(&path)?;
            team.require_distinct()?;
            println!(
                "Konfigurasi valid · {} agen · {} provider · {} ronde · {} token",
                team.agents.len(),
                team.providers.len(),
                team.limits.rounds,
                team.limits.tokens
            );
        }
        Action::KeySet { name } => {
            ensure!(valid_id(&name), "nama kredensial tidak valid");
            workspace()?;
            let vault = Vault::open(root)?;
            let value = Zeroizing::new(rpassword::prompt_password("Kunci API (tersembunyi) > ")?);
            ensure!(!value.trim().is_empty(), "kunci tidak boleh kosong");
            vault.set_secret(&name, &value)?;
            println!("Kunci {name} tersimpan di keyring sistem.");
        }
        Action::Run(job) => {
            let queue = job.queue;
            let req = job.request()?;
            workspace()?;
            let vault = Vault::open(root)?;
            if queue {
                let id = vault.enqueue(&req.task, &serde_json::to_string(&req)?)?;
                println!("Tugas #{} ({}) masuk antrean mahistudiod.", id, req.task);
            } else {
                let outcome = studio::run(root, &vault, &req)?;
                println!("{}", serde_json::to_string_pretty(&outcome)?);
            }
        }
        Action::Jobs { limit } => println!("{}", jobs(&Vault::open(root)?, limit)?),
        Action::Tui { task } => tui::monitor(root, &task)?,
        Action::Log { task, find } => {
            ensure!(valid_id(&task), "ID tugas tidak valid");
            let vault = Vault::open(root)?;
            let events = match find {
                Some(query) => vault.search(&task, &query, 128)?,
                None => vault.recent(&task, 128)?,
            };
            for event in events.iter().rev() {
                println!("{}", serde_json::to_string(event)?);
            }
        }
        Action::Worktree { task, agent } => {
            println!("{}", workspace()?.create(&task, &agent)?.display())
        }
        Action::Snapshot { task, agent } => println!("{}", workspace()?.snapshot(&task, &agent)?),
        Action::Restore { task, agent, id } => {
            workspace()?.restore(&task, &agent, &id)?;
            println!("Checkpoint {id} dipulihkan untuk {task}/{agent}.");
        }
        Action::Diff { task, agent } => output(&workspace()?.diff(&task, &agent)?)?,
        Action::Check { task, agent } => {
            let facts = harness::verify(&workspace()?.path(&task, &agent)?)?;
            println!("{}", serde_json::to_string_pretty(&facts)?);
            ensure!(
                !facts.is_empty() && facts.iter().all(|fact| fact.ok),
                "verifikasi belum lulus"
            );
        }
        Action::Search { query } => {
            for hit in harness::search(root, &query)? {
                output(&format!("{hit}\n"))?;
            }
        }
        Action::Terminal { task, agent } => {
            let path = workspace()?.path(&task, &agent)?;
            let status = harness::terminal(&path, "/usr/bin/sh", &["-i".into()])?;
            ensure!(status == 0, "shell berhenti dengan kode {status}");
        }
        Action::Approve { task } => {
            ensure!(valid_id(&task), "ID tugas tidak valid");
            workspace()?;
            let result = studio::approve(root, &Vault::open(root)?, &task)?;
            println!("Disetujui di cabang agen · {result}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    fn cli(project: &Path, args: &[&str]) -> Result<()> {
        let mut command =
            Cli::try_parse_from(std::iter::once("mstudio").chain(args.iter().copied()))?;
        command.project = project.to_owned();
        execute(command)
    }

    #[test]
    fn cli_roundtrip_on_local_project() -> Result<()> {
        Cli::command().debug_assert();
        let dir = tempfile::tempdir()?;
        cli(dir.path(), &["new", "lab"])?;
        let root = dir.path().join("lab");
        cli(&root, &["worktree", "addition", "coder"])?;
        let ws = Workspace::open(&root)?;
        let id = ws.snapshot("addition", "coder")?;
        let path = ws.path("addition", "coder")?.join("src/lib.rs");
        let before = std::fs::read(&path)?;
        std::fs::write(&path, "pub fn after() {}\n")?;
        assert!(!ws.diff("addition", "coder")?.is_empty());
        cli(&root, &["restore", "addition", "coder", &id])?;
        assert_eq!(std::fs::read(&path)?, before);
        assert_eq!(std::fs::read(root.join("src/lib.rs"))?, before);
        Ok(())
    }

    #[test]
    fn jobs_show_only_status_for_the_latest_requests() -> Result<()> {
        let Action::Jobs { limit } =
            Cli::try_parse_from(["mstudio", "jobs", "--limit", "1"])?.action
        else {
            unreachable!()
        };
        assert!(Cli::try_parse_from(["mstudio", "jobs", "--limit", "257"]).is_err());
        let tmp = tempfile::tempdir()?;
        let vault = Vault::open_with_key(&tmp.path().join("test.db"), &[3; 32])?;
        vault.enqueue("prior", "hidden context")?;
        vault.enqueue("latest", "private configuration")?;
        let result = jobs(&vault, limit)?;
        let rows: Vec<serde_json::Value> = serde_json::from_str(&result)?;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["task"], "latest");
        assert_eq!(rows[0]["status"], "queued");
        assert!(!result.contains("private configuration"));
        Ok(())
    }

    #[test]
    fn secrets_and_remote_queue_are_not_arguments() -> Result<()> {
        assert!(Cli::try_parse_from(["mstudio", "key-set", "local", "plaintext"]).is_err());
        let run = [
            "mstudio",
            "run",
            "add",
            "--file",
            "src/lib.rs",
            "--goal",
            "add a test",
            "--queue",
        ];
        assert!(
            Cli::try_parse_from(run.into_iter().chain(["--allow-host", "example.org"])).is_err()
        );
        let Action::Run(job) = Cli::try_parse_from(run)?.action else {
            unreachable!()
        };
        let tmp = tempfile::tempdir()?;
        let config = tmp.path().join("remote.toml");
        std::fs::write(
            &config,
            PRESET.replace("http://127.0.0.1:11434", "https://example.org"),
        )?;
        assert!(
            Job {
                config: Some(config),
                ..job
            }
            .request()
            .is_err()
        );
        let Action::Run(job) = Cli::try_parse_from(run)?.action else {
            unreachable!()
        };
        let req = job.request()?;
        assert!(req.allowed.is_empty());
        assert_eq!(req.line, 1);
        Ok(())
    }
}
