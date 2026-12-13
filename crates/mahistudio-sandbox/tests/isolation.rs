#![cfg(target_os = "linux")]

use anyhow::Result;
use mahistudio_sandbox::{OUTPUT_LIMIT, Sandbox};
use std::{
    fs,
    os::unix::fs::symlink,
    time::{Duration, Instant},
};
use tempfile::tempdir;

const SHORT: Duration = Duration::from_secs(5);

#[test]
fn private_files_are_omitted_and_writes_do_not_persist() -> Result<()> {
    let root = tempdir()?;
    let path = root.path();
    fs::create_dir_all(path.join("src/.git"))?;
    fs::create_dir(path.join(".cargo"))?;
    fs::write(path.join(".cargo/config.toml"), "local fixture")?;
    fs::write(path.join("src/.env.local"), "fixture")?;
    fs::write(path.join("src/.git/config"), "fixture")?;
    fs::write(path.join("src/demo.key"), "fixture")?;
    fs::write(path.join("visible"), "original")?;
    symlink("src/.env.local", path.join("shortcut"))?;
    symlink("src/.git", path.join("alias"))?;
    fs::hard_link(path.join("src/.env.local"), path.join("another"))?;

    let sandbox = Sandbox::new(path)?;
    let script = r#"
        for item in src/.env.local src/demo.key src/.git .cargo shortcut alias another /home /run /etc; do
            test ! -e "$item"
        done
        test "$HOME" = /tmp/home
        test "$CARGO_HOME" = /tmp/cargo
        test "$CARGO_NET_OFFLINE" = true
        test -z "${CARGO_REGISTRY_TOKEN-}${SSH_AUTH_SOCK-}${DBUS_SESSION_BUS_ADDRESS-}"
        test "$(wc -l </proc/self/net/dev)" -le 3
        printf modified >visible
        printf scratch >new
        cat
    "#;
    let output = sandbox.run("sh", &["-ec".into(), script.into()], b"hello", SHORT)?;
    assert!(output.success, "{output:?}");
    assert_eq!(output.stdout, "hello");
    assert_eq!(fs::read_to_string(path.join("visible"))?, "original");
    assert!(!path.join("new").exists());
    let again = sandbox.run("cat", &["visible".into()], &[], SHORT)?;
    assert_eq!(again.stdout, "original");
    Ok(())
}

#[test]
fn output_and_descendant_lifetimes_are_bounded() -> Result<()> {
    let root = tempdir()?;
    let sandbox = Sandbox::new(root.path())?;
    let flood = sandbox.run(
        "sh",
        &[
            "-c".into(),
            "head -c 200000 /dev/zero; head -c 200000 /dev/zero >&2".into(),
        ],
        &[],
        SHORT,
    )?;
    assert!(flood.success && flood.truncated, "{:?}", flood.code);
    assert_eq!(flood.stdout.len(), OUTPUT_LIMIT);
    assert_eq!(flood.stderr.len(), OUTPUT_LIMIT);

    // Both children retain the output pipes. A surviving child would delay
    // joining the readers, and the full stdin pipe would block the writer.
    let start = Instant::now();
    let report = sandbox.run(
        "sh",
        &["-c".into(), "sleep 9 & sleep 9; wait".into()],
        &vec![0; 512 * 1024],
        Duration::from_millis(120),
    )?;
    assert!(report.timed_out && !report.success, "{report:?}");
    assert!(start.elapsed() < Duration::from_secs(4));
    Ok(())
}

#[test]
fn cargo_checks_builds_and_tests_with_an_offline_dependency() -> Result<()> {
    let root = tempdir()?;
    let path = root.path();
    fs::create_dir(path.join("src"))?;
    fs::write(
        path.join("Cargo.toml"),
        r#"
        [package]
        name = "fixture"
        version = "0.1.0"
        edition = "2024"

        [dependencies]
        anyhow = "1"
    "#,
    )?;
    fs::write(
        path.join("src/lib.rs"),
        r#"
        pub fn message() -> anyhow::Result<&'static str> { Ok("local") }
        #[test]
        fn local_message() { assert_eq!(message().unwrap(), "local"); }
    "#,
    )?;
    let sandbox = Sandbox::new(path)?;
    for action in ["check", "build", "clippy", "test"] {
        let report = sandbox.run(
            "cargo",
            &[action.into(), "--offline".into()],
            &[],
            Duration::from_secs(45),
        )?;
        assert!(report.success, "{action}: {report:?}");
        if action == "test" {
            assert!(report.stdout.contains("1 passed"));
        }
    }
    assert!(!path.join("target").exists());
    assert!(!path.join("Cargo.lock").exists());
    Ok(())
}

#[test]
fn workspace_path_cannot_be_a_symlink() -> Result<()> {
    let root = tempdir()?;
    symlink(root.path(), root.path().join("alias"))?;
    assert!(Sandbox::new(&root.path().join("alias")).is_err());
    Ok(())
}
