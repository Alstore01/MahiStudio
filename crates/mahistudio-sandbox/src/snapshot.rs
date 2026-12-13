use std::{
    collections::HashSet,
    fs::{self, File, Permissions},
    io::{self, Read},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, PermissionsExt},
    },
    path::Path,
};

use anyhow::{Context, Result, ensure};
use rustix::fs::{CWD, Dir, Mode, OFlags, ResolveFlags, openat2};
use tempfile::TempDir;

const PUBLIC_INDEX: &str = "index.crates.io-1949cf8c6b5b557f";
const NO_LINKS: ResolveFlags = ResolveFlags::NO_SYMLINKS;
const READ_ONLY: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);

pub fn create(root: &Path) -> Result<TempDir> {
    let root = std::path::absolute(root)?;
    let source = directory(&root).context("opening workspace without following links")?;
    let stage = tempfile::Builder::new()
        .prefix("mahi-")
        .permissions(Permissions::from_mode(0o700))
        .tempdir_in("/tmp")?;
    let path = root.canonicalize()?;
    ensure!(
        !stage.path().starts_with(&path) && !dirs::home_dir().is_some_and(|p| p.starts_with(&path)),
        "choose a project directory"
    );
    let workspace = stage.path().join("workspace");
    let mut project = CopyBudget::new();
    project.copy(&source, &workspace, 0, Kind::Project)?;
    if project.dependencies {
        stage_registry(stage.path(), &workspace.join("Cargo.lock"))?;
    }
    Ok(stage)
}

fn directory(path: &Path) -> Result<File> {
    Ok(openat2(
        CWD,
        path,
        READ_ONLY | OFlags::DIRECTORY,
        Mode::empty(),
        NO_LINKS,
    )?
    .into())
}

// Never bind $CARGO_HOME. Stage only public crates.io archives and sparse
// metadata. In particular, never import credentials, config, binaries, private
// registry indexes, git checkouts, or already extracted sources.
fn stage_registry(stage: &Path, lockfile: &Path) -> Result<()> {
    let Some(home) = dirs::home_dir() else {
        return Ok(());
    };
    let registry = home.join(".cargo/registry");
    let mut remaining = CopyBudget::new();
    if lockfile.is_file() {
        // Locked workspaces need only these specific public archives and
        // sparse index records. Never use a manifest value as a file path.
        let lock = toml::from_str::<toml::Table>(&fs::read_to_string(lockfile)?)?;
        let mut names = HashSet::new();
        for package in lock
            .get("package")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            if package.get("source").and_then(|v| v.as_str())
                != Some("registry+https://github.com/rust-lang/crates.io-index")
            {
                continue;
            }
            if let (Some(name), Some(version)) = (
                package.get("name").and_then(|v| v.as_str()),
                package.get("version").and_then(|v| v.as_str()),
            ) {
                names.insert(name.to_ascii_lowercase());
                names.insert(format!("{name}-{version}.crate"));
            }
        }
        if names.is_empty() {
            return Ok(());
        }
        remaining.allowed = Some(names);
    }
    for (subdir, kind) in [("cache", Kind::Archive), ("index", Kind::Index)] {
        let relative = Path::new(subdir).join(PUBLIC_INDEX);
        let mut src = registry.join(&relative);
        let mut dest = stage.join("registry").join(&relative);
        if matches!(kind, Kind::Index) {
            src.push(".cache");
            dest.push(".cache");
        }
        if !src.try_exists()? {
            continue;
        }
        remaining.copy(&directory(&src)?, &dest, 0, kind)?;
        if matches!(kind, Kind::Index) {
            fs::write(
                dest.with_file_name("config.json"),
                br#"{"dl":"https://static.crates.io/crates"}"#,
            )?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Kind {
    Project,
    Archive,
    Index,
}

impl Kind {
    fn include(self, name: &str) -> bool {
        if name.starts_with('.') {
            return false;
        }
        let lowercase = name.to_ascii_lowercase();
        let name = lowercase.as_str();
        match self {
            Self::Archive => {
                name.strip_suffix(".crate").is_some_and(|s| s.contains('-'))
                    && name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
            }
            Self::Index => name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'),
            Self::Project => {
                !matches!(
                    name,
                    "target"
                        | "node_modules"
                        | "credentials"
                        | "secrets"
                        | "id_rsa"
                        | "id_ed25519"
                        | "id_ecdsa"
                        | "id_dsa"
                        | "kubeconfig"
                ) && !name.contains(".env")
                    && !name.starts_with("credentials.")
                    && !name.starts_with("secrets.")
                    && ![
                        ".pem", ".key", ".p12", ".pfx", ".kdbx", ".db", ".db-shm", ".db-wal",
                        ".sqlite", ".sqlite3",
                    ]
                    .iter()
                    .any(|suffix| name.ends_with(suffix))
            }
        }
    }
}

struct CopyBudget {
    entries: usize,
    bytes: u64,
    dependencies: bool,
    allowed: Option<HashSet<String>>,
}

impl CopyBudget {
    fn new() -> Self {
        Self {
            entries: 32_768,
            bytes: 256 * 1024 * 1024,
            dependencies: false,
            allowed: None,
        }
    }

    fn copy(&mut self, source: &File, dest: &Path, depth: u8, kind: Kind) -> Result<()> {
        ensure!(depth <= 64, "directory nesting limit exceeded");
        fs::create_dir_all(dest)?;
        for entry in Dir::read_from(source)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().to_str() else {
                continue;
            };
            if !kind.include(name) {
                continue;
            }
            self.entries = self
                .entries
                .checked_sub(1)
                .context("snapshot entry limit exceeded")?;

            // Pin every entry by directory descriptor, even if its name is
            // replaced while copying. Never follow a mount, link or special file.
            let flags = NO_LINKS | ResolveFlags::BENEATH | ResolveFlags::NO_XDEV;
            let fd = match openat2(
                source,
                name,
                OFlags::PATH | OFlags::CLOEXEC | OFlags::NOFOLLOW,
                Mode::empty(),
                flags,
            ) {
                Ok(fd) => File::from(fd),
                Err(rustix::io::Errno::XDEV) => continue,
                Err(error) => return Err(error.into()),
            };
            let meta = fd.metadata()?;
            if !meta.is_dir() && (!meta.is_file() || meta.nlink() != 1) {
                continue;
            }
            if meta.is_file() && self.allowed.as_ref().is_some_and(|set| !set.contains(name)) {
                continue;
            }
            let input = File::open(format!("/proc/self/fd/{}", fd.as_raw_fd()))?;
            let dest = dest.join(name);
            if meta.is_dir() {
                if !matches!(kind, Kind::Archive) {
                    self.copy(&input, &dest, depth + 1, kind)?;
                }
                continue;
            }
            ensure!(meta.len() <= self.bytes, "snapshot exceeds size limit");
            let mut output = File::create_new(&dest)?;
            let copied = io::copy(&mut input.take(self.bytes + 1), &mut output)?;
            self.bytes = self
                .bytes
                .checked_sub(copied)
                .context("snapshot exceeds size limit")?;
            if meta.mode() & 0o111 != 0 {
                output.set_permissions(Permissions::from_mode(0o700))?;
            }
            if name == "Cargo.toml" && !self.dependencies {
                ensure!(copied <= 4 * 1024 * 1024, "oversized Cargo manifest");
                self.dependencies = fs::read_to_string(dest)?.contains("dependencies");
            }
        }
        Ok(())
    }
}
