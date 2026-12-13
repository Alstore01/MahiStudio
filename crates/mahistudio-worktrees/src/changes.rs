use super::{Agent, Workspace, ordinary, reserved_device};
use anyhow::{Context, Result, ensure};
use git2::{
    ApplyLocation, ApplyOptions, Delta, Diff, DiffFormat, DiffOptions, FileMode, Oid, Repository,
    Signature, StatusOptions, Tree, build::CheckoutBuilder,
};
use std::{fs, path::Path};

const MAX_DIFF: usize = 1024 * 1024;

// Validate both the Git path and every existing component, even if a later
// component does not yet exist. Never follow agent-created links.
fn checked_file(root: &Path, name: &str) -> Result<bool> {
    ensure!(
        !name.contains(['\\', ':']) && !name.chars().any(char::is_control),
        "non-portable Git path"
    );
    let mut path = root.to_owned();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        let lower = part.to_ascii_lowercase();
        ensure!(
            !part.is_empty()
                && !part.ends_with(['.', ' '])
                && !reserved_device(part)
                && !matches!(
                    lower.as_str(),
                    ".git"
                        | ".mahistudio"
                        | ".ssh"
                        | ".gnupg"
                        | ".aws"
                        | ".netrc"
                        | ".npmrc"
                        | "credentials"
                        | "credentials.json"
                        | "secrets"
                        | "cookies"
                        | "id_rsa"
                        | "id_ed25519"
                )
                && !lower.starts_with(".env.")
                && ![
                    ".env", ".pem", ".p12", ".pfx", ".key", ".db", ".sqlite", ".sqlite3"
                ]
                .iter()
                .any(|suffix| lower.ends_with(suffix)),
            "private or invalid file path"
        );
        path.push(part);
        let is_dir = parts.peek().is_some();
        let exists = ordinary(&path, is_dir)?;
        if !is_dir {
            return Ok(exists);
        }
        if exists {
            ensure!(
                path.canonicalize()? == path,
                "directory redirects outside worktree"
            );
        }
    }
    anyhow::bail!("empty path")
}

fn ordinary_delta<'a>(delta: &git2::DiffDelta<'a>) -> Result<&'a Path> {
    ensure!(
        matches!(
            delta.status(),
            Delta::Added | Delta::Deleted | Delta::Modified | Delta::Untracked
        ),
        "only ordinary file changes are supported"
    );
    let old = delta.old_file();
    let new = delta.new_file();
    for file in [&old, &new] {
        ensure!(
            matches!(
                file.mode(),
                FileMode::Blob | FileMode::BlobExecutable | FileMode::Unreadable
            ),
            "cannot change a symlink, submodule or directory"
        );
    }
    let path = new.path().context("invalid Git path")?;
    ensure!(old.path() == Some(path), "patch paths disagree");
    Ok(path)
}

fn validate_delta<'a>(root: &Path, delta: &git2::DiffDelta<'a>) -> Result<&'a Path> {
    let path = ordinary_delta(delta)?;
    let exists = checked_file(root, path.to_str().context("expected UTF-8 paths")?)?;
    if delta.status() == Delta::Added {
        ensure!(!exists, "refusing to overwrite an existing file");
    }
    Ok(path)
}

// Always format the immutable pair of trees. Never re-read files while
// rendering a reviewed patch, or re-add them while committing it.
fn unified(repo: &Repository, base: &Tree<'_>, work: &Tree<'_>) -> Result<String> {
    let mut options = DiffOptions::new();
    options.context_lines(3);
    let diff = repo.diff_tree_to_tree(Some(base), Some(work), Some(&mut options))?;
    for file in diff.deltas() {
        ordinary_delta(&file)?;
    }
    let mut text = Vec::new();
    diff.print(DiffFormat::Patch, |_, _, line| {
        let origin = line.origin();
        if matches!(origin, ' ' | '+' | '-') {
            text.push(origin as u8);
        }
        if origin == 'B' || text.len() + line.content().len() > MAX_DIFF {
            return false;
        }
        text.extend_from_slice(line.content());
        true
    })
    .context("only textual patches up to 1 MiB are supported")?;
    ensure!(!text.contains(&0), "binary content in patch");
    Ok(String::from_utf8(text)?)
}

