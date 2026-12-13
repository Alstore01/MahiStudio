//! All process execution goes through the disposable sandbox.
pub mod skills;
use anyhow::{Context, Result, ensure};
use mahistudio_protocol::{MAX_CONTEXT, SystemFact};
use mahistudio_sandbox::Sandbox;
use portable_pty::{CommandBuilder, PtySize};
use regex::Regex;
use std::{
    io::{self, Read, Write},
    path::{Component, Path},
    sync::LazyLock,
    time::Duration,
};

static PRIVATE_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(?:-----END [A-Z ]*PRIVATE KEY-----|$)")
        .unwrap()
});
static CREDENTIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:\b(?:authorization|api[_-]?key|access[_-]?key|[a-z0-9_]*token|password|secret|client[_-]?secret)\b["']?\s*[:=]\s*[^\r\n]+|\bbearer\s+[a-zA-Z0-9._~+/=-]+|\b(?:mahi-rtr-|sk-|ghp_|github_pat_|glpat-|AKIA|AIza)[a-zA-Z0-9_\-]{12,})"#).unwrap()
});

pub fn redact(text: &str) -> String {
    CREDENTIAL
        .replace_all(&PRIVATE_BLOCK.replace_all(text, "[REDACTED]"), "[REDACTED]")
        .into_owned()
}
pub fn clip(text: &str, max: usize) -> &str {
    &text[..text.floor_char_boundary(max)]
}
fn allowed(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    !n.starts_with('.')
        && !n.contains(".env")
        && !n.starts_with("credentials.")
        && !n.starts_with("secrets.")
        && !matches!(
            n.as_str(),
            "target"
                | "node_modules"
                | "credentials"
                | "id_rsa"
                | "id_ed25519"
                | "secrets"
                | "cookies"
                | "id_ecdsa"
                | "id_dsa"
                | "kubeconfig"
        )
        && ![
            ".pem", ".p12", ".pfx", ".key", ".db", ".sqlite", ".sqlite3", ".kdbx", ".db-wal",
            ".db-shm", ".env",
        ]
        .iter()
        .any(|s| n.ends_with(s))
}
fn source(root: &Path, relative: &Path) -> Result<String> {
    ensure!(!relative.as_os_str().is_empty(), "pilih berkas");
    let mut path = root.canonicalize()?;
    for part in relative.components() {
        let Component::Normal(name) = part else {
            anyhow::bail!("path di luar proyek")
        };
        ensure!(name.to_str().is_some_and(allowed), "berkas privat diblokir");
        path.push(name);
        ensure!(!path.symlink_metadata()?.is_symlink(), "symlink diblokir");
    }
    let meta = path.metadata()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(meta.nlink() == 1, "hard link diblokir");
    }
    ensure!(
        meta.is_file() && meta.len() <= 1024 * 1024,
        "berkas melebihi batas 1 MiB"
    );
    let content = std::fs::read_to_string(&path)?;
    ensure!(!content.contains('\0'), "berkas biner");
    ensure!(
        !PRIVATE_BLOCK.is_match(&content),
        "berkas berisi kunci privat diblokir"
    );
    Ok(content)
}

/// The smallest enclosing Rust item, or bounded surrounding lines.
pub fn slice(root: &Path, file: &Path, line: usize) -> Result<String> {
    let code = source(root, file)?;
    let lines: Vec<_> = code.lines().collect();
    ensure!((1..=lines.len()).contains(&line), "nomor baris tidak ada");
    let mut span = line.saturating_sub(5)..(line + 4).min(lines.len());
    if file.extension().is_some_and(|e| e == "rs") {
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&tree_sitter_rust::LANGUAGE.into())?;
        let tree = parser.parse(&code, None).context("AST gagal dibaca")?;
        let p = tree_sitter::Point::new(
            line - 1,
            lines[line - 1]
                .len()
                .saturating_sub(lines[line - 1].trim_start().len()),
        );
        let mut node = tree.root_node().descendant_for_point_range(p, p);
        while let Some(item) = node {
            if matches!(
                item.kind(),
                "function_item" | "struct_item" | "enum_item" | "trait_item" | "const_item"
            ) {
                if item.byte_range().len() <= MAX_CONTEXT - 256 {
                    span =
                        item.start_position().row..(item.end_position().row + 1).min(lines.len());
                }
                break;
            }
            node = item.parent();
        }
    }
    let snippet = format!(
        "{}:{}\n{}",
        file.display(),
        span.start + 1,
        lines[span].join("\n")
    );
    Ok(clip(&redact(&snippet), MAX_CONTEXT).into())
}

