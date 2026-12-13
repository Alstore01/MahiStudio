use std::{path::Path, process::Command};

use anyhow::{Result, ensure};

use crate::MAX_TIMEOUT;

pub fn command(stage: &Path, program: &str, args: &[String]) -> Result<Command> {
    let mut cmd = Command::new("/usr/bin/bwrap");
    cmd.current_dir("/").env_clear().args([
        "--unshare-all",
        "--unshare-user",
        "--disable-userns",
        "--assert-userns-disabled",
        "--new-session",
        "--die-with-parent",
        "--cap-drop",
        "ALL",
        "--hostname",
        "mahi",
        "--clearenv",
        "--proc",
        "/proc",
        "--remount-ro",
        "/proc",
        "--dev",
        "/dev",
        "--size",
        "1073741824",
        "--tmpfs",
        "/tmp",
        "--dir",
        "/tmp/home",
        "--dir",
        "/tmp/cargo",
        "--ro-bind",
        "/usr/bin",
        "/usr/bin",
        "--ro-bind",
        "/usr/lib",
        "/usr/lib",
        "--symlink",
        "usr/bin",
        "/bin",
        "--symlink",
        "usr/lib",
        "/lib",
    ]);
    for path in [
        "/usr/lib64",
        "/usr/include",
        "/usr/libexec",
        "/usr/share/pkgconfig",
    ] {
        if Path::new(path).exists() {
            cmd.args(["--ro-bind", path, path]);
        }
    }
    if Path::new("/lib64").exists() {
        cmd.args(["--ro-bind", "/lib64", "/lib64"]);
    }

    // Bypass rustup proxies so no rustup settings, downloads or user bin
    // directories are needed. Use the distribution toolchain if installed.
    if let Some(home) = dirs::home_dir() {
        let toolchain = home.join(".rustup/toolchains").join(format!(
            "stable-{}-unknown-linux-gnu",
            std::env::consts::ARCH
        ));
        if toolchain.join("bin/rustc").is_file() {
            for dir in ["bin", "lib"] {
                let source = toolchain.join(dir);
                ensure!(!source.is_symlink(), "unexpected toolchain symlink");
                cmd.arg("--ro-bind").arg(source).arg(format!("/rust/{dir}"));
            }
        }
    }
    for dir in ["cache", "index"] {
        let src = stage.join("registry").join(dir);
        if src.is_dir() {
            cmd.arg("--ro-bind")
                .arg(src)
                .arg(format!("/tmp/cargo/registry/{dir}"));
        }
    }
    for (key, value) in [
        ("PATH", "/rust/bin:/usr/bin:/bin"),
        ("HOME", "/tmp/home"),
        ("LANG", "C"),
        ("CARGO_HOME", "/tmp/cargo"),
        ("CARGO_NET_OFFLINE", "true"),
        ("CARGO_BUILD_JOBS", "2"),
        ("CARGO_INCREMENTAL", "0"),
        ("CARGO_PROFILE_DEV_DEBUG", "0"),
    ] {
        cmd.args(["--setenv", key, value]);
    }
    // No host path is bound writable. The kernel discards the overlay and
    // tmpfs when the private mount namespace goes away.
    cmd.arg("--overlay-src")
        .arg(stage.join("workspace"))
        .args([
            "--tmp-overlay",
            "/workspace",
            "--chdir",
            "/workspace",
            "--remount-ro",
            "/",
            "--",
            "/usr/bin/prlimit",
            "--core=0",
            "--nproc=128",
            "--nofile=512",
            "--as=4294967296",
            "--fsize=268435456",
            "--",
            "/usr/bin/timeout",
            "--foreground",
            "--kill-after=1s",
        ])
        .arg(format!("{}s", MAX_TIMEOUT.as_secs()))
        .arg(program)
        .args(args);
    Ok(cmd)
}
