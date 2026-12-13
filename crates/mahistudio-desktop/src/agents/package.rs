//! Pinned upstream agent releases. No executables are bundled, installed
//! globally, or resolved via PATH. Refresh URLs and checksums together.
use super::*;
use serde::Deserialize;
use sha2::{Digest, Sha256, Sha512};
use std::{
    fs::File,
    io::{Read, Seek},
    path::Path,
};
#[derive(Deserialize)]
struct Release {
    url: String,
    #[serde(rename = "sha256", alias = "sha512")]
    digest: String,
    #[serde(default)]
    entry: String,
}
const MAX_DOWNLOAD: u64 = 250 * 1024 * 1024;
type Packages = std::collections::BTreeMap<String, Release>;

fn packages(platform: &str) -> Result<Packages> {
    let mut common: Packages = serde_json::from_str(include_str!("agent-packages.json"))?;
    if platform != "linux-x86_64" {
        let mut variants: std::collections::BTreeMap<String, Packages> =
            serde_json::from_str(include_str!("other-platforms.json"))?;
        for (id, package) in variants
            .remove(platform)
            .context("Platform agen tidak tersedia.")?
        {
            common.insert(id, package);
        }
    }
    Ok(common)
}
fn check(cancel: &AtomicBool) -> Result<()> {
    ensure!(!cancel.load(Ordering::Relaxed), "Login dibatalkan.");
    Ok(())
}

fn collect(
    mut input: impl Read,
    mut dest: impl Write,
    max: u64,
    cancel: &AtomicBool,
) -> Result<u64> {
    let mut total = 0;
    let mut buf = vec![0; 128 * 1024];
    loop {
        check(cancel)?;
        let n = input.read(&mut buf)?;
        if n == 0 {
            return Ok(total);
        }
        total += n as u64;
        ensure!(total <= max, "Paket agen terlalu besar.");
        dest.write_all(&buf[..n])?;
    }
}

fn verified(mut file: File, sha: &str, cancel: &AtomicBool) -> Result<File> {
    let actual = if sha.len() == 128 {
        let mut hash = Sha512::new();
        collect(&mut file, &mut hash, MAX_DOWNLOAD, cancel)?;
        hex::encode(hash.finalize())
    } else {
        let mut hash = Sha256::new();
        collect(&mut file, &mut hash, MAX_DOWNLOAD, cancel)?;
        hex::encode(hash.finalize())
    };
    ensure!(
        actual == sha,
        "Verifikasi komponen agen gagal. Unduhan tidak dijalankan."
    );
    file.rewind()?;
    Ok(file)
}

fn archive(base: &Path, r: &Release, cancel: &AtomicBool) -> Result<File> {
    let path = base.join(&r.digest);
    if let Ok(file) = File::open(&path) {
        match verified(file, &r.digest, cancel) {
            Ok(file) => return Ok(file),
            Err(_) => check(cancel)?,
        }
    }
    ensure!(
        [
            "https://storage.googleapis.com/antigravity-public/antigravity-cli/",
            "https://registry.npmjs.org/@",
            "https://nodejs.org/dist/",
            "https://downloads.cursor.com/lab/"
        ]
        .iter()
        .any(|base| r.url.starts_with(base)),
        "Alamat paket tidak sesuai."
    );
    let client = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(900))
        .build()?;
    let input = client.get(&r.url).send()?.error_for_status()?;
    let mut tmp = tempfile::NamedTempFile::new_in(base)?;
    collect(input, &mut tmp, MAX_DOWNLOAD, cancel)?;
    let source = verified(tmp.reopen()?, &r.digest, cancel)?;
    tmp.persist(&path)?;
    Ok(source)
}

