use anyhow::Result;
use git2::{Repository, Signature, Status};
use mahistudio_worktrees::Workspace;
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
};
use tempfile::TempDir;

fn fixture() -> Result<(TempDir, Workspace)> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let repo = Repository::init(root)?;
    fs::write(root.join("lib.rs"), "before\n")?;
    fs::write(root.join(".gitignore"), "build/\nignored.*\n")?;
    let mut idx = repo.index()?;
    idx.add_path(Path::new("lib.rs"))?;
    idx.add_path(Path::new(".gitignore"))?;
    idx.write()?;
    let sig = Signature::now("Test", "test@localhost")?;
    let tree = repo.find_tree(idx.write_tree()?)?;
    repo.commit(Some("HEAD"), &sig, &sig, "initial", &tree, &[])?;
    let workspace = Workspace::open(root)?;
    Ok((dir, workspace))
}

fn stage(repo: &Repository, name: &str) -> Result<()> {
    let mut index = repo.index()?;
    index.add_path(Path::new(name))?;
    index.write()?;
    Ok(())
}

#[test]
fn parallel_worktrees_share_only_the_committed_baseline() -> Result<()> {
    let (dir, ws) = fixture()?;
    let root = dir.path();
    let main = Repository::open(root)?;
    let tip = main.head()?.target();
    fs::write(root.join("lib.rs"), "owner changes\n")?;
    stage(&main, "lib.rs")?;
    fs::write(root.join("lib.rs"), "owner unstaged\n")?;
    let previous = fs::read(main.path().join("index"))?;
    let handles = ["alpha", "beta"].map(|agent| {
        let ws = ws.clone();
        thread::spawn(move || -> Result<PathBuf> {
            let path = ws.create("pair", agent)?;
            assert_eq!(fs::read_to_string(path.join("lib.rs"))?, "before\n");
            fs::write(path.join("lib.rs"), format!("{agent}\n"))?;
            let linked = Repository::open(&path)?;
            assert!(linked.is_worktree());
            assert_eq!(
                linked.head()?.shorthand(),
                Some(format!("mahistudio/pair/{agent}").as_str())
            );
            assert_eq!(ws.create("pair", agent)?, path);
            assert_eq!(ws.path("pair", agent)?, path);
            assert!(ws.diff("pair", agent)?.contains(&format!("+{agent}")));
            Ok(path)
        })
    });
    let [first, second] = handles.map(|h| h.join().expect("agent did not panic").unwrap());
    assert_ne!(first, second);
    assert_eq!(fs::read_to_string(first.join("lib.rs"))?, "alpha\n");
    assert_eq!(fs::read_to_string(second.join("lib.rs"))?, "beta\n");
    assert_eq!(fs::read_to_string(root.join("lib.rs"))?, "owner unstaged\n");
    assert_eq!(fs::read(main.path().join("index"))?, previous);
    assert_eq!(main.head()?.target(), tip);
    assert_eq!(main.worktrees()?.len(), 2);
    assert!(
        Repository::open(root)?
            .status_should_ignore(Path::new(".mahistudio/worktrees/pair/alpha/lib.rs"))?
    );
    let excludes = fs::read_to_string(main.path().join("info/exclude"))?;
    assert_eq!(excludes.matches("/.mahistudio/").count(), 1);
    Ok(())
}

#[test]
fn restores_staged_and_untracked_without_touching_ignored_files() -> Result<()> {
    let (_dir, ws) = fixture()?;
    let path = ws.create("task", "agent")?;
    let repo = Repository::open(&path)?;
    let tip = repo.head()?.target();
    fs::write(path.join("lib.rs"), "staged\n")?;
    stage(&repo, "lib.rs")?;
    fs::write(path.join("lib.rs"), "unstaged\n")?;
    fs::create_dir(path.join("src"))?;
    fs::write(path.join("src/new.rs"), b"\0\x01\xff")?;
    let before = fs::read(repo.path().join("index"))?;
    let id = ws.snapshot("task", "agent")?;
    assert_eq!(fs::read(repo.path().join("index"))?, before);
    fs::remove_file(path.join("lib.rs"))?;
    fs::remove_file(path.join("src/new.rs"))?;
    fs::write(path.join("src/created.rs"), "extra")?;
    fs::write(path.join("extra.txt"), "extra")?;
    stage(&repo, "extra.txt")?;
    fs::write(path.join("ignored.tmp"), "private")?;
    fs::write(path.join(".env"), "PRIVATE=do-not-send")?;
    assert!(!ws.diff("task", "agent")?.contains("PRIVATE"));
    ws.restore("task", "agent", &id)?;
    assert_eq!(fs::read_to_string(path.join("lib.rs"))?, "unstaged\n");
    assert_eq!(fs::read(path.join("src/new.rs"))?, b"\0\x01\xff");
    assert!(!path.join("src/created.rs").exists());
    assert!(!path.join("extra.txt").exists());
    assert_eq!(fs::read_to_string(path.join("ignored.tmp"))?, "private");
    assert_eq!(
        fs::read_to_string(path.join(".env"))?,
        "PRIVATE=do-not-send"
    );
    let after = Repository::open(&path)?;
    let staged = after.index()?.get_path(Path::new("lib.rs"), 0).unwrap().id;
    assert_eq!(after.find_blob(staged)?.content(), b"staged\n");
    assert_eq!(after.status_file(Path::new("src/new.rs"))?, Status::WT_NEW);
    assert_eq!(after.head()?.target(), tip);
    Ok(())
}