pub fn search(root: &Path, query: &str) -> Result<Vec<String>> {
    ensure!(
        !query.is_empty() && query.len() <= 256,
        "kata kunci tidak valid"
    );
    let mut hits = Vec::new();
    let root = root.canonicalize()?;
    let walk = ignore::WalkBuilder::new(&root)
        .follow_links(false)
        .git_global(false)
        .filter_entry(|e| e.depth() == 0 || e.file_name().to_str().is_some_and(allowed))
        .build();
    for entry in walk
        .flatten()
        .filter(|e| e.file_type().is_some_and(|t| t.is_file()))
    {
        let file = entry.path().strip_prefix(&root)?;
        let Ok(text) = source(&root, file) else {
            continue;
        };
        for (i, s) in text.lines().enumerate().filter(|(_, s)| s.contains(query)) {
            hits.push(format!(
                "{}:{} {}",
                file.display(),
                i + 1,
                clip(&redact(s), 180)
            ));
            if hits.len() >= 32 {
                return Ok(hits);
            }
        }
    }
    Ok(hits)
}

pub fn verify(root: &Path) -> Result<Vec<SystemFact>> {
    ensure!(
        root.join("Cargo.toml").is_file(),
        "verifikasi otomatis membutuhkan proyek Cargo"
    );
    let sandbox = Sandbox::new(root)?;
    let mut facts = vec![];
    for name in ["check", "clippy", "test"] {
        let mut args = vec![
            name.into(),
            "--offline".into(),
            "--workspace".into(),
            "--quiet".into(),
            "-j1".into(),
        ];
        if name == "clippy" {
            args.extend(["--".into(), "-Dwarnings".into()]);
        }
        let result = sandbox.run("cargo", &args, &[], Duration::from_secs(180))?;
        let detail = if result.timed_out {
            "timeout".into()
        } else if result.success {
            result
                .stdout
                .lines()
                .filter(|s| s.starts_with("test result:"))
                .take(3)
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            format!("{}\n{}", result.stderr, result.stdout)
        };
        facts.push(SystemFact {
            check: format!("cargo {name}"),
            ok: result.success,
            detail: clip(&redact(detail.trim()), 1024).to_string(),
        });
        if !result.success {
            break;
        }
    }
    Ok(facts)
}

/// PTY uses the very same launcher as noninteractive commands. No shell interpolation.
pub fn terminal(root: &Path, program: &str, args: &[String]) -> Result<u32> {
    let sandbox = Sandbox::new(root)?;
    let command = sandbox.command(program, args)?;
    let mut cmd = CommandBuilder::new(command.get_program());
    cmd.env_clear();
    cmd.args(command.get_args());
    let pair = portable_pty::native_pty_system().openpty(PtySize::default())?;
    let mut child = pair.slave.spawn_command(cmd)?;
    drop(pair.slave);
    let mut input = pair.master.take_writer()?;
    let mut output = pair.master.try_clone_reader()?;
    std::thread::spawn(move || {
        let _ = io::copy(&mut io::stdin(), &mut input);
        let _ = input.write_all(&[4]);
    });
    let mut chunk = [0; 4096];
    let mut stdout = io::stdout();
    while let Ok(n) = output.read(&mut chunk) {
        if n == 0 {
            break;
        }
        stdout.write_all(&chunk[..n])?;
        stdout.flush()?;
    }
    Ok(child.wait()?.exit_code())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remove_secrets() {
        assert_eq!(redact("mahi-rtr-fakecredential123"), "[REDACTED]");
        let text = "API_KEY='fake-test-value'\nhello\nAuthorization: Bearer test-value\n-----BEGIN PRIVATE KEY-----\nnope\n-----END PRIVATE KEY-----";
        assert_eq!(redact(text), "[REDACTED]\nhello\n[REDACTED]\n[REDACTED]");
    }
    #[test]
    fn minimal_context_and_private_files() -> Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path();
        std::fs::write(
            p.join("item.rs"),
            "fn first(){}\nfn second() {\n   let x=7;\n}\nfn last(){}",
        )?;
        std::fs::write(p.join(".env"), "let x=7;")?;
        let s = slice(p, Path::new("item.rs"), 3)?;
        assert!(s.contains("second") && !s.contains("first") && !s.contains("last"));
        assert_eq!(search(p, "x=7")?.len(), 1);
        assert!(slice(p, Path::new("../item.rs"), 1).is_err());
        assert!(slice(p, Path::new(".env"), 1).is_err());
        Ok(())
    }
}