// Only copy the verified executable into a new private directory. Never
// unpack arbitrary entries, symlinks or metadata from the upstream archive.
fn extract(src: File, target: &mut File, cancel: &AtomicBool) -> Result<()> {
    if cfg!(windows) {
        collect(src, target, MAX_DOWNLOAD, cancel)?;
        return Ok(());
    }
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(src));
    for entry in tar.entries()? {
        let entry = entry?;
        if entry
            .path()?
            .file_name()
            .is_some_and(|n| n == "antigravity")
            && entry.header().entry_type().is_file()
        {
            let n = entry.size();
            ensure!(
                collect(entry, &mut *target, 500 * 1024 * 1024, cancel)? == n && n != 0,
                "Komponen Google tidak lengkap."
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                target.set_permissions(std::fs::Permissions::from_mode(0o700))?;
            }
            return Ok(());
        }
    }
    anyhow::bail!("Komponen ACP tidak ada dalam unduhan Google.")
}

// The tree is private and ephemeral. Only regular files beneath the
// package root are copied. Exclude links, special entries and ownership.
fn unpack(src: File, root: &Path, only: Option<&str>, cancel: &AtomicBool) -> Result<()> {
    use std::path::Component;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(src));
    let mut budget = 760 * 1024 * 1024;
    for (index, entry) in tar.entries()?.enumerate() {
        check(cancel)?;
        ensure!(index < 30000, "Terlalu banyak berkas dalam paket agen.");
        let entry = entry?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path()?;
        ensure!(
            path.components().all(|p| matches!(p, Component::Normal(_))),
            "Path paket tidak valid."
        );
        let rel: PathBuf = path.components().skip(1).collect();
        if only.is_some_and(|f| Path::new(f) != rel) {
            continue;
        }
        let out = root.join(&rel);
        std::fs::create_dir_all(out.parent().context("Folder agen tidak valid.")?)?;
        let mut f = File::create_new(&out)?;
        let size = entry.size();
        #[cfg(unix)]
        let mode = entry.header().mode()?;
        let n = collect(entry, &mut f, budget, cancel)?;
        ensure!(size == n, "Paket tidak lengkap.");
        budget -= n;
        #[cfg(unix)]
        if mode & 0o111 != 0 {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(std::fs::Permissions::from_mode(0o700))?;
        }
        if only.is_some() {
            break;
        }
    }
    Ok(())
}

// Windows Cursor ships a ZIP with its own Node runtime and JS entry point.
#[cfg(windows)]
fn unpack_cursor(src: File, root: &Path, cancel: &AtomicBool) -> Result<()> {
    let mut archive = zip::ZipArchive::new(src)?;
    ensure!(
        archive.len() <= 30000,
        "Terlalu banyak berkas dalam paket agen."
    );
    let mut budget = 760 * 1024 * 1024;
    for i in 0..archive.len() {
        check(cancel)?;
        let item = archive.by_index(i)?;
        if !item.is_file() || item.is_symlink() {
            continue;
        }
        let path = item.enclosed_name().context("Path ZIP tidak valid.")?;
        let rel = path.strip_prefix("dist-package")?;
        ensure!(
            rel.components()
                .all(|p| matches!(p, std::path::Component::Normal(_)))
                && !rel.to_string_lossy().contains(':'),
            "Path komponen agen tidak valid."
        );
        let out = root.join(rel);
        std::fs::create_dir_all(out.parent().context("Folder agen tidak valid.")?)?;
        let size = item.size();
        let n = collect(item, File::create_new(out)?, budget, cancel)?;
        ensure!(size == n, "Paket ZIP tidak lengkap.");
        budget -= n;
    }
    Ok(())
}