#[test]
fn transfer_delta_and_reject_foreign_checkpoint_or_invalid_patch() -> Result<()> {
    let (_dir, ws) = fixture()?;
    let writer = ws.create("task", "dev")?;
    let reviewer = ws.create("task", "critic")?;
    fs::write(writer.join("lib.rs"), "after\n")?;
    fs::write(writer.join("new.rs"), "new file\n")?;
    let delta = ws.diff("task", "dev")?;
    assert!(delta.contains("-before\n+after\n"));
    assert!(delta.contains("+new file\n"));
    let id = ws.snapshot("task", "dev")?;
    assert!(ws.restore("task", "critic", &id).is_err());
    let baseline = ws.snapshot("task", "critic")?;
    assert!(
        ws.apply("task", "critic", &delta.replace("-before", "-wrong"))
            .is_err()
    );
    assert_eq!(fs::read_to_string(reviewer.join("lib.rs"))?, "before\n");
    assert!(!reviewer.join("new.rs").exists());
    ws.apply("task", "critic", &delta)?;
    assert_eq!(ws.diff("task", "critic")?, delta);
    ws.restore("task", "critic", &baseline)?;
    assert!(ws.diff("task", "critic")?.is_empty());
    assert_eq!(ws.diff("task", "dev")?, delta);
    Ok(())
}

#[test]
fn rejects_unsafe_names_and_existing_nonworktree_directories() -> Result<()> {
    let (dir, ws) = fixture()?;
    for bad in [
        "", ".", "..", "a/b", "one\\two", "a b", ".git", "NUL", "a.lock", "x:zone",
    ] {
        assert!(ws.create(bad, "agent").is_err(), "accepted {bad}");
        assert!(ws.create("task", bad).is_err(), "accepted {bad}");
    }
    let target = dir.path().join(".mahistudio/worktrees/task/agent");
    fs::create_dir_all(&target)?;
    fs::write(target.join("personal"), "keep")?;
    assert!(ws.create("task", "agent").is_err());
    assert_eq!(fs::read_to_string(target.join("personal"))?, "keep");
    Ok(())
}

#[cfg(unix)]
#[test]
fn rejects_linked_directories_and_linked_patch_destinations() -> Result<()> {
    use std::os::unix::fs::symlink;
    let (dir, ws) = fixture()?;
    let other = tempfile::tempdir()?;
    let base = dir.path().join(".mahistudio");
    symlink(other.path(), &base)?;
    assert!(ws.create("task", "agent").is_err());
    assert!(!other.path().join("worktrees").exists());
    fs::remove_file(&base)?;
    let path = ws.create("task", "agent")?;
    let baseline = ws.snapshot("task", "agent")?;
    fs::write(other.path().join("secret"), "untouched")?;
    symlink(other.path(), path.join("outside"))?;
    let patch = "diff --git a/outside/new b/outside/new\nnew file mode 100644\n--- /dev/null\n+++ b/outside/new\n@@ -0,0 +1 @@\n+data\n";
    assert!(ws.apply("task", "agent", patch).is_err());
    assert!(!other.path().join("new").exists());
    fs::remove_file(path.join("lib.rs"))?;
    symlink(other.path().join("secret"), path.join("lib.rs"))?;
    assert!(ws.snapshot("task", "agent").is_err());
    assert!(ws.restore("task", "agent", &baseline).is_err());
    assert_eq!(
        fs::read_to_string(other.path().join("secret"))?,
        "untouched"
    );
    Ok(())
}