fn capture(repo: &Repository) -> Result<(Oid, Oid)> {
    let root = repo.workdir().context("not a worktree")?;
    let mut index = repo.index()?;
    ensure!(
        !index.has_conflicts(),
        "resolve Git conflicts before checkpointing"
    );
    let staged = index.write_tree()?;
    let mut options = StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .renames_head_to_index(false)
        .renames_index_to_workdir(false)
        .include_ignored(false)
        .include_unreadable(true);
    let changes = repo.statuses(Some(&mut options))?;
    // Deliberately never call index.write(): the user's staged files must not
    // be changed by a checkpoint. write_tree creates immutable Git objects.
    for entry in changes.iter() {
        let name = entry.path().context("expected UTF-8 paths")?;
        let path = Path::new(name);
        if checked_file(root, name)? {
            index.add_path(path)?;
        } else if index.get_path(path, 0).is_some() {
            index.remove_path(path)?;
        }
    }
    let work = index.write_tree()?;
    index.read(true)?;
    Ok((staged, work))
}

impl Agent {
    fn checkpoint_ref(&self, id: Oid) -> String {
        format!("refs/mahistudio/snapshots/{}/{id}", self.name)
    }

    fn checkpoint(&self) -> Result<Oid> {
        let repo = &self.repo;
        let head = repo.head()?.peel_to_commit()?;
        let (staged, work) = capture(repo)?;
        let sig = Signature::now("MahiStudio", "checkpoint@localhost")?;
        let parent = repo.commit(
            None,
            &sig,
            &sig,
            "Agent index",
            &repo.find_tree(staged)?,
            &[&head],
        )?;
        let id = repo.commit(
            None,
            &sig,
            &sig,
            "Agent files",
            &repo.find_tree(work)?,
            &[&repo.find_commit(parent)?],
        )?;
        repo.reference(&self.checkpoint_ref(id), id, true, "MahiStudio checkpoint")?;
        Ok(id)
    }
}

fn checkout_changes(repo: &Repository, current: &Tree<'_>, desired: &Tree<'_>) -> Result<()> {
    let root = repo.workdir().context("not a worktree")?;
    let delta = repo.diff_tree_to_tree(Some(current), Some(desired), None)?;
    let mut checkout = CheckoutBuilder::new();
    checkout
        .force()
        .disable_pathspec_match(true)
        .update_index(false)
        .overwrite_ignored(false);
    let mut removals = Vec::new();
    let mut write_files = false;
    for file in delta.deltas() {
        let path = validate_delta(root, &file)?;
        if file.status() == Delta::Deleted {
            removals.push(root.join(path));
        } else {
            checkout.path(path);
            write_files = true;
        }
    }
    // Never use remove_untracked on the entire directory: ignored assets and
    // developer-only configuration may have appeared since the checkpoint.
    if write_files {
        repo.checkout_tree(desired.as_object(), Some(&mut checkout))?;
    }
    for path in removals {
        fs::remove_file(path)?;
    }
    Ok(())
}

impl Workspace {
    /// Current branch tip. Agents reviewing each other must share a base.
    pub fn base(&self, task: &str, agent: &str) -> Result<String> {
        let slot = self.agent(task, agent)?;
        Ok(slot.repo.head()?.peel_to_commit()?.id().to_string())
    }

    /// Save working files and staged content as two Git trees under one private
    /// ref. This includes untracked, non-ignored regular files.
    pub fn snapshot(&self, task: &str, agent: &str) -> Result<String> {
        Ok(self.agent(task, agent)?.checkpoint()?.to_string())
    }

    /// Restore one agent's files and staging area, refusing another agent's
    /// checkpoint or one made before a branch change.
    pub fn restore(&self, task: &str, agent: &str, id: &str) -> Result<()> {
        let slot = self.agent(task, agent)?;
        let repo = &slot.repo;
        let oid = Oid::from_str(id)?;
        ensure!(id == oid.to_string(), "use the full checkpoint id");
        let owned = repo
            .refname_to_id(&slot.checkpoint_ref(oid))
            .context("no such checkpoint for this agent")?;
        ensure!(owned == oid, "invalid checkpoint reference");
        let saved = repo.find_commit(oid)?;
        let staged = saved.parent(0)?;
        ensure!(
            staged.parent_id(0)? == repo.head()?.peel_to_commit()?.id(),
            "agent HEAD changed since checkpoint"
        );
        let (index_id, current) = capture(repo)?;
        checkout_changes(repo, &repo.find_tree(current)?, &saved.tree()?)?;
        if index_id != staged.tree_id() {
            let mut index = repo.index()?;
            index.read_tree(&staged.tree()?)?;
            index.write()?;
        }
        Ok(())
    }