pub struct Package {
    binary: PathBuf,
    pub(super) node: Option<PathBuf>,
    _dir: tempfile::TempDir,
}
impl Package {
    pub fn command(&self) -> Command {
        if let Some(node) = &self.node {
            let mut cmd = Command::new(node);
            cmd.arg(&self.binary);
            cmd
        } else {
            Command::new(&self.binary)
        }
    }
    pub fn load(provider: Agent, cancel: &AtomicBool) -> Result<Self> {
        let os = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
        if provider != Agent::Antigravity {
            let releases = packages(&os)?;
            let base = dirs::cache_dir()
                .context("Cache tidak tersedia.")?
                .join("mahistudio/agents");
            std::fs::create_dir_all(&base)?;
            let dir = tempfile::Builder::new()
                .prefix("worker-")
                .tempdir_in(&base)?;
            let r = releases
                .get(provider.package())
                .context("Paket agen belum tersedia.")?;
            let source = archive(&base, r, cancel)?;
            let root = dir.path().join("program");
            #[cfg(windows)]
            if provider == Agent::Cursor {
                unpack_cursor(source, &root, cancel)?;
            } else {
                unpack(source, &root, None, cancel)?;
            }
            #[cfg(not(windows))]
            unpack(source, &root, None, cancel)?;
            let binary = root.join(&r.entry);
            ensure!(binary.is_file(), "Program agen tidak lengkap.");
            let node = if cfg!(windows) && provider == Agent::Cursor {
                let path = root.join("node.exe");
                ensure!(path.is_file(), "Runtime Cursor tidak tersedia.");
                Some(path)
            } else if provider.node() {
                let nr = &releases["node"];
                let node_root = dir.path().join("runtime");
                let n = node_root.join(&nr.entry);
                let runtime = archive(&base, nr, cancel)?;
                if cfg!(windows) {
                    std::fs::create_dir_all(&node_root)?;
                    collect(runtime, File::create_new(&n)?, MAX_DOWNLOAD, cancel)?;
                } else {
                    unpack(runtime, &node_root, Some(&nr.entry), cancel)?;
                }
                ensure!(n.is_file(), "Runtime Node tidak tersedia.");
                Some(n)
            } else {
                None
            };
            return Ok(Self {
                binary,
                node,
                _dir: dir,
            });
        }
        let mut releases: std::collections::BTreeMap<String, Release> =
            serde_json::from_str(include_str!("release.json"))?;
        let r = releases
            .remove(&os)
            .context("Belum ada komponen agen untuk perangkat ini.")?;
        let base = dirs::cache_dir()
            .context("Cache lokal tidak tersedia.")?
            .join("mahistudio/antigravity");
        std::fs::create_dir_all(&base)?;
        let src = archive(&base, &r, cancel)?;
        let dir = tempfile::Builder::new()
            .prefix("runtime-")
            .tempdir_in(&base)?;
        let binary = dir
            .path()
            .join(format!("antigravity{}", std::env::consts::EXE_SUFFIX));
        extract(src, &mut File::create_new(&binary)?, cancel)?;
        Ok(Self {
            binary,
            node: None,
            _dir: dir,
        })
    }
}
#[test]
fn native_agents_match_each_desktop_platform() -> Result<()> {
    let google: Packages = serde_json::from_str(include_str!("release.json"))?;
    for os in ["macos", "linux", "windows"] {
        for arch in ["aarch64", "x86_64"] {
            let platform = format!("{os}-{arch}");
            let agents = packages(&platform)?;
            let tag = if arch == "aarch64" { "arm64" } else { "x64" };
            assert!(google.contains_key(&platform));
            for agent in ["node", "cursor", "copilot"] {
                assert!(agents[agent].url.contains(tag));
            }
            for release in agents.values().chain([&google[&platform]]) {
                assert!(matches!(hex::decode(&release.digest)?.len(), 32 | 64));
                assert!(release.url.starts_with("https://"));
            }
            assert_eq!(agents["node"].entry.ends_with(".exe"), os == "windows");
        }
    }
    assert!(packages("unsupported").is_err());
    Ok(())
}
#[test]
fn reject_modified_or_cancelled_package() -> Result<()> {
    let cancelled = AtomicBool::new(false);
    let mut f = tempfile::tempfile()?;
    f.write_all(b"demo")?;
    f.rewind()?;
    assert!(verified(f, "invalid", &cancelled).is_err());
    assert!(collect(&b"abc"[..], std::io::sink(), 2, &cancelled).is_err());
    cancelled.store(true, Ordering::Relaxed);
    assert!(collect(&b"x"[..], std::io::sink(), 10, &cancelled).is_err());
    Ok(())
}
#[cfg(all(unix, test))]
impl Package {
    pub(super) fn fixture() -> Result<Self> {
        Ok(Self {
            binary: PathBuf::new(),
            node: None,
            _dir: tempfile::tempdir()?,
        })
    }
}
