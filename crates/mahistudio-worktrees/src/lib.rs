//! Isolated Git worktrees for agents. A task starts from a committed HEAD,
//! never from a user's staging area. Checkpoints stay out of branch history.
//!
//! Linked worktrees share an object database and are not a sandbox. Run
//! agents through the sandbox and stop their writers before taking a checkpoint.
mod changes;

use anyhow::{Context, Result, ensure};
use git2::{ErrorCode, Repository, WorktreeAddOptions};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct Workspace {
    root: PathBuf,
    common: PathBuf,
}

struct Slot {
    path: PathBuf,
    name: String,
    branch: String,
}

struct Agent {
    repo: Repository,
    name: String,
    _lock: File,
}

fn identifier(id: &str) -> Result<()> {
    ensure!(
        (1..=64).contains(&id.len())
            && id.as_bytes()[0].is_ascii_alphanumeric()
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            && !id.contains("..")
            && !id.ends_with('.')
            && !id.to_ascii_lowercase().ends_with(".lock")
            && !reserved_device(id),
        "invalid task or agent identifier"
    );
    Ok(())
}

fn reserved_device(name: &str) -> bool {
    let name = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(name.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || name
            .strip_prefix("COM")
            .or_else(|| name.strip_prefix("LPT"))
            .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
}

// symlink_metadata also detects dangling symlinks, unlike Path::exists.
fn ordinary(path: &Path, directory: bool) -> Result<bool> {
    let metadata = match path.symlink_metadata() {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    ensure!(
        if directory {
            metadata.is_dir()
        } else {
            metadata.is_file()
        },
        "unexpected file type or symlink at {}",
        path.display()
    );
    #[cfg(unix)]
    if !directory {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            metadata.nlink() == 1,
            "refusing hard-linked file at {}",
            path.display()
        );
    }
    Ok(true)
}

fn directory(path: &Path, create: bool) -> Result<()> {
    if create && !ordinary(path, true)? {
        fs::create_dir(path)?;
    }
    ensure!(
        ordinary(path, true)? && path.canonicalize()? == path,
        "invalid directory: {}",
        path.display()
    );
    Ok(())
}

fn lock(path: &Path) -> Result<File> {
    ordinary(path, false)?;
    // Windows cannot exclusively lock an append-only handle.
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(path)?;
    file.lock()?;
    Ok(file)
}

fn local_exclude(common: &Path) -> Result<()> {
    let dir = common.join("info");
    directory(&dir, true)?;
    let path = dir.join("exclude");
    let rule = b"/.mahistudio/";
    let previous = if ordinary(&path, false)? {
        fs::read(&path)?
    } else {
        vec![]
    };
    if !previous
        .split(|b| *b == b'\n')
        .any(|line| line.strip_suffix(b"\r").unwrap_or(line) == rule)
    {
        let mut out = OpenOptions::new().create(true).append(true).open(&path)?;
        if !previous.is_empty() && !previous.ends_with(b"\n") {
            out.write_all(b"\n")?;
        }
        writeln!(out, "/.mahistudio/")?;
    }
    Ok(())
}

impl Workspace {
    /// Open an existing non-bare repository at its root. No git init or commit
    /// is performed on the user's behalf.
    pub fn open(root: &Path) -> Result<Self> {
        let root = root.canonicalize()?;
        let repo = Repository::open(&root).context("open a Git project at its root")?;
        let actual = repo
            .workdir()
            .context("bare repositories have no working directory")?;
        ensure!(actual.canonicalize()? == root, "expected project root");
        repo.head()
            .context("commit the initial project before creating agent worktrees")?
            .peel_to_commit()?;
        let common = repo.commondir().canonicalize()?;
        Ok(Self { root, common })
    }

    fn slot(&self, task: &str, agent: &str, create: bool) -> Result<Slot> {
        identifier(task)?;
        identifier(agent)?;
        directory(&self.root, false)?;
        let mut path = self.root.clone();
        for part in [".mahistudio", "worktrees", task] {
            path.push(part);
            directory(&path, create)?;
        }
        let hash = Sha256::digest(format!("{task}/{agent}").as_bytes());
        Ok(Slot {
            path: path.join(agent),
            name: format!("mahi-{}", hex::encode(&hash[..16])),
            branch: format!("mahistudio/{task}/{agent}"),
        })
    }

    fn project(&self) -> Result<Repository> {
        let project = Repository::open(&self.root)?;
        ensure!(
            project.commondir().canonicalize()? == self.common,
            "repository changed"
        );
        Ok(project)
    }

    /// Create a dedicated branch and linked working directory, or reuse the
    /// existing pair without changing its files, staging area or branch tip.
    pub fn create(&self, task: &str, agent: &str) -> Result<PathBuf> {
        let project = self.project()?;
        let _guard = lock(&self.common.join("mahistudio.lock"))?;
        let slot = self.slot(task, agent, true)?;
        local_exclude(&self.common)?;
        if !ordinary(&slot.path, true)? {
            let head = project.head()?.peel_to_commit()?;
            ensure!(
                head.tree()?.get_name(".mahistudio").is_none(),
                "tracked .mahistudio conflicts with agent state"
            );
            let mut branch = project
                .branch(&slot.branch, &head, false)
                .context("cannot create agent branch without overwriting existing history")?;
            let mut opts = WorktreeAddOptions::new();
            opts.reference(Some(branch.get()));
            let created = project.worktree(&slot.name, &slot.path, Some(&opts));
            if let Err(error) = created {
                // Never remove a possibly pre-existing directory or a checked-out branch.
                if matches!(project.find_worktree(&slot.name), Err(ref e) if e.code() == ErrorCode::NotFound)
                    && branch.get().target() == Some(head.id())
                {
                    let _ = branch.delete();
                }
                return Err(error.into());
            }
        }
        self.checked_repo(&project, &slot)?;
        Ok(slot.path)
    }

    fn checked_repo(&self, project: &Repository, slot: &Slot) -> Result<Repository> {
        directory(&slot.path, false)?;
        ensure!(
            ordinary(&slot.path.join(".git"), false)?,
            "missing linked worktree metadata"
        );
        let registered = project.find_worktree(&slot.name)?;
        registered.validate()?;
        ensure!(
            registered.path().canonicalize()? == slot.path,
            "worktree registered at another path"
        );
        let repo = Repository::open(&slot.path)?;
        let metadata = self.common.join("worktrees").join(&slot.name);
        directory(&metadata, false)?;
        ensure!(
            repo.is_worktree()
                && repo.path().canonicalize()? == metadata
                && repo.commondir().canonicalize()? == self.common
                && repo
                    .workdir()
                    .context("missing working directory")?
                    .canonicalize()?
                    == slot.path
                && repo.head()?.name() == Some(&format!("refs/heads/{}", slot.branch)),
            "worktree or branch does not belong to the requested agent"
        );
        // These rules are in-memory only and never change project ignore policy.
        repo.add_ignore_rule(".env\n.env.*\n.mahistudio/\n.aws/\n.ssh/\n.gnupg/\n")?;
        Ok(repo)
    }

    /// Resolve and validate an existing slot. Never trust a directory alone.
    pub fn path(&self, task: &str, agent: &str) -> Result<PathBuf> {
        let slot = self.slot(task, agent, false)?;
        self.checked_repo(&self.project()?, &slot)?;
        Ok(slot.path)
    }

    fn agent(&self, task: &str, agent: &str) -> Result<Agent> {
        let slot = self.slot(task, agent, false)?;
        let repo = self.checked_repo(&self.project()?, &slot)?;
        let guard = lock(&repo.path().join("mahistudio.lock"))?;
        ensure!(
            repo.state() == git2::RepositoryState::Clean,
            "finish pending Git operations first"
        );
        Ok(Agent {
            name: slot.name,
            repo,
            _lock: guard,
        })
    }
}