    /// A unified patch from the linked branch tip to its current files.
    pub fn diff(&self, task: &str, agent: &str) -> Result<String> {
        let slot = self.agent(task, agent)?;
        let repo = &slot.repo;
        let head = repo.head()?.peel_to_tree()?;
        let (_, working) = capture(repo)?;
        unified(repo, &head, &repo.find_tree(working)?)
    }

    /// Commit exactly the reviewed text patch to the agent's branch. The
    /// original checkout, its index, and the agent's working files are untouched.
    pub fn accept(&self, task: &str, agent: &str, expected_diff: &str) -> Result<String> {
        self.accept_at(task, agent, &self.base(task, agent)?, expected_diff)
    }

    /// As above, with a previously authorised base checked under ref locks.
    pub fn accept_at(
        &self,
        task: &str,
        agent: &str,
        expected_base: &str,
        expected_diff: &str,
    ) -> Result<String> {
        ensure!(
            !expected_diff.is_empty() && expected_diff.len() <= MAX_DIFF,
            "invalid review"
        );
        let slot = self.agent(task, agent)?;
        let repo = &slot.repo;
        let branch = format!("refs/heads/mahistudio/{task}/{agent}");
        let mut update = repo.transaction()?;
        update.lock_ref("HEAD")?;
        update.lock_ref(&branch)?;
        let head = repo.head()?;
        ensure!(
            head.name() == Some(&branch) && self.project()?.head()?.name() != Some(&branch),
            "unexpected branch"
        );
        let parent = head.peel_to_commit()?;
        ensure!(
            parent.id().to_string() == expected_base,
            "agent HEAD differs from reviewed base"
        );
        let base = parent.tree()?;
        let (staged, work) = capture(repo)?;
        ensure!(
            staged == base.id() || staged == work,
            "partially staged changes require manual review"
        );
        let target = repo.find_tree(work)?;
        ensure!(
            unified(repo, &base, &target)? == expected_diff,
            "patch changed since review"
        );
        // Replay the reviewed bytes against the base to prove no file or
        // mode is omitted (for example by an unrepresentable binary diff).
        let patch = Diff::from_buffer(expected_diff.as_bytes())?;
        let mut replay = repo.apply_to_tree(&base, &patch, None)?;
        ensure!(
            replay.write_tree_to(repo)? == work,
            "review does not cover the whole commit"
        );
        let sig = Signature::now("MahiStudio", "agent@localhost")?;
        let message = format!("MahiStudio: {task} ({agent})");
        let id = repo.commit(None, &sig, &sig, &message, &target, &[&parent])?;
        update.set_target(&branch, id, Some(&sig), &message)?;
        let mut index = repo.index()?;
        index.read(true)?;
        ensure!(
            index.write_tree()? == staged,
            "staging area changed during review"
        );
        index.read_tree(&target)?;
        index.write()?;
        update.commit()?;
        Ok(id.to_string())
    }

    /// Accept ordinary file changes only. Validate the whole patch before any
    /// writes, then apply to the working directory without staging the result.
    pub fn apply(&self, task: &str, agent: &str, patch: &str) -> Result<()> {
        ensure!(
            !patch.is_empty() && patch.len() <= MAX_DIFF && !patch.contains('\0'),
            "empty, binary or oversized patch"
        );
        let slot = self.agent(task, agent)?;
        let repo = &slot.repo;
        let root = repo.workdir().context("not a worktree")?;
        let diff = Diff::from_buffer(patch.as_bytes()).context("expected a Git unified diff")?;
        ensure!(diff.deltas().len() > 0, "empty patch");
        for delta in diff.deltas() {
            let path = validate_delta(root, &delta)?;
            ensure!(
                !repo.status_should_ignore(path)?,
                "refusing edits to ignored files"
            );
        }
        let mut opts = ApplyOptions::new();
        opts.check(true);
        repo.apply(&diff, ApplyLocation::WorkDir, Some(&mut opts))?;
        repo.apply(&diff, ApplyLocation::WorkDir, None)?;
        Ok(())
    }
}
