//! Disposable execution of local verification tools. Linux requires bubblewrap
//! with user namespaces, tmpfs overlays and nested user namespace disabling.
//! Unsupported hosts never fall back to executing a command directly.

use std::{
    io::{self, Read, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod snapshot;

pub const OUTPUT_LIMIT: usize = 64 * 1024;
pub const MAX_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub stdout: String,
    pub stderr: String,
    pub success: bool,
    pub code: Option<i32>,
    pub timed_out: bool,
    pub truncated: bool,
}

#[derive(Debug)]
pub struct Sandbox {
    #[cfg(target_os = "linux")]
    snapshot: tempfile::TempDir,
}

impl Sandbox {
    /// Capture the input tree once. Every invocation starts from that same
    /// snapshot and discards all modifications on exit.
    pub fn new(root: &Path) -> Result<Self> {
        #[cfg(target_os = "linux")]
        {
            let sandbox = Self {
                snapshot: snapshot::create(root)?,
            };
            let probe = sandbox.run("/usr/bin/true", &[], &[], Duration::from_secs(5))?;
            ensure!(
                probe.success,
                "sandbox unavailable: {}",
                probe.stderr.trim()
            );
            Ok(sandbox)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = root;
            anyhow::bail!("sandbox unavailable on this operating system")
        }
    }

    /// For PTY use. Keep self alive until the process exits. The caller owns
    /// stream limits and cancellation. A five-minute hard limit still applies.
    pub fn command(&self, program: &str, args: &[String]) -> Result<Command> {
        ensure!(!program.is_empty(), "empty sandbox program");
        #[cfg(target_os = "linux")]
        {
            linux::command(self.snapshot.path(), program, args)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = args;
            anyhow::bail!("sandbox unavailable on this operating system")
        }
    }

    pub fn run(
        &self,
        program: &str,
        args: &[String],
        stdin: &[u8],
        timeout: Duration,
    ) -> Result<Report> {
        ensure!(!timeout.is_zero(), "zero timeout");
        ensure!(stdin.len() <= 4 * 1024 * 1024, "stdin exceeds 4 MiB");
        let mut child = self
            .command(program, args)?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("starting isolated process")?;
        let start = Instant::now();
        let mut input = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();

        thread::scope(|scope| {
            // Drain both pipes even after reaching the capture limit. Feed the
            // input independently so a blocked writer cannot prevent timeout.
            let out = scope.spawn(move || capture(stdout));
            let err = scope.spawn(move || capture(stderr));
            let write = scope.spawn(move || input.write_all(stdin));
            let (status, timed_out) = loop {
                match child.try_wait() {
                    Ok(Some(status)) => break (status, false),
                    Ok(None) if start.elapsed() < timeout.min(MAX_TIMEOUT) => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    result => {
                        // bubblewrap --die-with-parent tears down PID 1, which
                        // also terminates descendants in the PID namespace.
                        let _ = child.kill();
                        let status = child.wait()?;
                        result?;
                        break (status, true);
                    }
                }
            };
            if let Err(error) = write.join().unwrap()
                && error.kind() != io::ErrorKind::BrokenPipe
                && !timed_out
            {
                return Err(error.into());
            }
            let (stdout, out_cut) = out.join().unwrap()?;
            let (stderr, err_cut) = err.join().unwrap()?;
            Ok(Report {
                stdout,
                stderr,
                code: status.code(),
                success: status.success() && !timed_out,
                timed_out,
                truncated: out_cut || err_cut,
            })
        })
    }
}

fn capture(mut stream: impl Read) -> io::Result<(String, bool)> {
    let mut data = Vec::new();
    stream
        .by_ref()
        .take(OUTPUT_LIMIT as u64)
        .read_to_end(&mut data)?;
    let discarded = io::copy(&mut stream, &mut io::sink())?;
    let mut text = String::from_utf8_lossy(&data).into_owned();
    let truncated = discarded != 0 || text.len() > OUTPUT_LIMIT;
    text.truncate(text.floor_char_boundary(OUTPUT_LIMIT));
    Ok((text, truncated))
}
