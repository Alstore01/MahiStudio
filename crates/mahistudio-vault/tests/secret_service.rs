//! Exercise the real Linux Secret Service without touching the desktop user's session.
#![cfg(target_os = "linux")]

use std::env;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

use anyhow::{Result, ensure};
use mahistudio_vault::Vault;
use sha2::{Digest, Sha256};
use tempfile::tempdir;

fn child(test: &str, private_bus: bool) -> Result<()> {
    let home = tempdir()?;
    fs::set_permissions(home.path(), fs::Permissions::from_mode(0o700))?;
    let exe = env::current_exe()?;
    let mut child = if private_bus {
        let mut session = Command::new("dbus-run-session");
        session.arg("--").arg(exe);
        session
    } else {
        Command::new(exe)
    };
    child
        .current_dir(home.path())
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", home.path())
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("XDG_RUNTIME_DIR", home.path())
        .env("MAHI_VAULT_TEST_CHILD", test)
        .args(["--exact", test, "--include-ignored"]);
    if !private_bus {
        child.env(
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/missing/mahi-test-bus",
        );
    }
    ensure!(
        child.status()?.success(),
        "Secret Service test process failed"
    );
    Ok(())
}

#[test]
fn unavailable_keyring_fails_closed() -> Result<()> {
    if env::var("MAHI_VAULT_TEST_CHILD").as_deref() != Ok("unavailable_keyring_fails_closed") {
        return child("unavailable_keyring_fails_closed", false);
    }
    let project = tempdir()?;
    assert!(Vault::open(project.path()).is_err());
    assert!(fs::read_dir(project.path())?.next().is_none());
    Ok(())
}

#[test]
#[ignore = "needs dbus-run-session and gnome-keyring-daemon"]
fn native_credential_roundtrip() -> Result<()> {
    if env::var("MAHI_VAULT_TEST_CHILD").as_deref() != Ok("native_credential_roundtrip") {
        return child("native_credential_roundtrip", true);
    }
    let mut daemon = Command::new("gnome-keyring-daemon")
        .args(["--components=secrets", "--unlock", "--daemonize"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    daemon
        .stdin
        .take()
        .unwrap()
        .write_all(b"disposable-test-login")?;
    ensure!(daemon.wait()?.success(), "Cannot start test keyring");
    let project = tempdir()?;
    let root = project.path().canonicalize()?;
    let vault = Vault::open(&root)?;
    assert!(vault.path().starts_with(env::current_dir()?));
    vault.append("m1", "agent", "audit", "one event")?;
    let synthetic = "test credential for the private DBus session";
    vault.set_secret("test-provider", synthetic)?;
    drop(vault);

    let reopened = Vault::open(&root)?;
    assert_eq!(reopened.recent("m1", 1)?[0].body, "one event");
    assert_eq!(reopened.get_secret("test-provider")?.as_str(), synthetic);
    reopened.delete_secret("test-provider")?;
    assert!(reopened.get_secret("test-provider").is_err());
    let db = reopened.path().to_owned();
    drop(reopened);

    let scope = hex::encode(Sha256::digest(root.as_os_str().as_encoded_bytes()));
    let key = keyring::Entry::new("MahiStudio", &format!("vault-{scope}"))?;
    key.delete_credential()?;
    assert!(Vault::open(&root).is_err());
    assert!(matches!(key.get_secret(), Err(keyring::Error::NoEntry)));
    assert!(db.is_file());
    assert!(fs::read_dir(&root)?.next().is_none());
    Ok(())
}