#[test]
fn accept_publishes_the_exact_review_only_to_agent_branch() -> Result<()> {
    let (dir, ws) = fixture()?;
    let main = Repository::open(dir.path())?;
    let main_head = main.head()?.peel_to_commit()?.id();
    let writer = ws.create("job", "writer")?;
    ws.create("job", "reader")?;
    assert_eq!(ws.base("job", "reader")?, ws.base("job", "writer")?);
    fs::write(dir.path().join("lib.rs"), "owner local\n")?;
    stage(&main, "lib.rs")?;
    let idx = fs::read(main.path().join("index"))?;
    let checkpoint = ws.snapshot("job", "writer")?;
    fs::write(writer.join("lib.rs"), "reviewed\n")?;
    fs::write(writer.join("new.txt"), "a new file\n")?;
    let diff = ws.diff("job", "writer")?;
    let short = diff.split("diff --git a/new.txt").next().unwrap();
    assert_ne!(short, diff);
    assert!(
        ws.accept_at("job", "writer", &"0".repeat(40), &diff)
            .is_err()
    );
    assert!(ws.accept("job", "writer", short).is_err());
    assert!(ws.accept("job", "writer", "").is_err());
    fs::write(writer.join("lib.rs"), "later\n")?;
    assert!(ws.accept("job", "writer", &diff).is_err());
    assert_eq!(ws.base("job", "writer")?, main_head.to_string());
    fs::write(writer.join("lib.rs"), "reviewed\n")?;
    let id = ws.accept("job", "writer", &diff)?;
    assert_eq!(ws.base("job", "writer")?, id);
    assert_eq!(ws.base("job", "reader")?, main_head.to_string());
    assert!(ws.diff("job", "writer")?.is_empty());
    assert!(ws.restore("job", "writer", &checkpoint).is_err());
    assert_eq!(main.head()?.target(), Some(main_head));
    let commit = main
        .find_reference("refs/heads/mahistudio/job/writer")?
        .peel_to_commit()?;
    assert_eq!(commit.id().to_string(), id);
    assert_eq!(commit.parent_id(0)?, main_head);
    assert_eq!(
        main.find_blob(commit.tree()?.get_path(Path::new("lib.rs"))?.id())?
            .content(),
        b"reviewed\n"
    );
    assert_eq!(fs::read(main.path().join("index"))?, idx);
    assert_eq!(fs::read(dir.path().join("lib.rs"))?, b"owner local\n");
    assert!(!dir.path().join("new.txt").exists());
    Ok(())
}

#[test]
fn rejects_binary_excessive_and_private_changes() -> Result<()> {
    let (_dir, ws) = fixture()?;
    let writer = ws.create("job", "writer")?;
    fs::write(writer.join("lib.rs"), "updated\n")?;
    let reviewed = ws.diff("job", "writer")?;
    for (name, data) in [
        ("private.pem", b"sensitive".to_vec()),
        ("blob.dat", vec![0, 1, 2]),
        ("large.txt", vec![b'A'; 1024 * 1024]),
    ] {
        fs::write(writer.join(name), data)?;
        assert!(ws.diff("job", "writer").is_err(), "allowed {name}");
        assert!(ws.accept("job", "writer", &reviewed).is_err());
        fs::remove_file(writer.join(name))?;
    }
    Ok(())
}

#[test]
fn agent_patch_without_index_header_applies_and_cannot_touch_metadata() -> Result<()> {
    let (_dir, ws) = fixture()?;
    let root = ws.create("pair", "coder")?;
    let patch =
        "diff --git a/lib.rs b/lib.rs\n--- a/lib.rs\n+++ b/lib.rs\n@@ -1 +1 @@\n-before\n+after\n";
    ws.apply("pair", "coder", patch)?;
    assert_eq!(fs::read_to_string(root.join("lib.rs"))?, "after\n");
    let add = "diff --git a/new b/new\nnew file mode 100644\n--- /dev/null\n+++ b/new\n@@ -0,0 +1 @@\n+data\n";
    for private in [
        ".env",
        ".env.local",
        ".ssh/key",
        ".git/config",
        ".mahistudio/config.toml",
        "../outside",
    ] {
        let disallowed = add
            .replace("a/new", &format!("a/{private}"))
            .replace("b/new", &format!("b/{private}"));
        assert!(ws.apply("pair", "coder", &disallowed).is_err());
    }
    assert!(!root.join("../outside").exists());
    assert!(!root.join(".env").exists());
    Ok(())
}
