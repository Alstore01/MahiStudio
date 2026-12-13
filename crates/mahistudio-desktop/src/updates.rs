//! Signed releases. Download to a private staging area and wait for a working
//! window before retiring the old installation.
#[cfg(any(windows, target_os = "macos", test))]
mod bundle;
use super::*;
use ed25519_dalek::{Signature, VerifyingKey};
use reqwest::{Url, blocking::Client, redirect::Policy};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::process::{Command, Stdio};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
#[cfg(not(windows))]
use std::{
    io::{BufRead, BufReader},
    sync::mpsc,
    thread,
};
pub const OFFICIAL: &str = "https://studio.mahicenter.cloud/updates/";
const KEY: &str = include_str!("../../../packaging/linux/release.pub");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const TOOLS: [&str; 3] = ["mahistudio", "mstudio", "mahistudiod"];
fn target() -> Result<&'static str> {
    #[cfg(target_os = "macos")]
    {
        let mut magic = [0; 4];
        File::open(std::env::current_exe()?)?.read_exact(&mut magic)?;
        if matches!(u32::from_be_bytes(magic), 0xcafebabe | 0xcafebabf) {
            return Ok("macos-universal");
        }
    }
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "aarch64") => Ok("linux-aarch64"),
        ("linux", "x86_64") => Ok("linux-x86_64"),
        ("windows", "aarch64") => Ok("windows-arm64"),
        ("windows", "x86_64") => Ok("windows-x86_64"),
        ("macos", "aarch64") => Ok("macos-arm64"),
        ("macos", "x86_64") => Ok("macos-x86_64"),
        _ => anyhow::bail!("Belum ada paket untuk perangkat ini."),
    }
}
fn channel(target: &str) -> String {
    match target {
        "linux-x86_64" => "stable".into(),
        "linux-aarch64" => "stable-arm64".into(),
        other => format!("stable-{other}"),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub auto: bool,
    #[serde(default)]
    pub source: String,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            auto: true,
            source: OFFICIAL.into(),
        }
    }
}
impl Config {
    fn normalize(&mut self) -> Result<()> {
        if self.source.trim().is_empty() {
            self.source = OFFICIAL.into();
        }
        source_url(&self.source)?;
        Ok(())
    }
    fn path() -> Result<PathBuf> {
        Ok(dirs::config_dir()
            .context("Folder konfigurasi tidak tersedia")?
            .join("mahistudio/updates.json"))
    }
    fn load() -> Result<Self> {
        let path = Self::path()?;
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let mut config: Self = serde_json::from_slice(&fs::read(path)?)?;
        config.normalize()?;
        Ok(config)
    }
    fn save(&self) -> Result<()> {
        source_url(&self.source)?;
        let path = Self::path()?;
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut temp, self)?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        Ok(())
    }
}
fn source_url(s: &str) -> Result<Url> {
    let url = Url::parse(s).context("Isi URL folder rilis")?;
    ensure!(
        (url.scheme() == "https" && url.host_str().is_some()
            || url.scheme() == "http" && url.host_str() == Some("127.0.0.1"))
            && url.query().is_none()
            && url.fragment().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path().ends_with('/'),
        "Gunakan URL folder HTTPS tanpa kredensial, diakhiri /"
    );
    Ok(url)
}
fn client() -> Result<Client> {
    Ok(Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(180))
        .redirect(Policy::none())
        .no_proxy()
        .build()?)
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileInfo {
    bytes: u64,
    sha256: String,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    channel: String,
    version: String,
    target: String,
    notes: String,
    files: std::collections::BTreeMap<String, FileInfo>,
}
impl Release {
    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn notes(&self) -> &str {
        &self.notes
    }
}
fn parse(bytes: &[u8], signature: &[u8], key: &str, expected: &str) -> Result<Option<Release>> {
    let key = VerifyingKey::from_bytes(
        &hex::decode(key.trim())?
            .try_into()
            .map_err(|_| anyhow::anyhow!("Kunci rilis tidak valid"))?,
    )?;
    key.verify_strict(bytes, &Signature::from_slice(signature)?)
        .context("Tanda tangan rilis tidak cocok. Pembaruan dibatalkan.")?;
    let release: Release = serde_json::from_slice(bytes)?;
    ensure!(
        release.channel == "mahistudio-stable-v1"
            && release.target == expected
            && release.notes.len() <= 2048,
        "Rilis tidak sesuai untuk perangkat ini."
    );
    if expected.starts_with("linux-") {
        ensure!(
            release.files.len() == TOOLS.len()
                && TOOLS.iter().all(|&name| release.files.contains_key(name)),
            "Rilis Linux tidak lengkap"
        );
    } else {
        let zip = format!("MahiStudio-{}-{expected}.zip", release.version);
        ensure!(
            release.files.len() == 1 && release.files.contains_key(&zip),
            "Paket pembaruan tidak sesuai."
        );
    }
    for f in release.files.values() {
        ensure!(
            (1..=384 * 1024 * 1024).contains(&f.bytes)
                && f.sha256.len() == 64
                && hex::decode(&f.sha256).is_ok(),
            "Metadata berkas tidak valid"
        );
    }
    let v = Version::parse(&release.version)?;
    ensure!(
        v.pre.is_empty() && v.build.is_empty() && release.version == v.to_string(),
        "Hanya rilis stabil yang didukung."
    );
    Ok((v > Version::parse(VERSION)?).then_some(release))
}
fn check(source: &str) -> Result<Option<Release>> {
    let base = source_url(source)?;
    let http = client()?;
    let get = |file: &str, max: u64| -> Result<Vec<u8>> {
        let mut data = vec![];
        let response = http
            .get(base.join(file)?)
            .timeout(Duration::from_secs(15))
            .send()?
            .error_for_status()?;
        ensure!(
            response.status() == reqwest::StatusCode::OK,
            "Respons server pembaruan tidak sesuai."
        );
        response.take(max + 1).read_to_end(&mut data)?;
        ensure!(data.len() as u64 <= max, "Metadata rilis terlalu besar");
        Ok(data)
    };
    let expected = target()?;
    let channel = channel(expected);
    parse(
        &get(&format!("{channel}.json"), 16384)?,
        &get(&format!("{channel}.sig"), 64)?,
        KEY,
        expected,
    )
}
fn copy_checked(mut src: impl Read, mut dest: impl Write, f: &FileInfo) -> Result<()> {
    let mut hasher = Sha256::new();
    let mut total = 0;
    let mut buf = [0u8; 65536];
    loop {
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        ensure!(total <= f.bytes, "Ukuran unduhan melebihi rilis");
        hasher.update(&buf[..n]);
        dest.write_all(&buf[..n])?;
    }
    ensure!(
        total == f.bytes && hex::encode(hasher.finalize()) == f.sha256,
        "Berkas rusak atau terpotong. Versi lama tetap aktif."
    );
    Ok(())
}
#[cfg(target_os = "linux")]
fn root() -> Result<PathBuf> {
    let exe = std::env::current_exe()?.canonicalize()?;
    let versions = exe
        .parent()
        .and_then(Path::parent)
        .context("Folder versi tidak ditemukan")?;
    ensure!(
        versions.ends_with("versions"),
        "Jalankan bin/mahistudio dari paket Linux untuk memasang pembaruan."
    );
    let root = versions
        .parent()
        .context("Folder aplikasi tidak ditemukan")?;
    let bin = root.join("bin");
    ensure!(
        bin.is_symlink() && bin.join("mahistudio").canonicalize()? == exe,
        "Versi aktif sudah berubah. Buka kembali aplikasi."
    );
    Ok(root.to_owned())
}
#[cfg(any(windows, target_os = "macos"))]
use bundle::root;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn root() -> Result<PathBuf> {
    anyhow::bail!("OS tidak didukung.")
}

pub fn supported() -> bool {
    target().is_ok() && root().is_ok()
}

#[cfg(target_os = "linux")]
fn activate(root: &Path, stage: &Path, version: &str) -> Result<()> {
    use std::os::unix::fs::symlink;
    let temp = tempfile::Builder::new()
        .prefix(".switch-")
        .tempdir_in(root)?;
    let link = temp.path().join("bin");
    symlink(stage.strip_prefix(root)?, &link)?;
    // Start the candidate before switching. The old UI stays alive on launch failure.
    launch_ready(&stage.join("mahistudio"), version, || {
        fs::rename(link, root.join("bin"))?;
        Ok(())
    })
}

// Windows GUI executables may have no stdout. Use a fresh per-launch
// directory next to the app and an empty file named for this exact version.
pub fn signal_ready() -> Result<()> {
    #[cfg(not(windows))]
    println!("MAHI-READY-{VERSION}");
    #[cfg(windows)]
    if let Some(name) = std::env::args().nth(2) {
        ensure!(
            name.starts_with(".mahi-ack-") && name[10..].bytes().all(|b| b.is_ascii_alphanumeric()),
            "Penanda pembaruan tidak valid."
        );
        let ack = root()?.join(name);
        ensure!(
            ack.is_dir() && !ack.is_symlink(),
            "Folder konfirmasi tidak tersedia"
        );
        File::create_new(ack.join(VERSION))?;
    }
    Ok(())
}

fn launch_ready(path: &Path, version: &str, commit: impl FnOnce() -> Result<()>) -> Result<()> {
    let mut cmd = Command::new(path);
    cmd.arg("--after-update").stdin(Stdio::null());
    #[cfg(windows)]
    let ack = tempfile::Builder::new()
        .prefix(".mahi-ack-")
        .tempdir_in(path.parent().unwrap())?;
    #[cfg(windows)]
    cmd.arg(ack.path().file_name().unwrap())
        .stdout(Stdio::null());
    #[cfg(not(windows))]
    cmd.stdout(Stdio::piped());
    let mut child = cmd.spawn().context("Versi baru tidak bisa dijalankan")?;
    #[cfg(not(windows))]
    let rx = {
        let pipe = child.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            if BufReader::new(pipe.take(128)).read_line(&mut line).is_ok() {
                let _ = tx.send(line);
            }
        });
        rx
    };
    let result = (|| -> Result<()> {
        #[cfg(windows)]
        {
            let start = std::time::Instant::now();
            while !ack.path().join(version).try_exists()? {
                ensure!(
                    child.try_wait()?.is_none() && start.elapsed() < Duration::from_secs(30),
                    "Versi baru gagal membuka jendela."
                );
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        #[cfg(not(windows))]
        {
            let ready = rx
                .recv_timeout(Duration::from_secs(30))
                .context("Versi baru tidak merespons")?;
            ensure!(
                ready.trim() == format!("MAHI-READY-{version}"),
                "Versi baru gagal membuka jendela."
            );
        }
        ensure!(child.try_wait()?.is_none(), "Versi baru sudah tertutup.");
        commit()
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn install(source: &str, release: Release) -> Result<()> {
    let root_path = root()?;
    ensure!(release.target == target()?, "Paket tidak cocok.");
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root_path.join(".update.lock"))
        .context("Folder aplikasi harus dapat ditulis")?;
    lock.try_lock()
        .context("Pembaruan lain sedang berlangsung")?;
    ensure!(root()? == root_path, "Lokasi aplikasi telah berubah.");
    let http = client()?;
    let base = source_url(source)?;
    #[cfg(target_os = "linux")]
    return install_linux(root_path, base, http, release);
    #[cfg(any(windows, target_os = "macos"))]
    return bundle::install(&root_path, base, http, release);
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    anyhow::bail!("OS tidak didukung.")
}

#[cfg(target_os = "linux")]
fn install_linux(root_path: PathBuf, base: Url, http: Client, release: Release) -> Result<()> {
    let dir = base.join(&format!("{}/{}/", release.version, release.target))?;
    let stage = tempfile::Builder::new()
        .prefix(&format!("{}-", release.version))
        .tempdir_in(root_path.join("versions"))?;
    for name in TOOLS {
        let mut out = File::create_new(stage.path().join(name))?;
        let resp = http.get(dir.join(name)?).send()?.error_for_status()?;
        ensure!(
            resp.status() == reqwest::StatusCode::OK,
            "Respons unduhan tidak sesuai."
        );
        copy_checked(resp, &mut out, &release.files[name])?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            out.set_permissions(fs::Permissions::from_mode(0o755))?;
        }
        out.sync_all()?;
    }
    File::open(stage.path())?.sync_all()?;
    activate(&root_path, stage.path(), &release.version)?;
    let _installed = stage.keep();
    let _ = File::open(root_path).and_then(|d| d.sync_all());
    Ok(())
}

#[derive(Debug, Clone)]
pub enum Action {
    Source(String),
    Save,
    Auto(bool),
    Check(bool),
    Checked(bool, Box<Result<Option<Release>, String>>),
    Install,
    Finished(Result<(), String>),
}
#[derive(Default)]
pub struct Updater {
    pub config: Config,
    pub input: String,
    pub available: Option<Release>,
    pub checking: bool,
    pub installing: bool,
    pub status: String,
    pub touched: bool,
}
impl Updater {
    pub fn load() -> Self {
        match Config::load() {
            Ok(config) => Self {
                input: config.source.clone(),
                config,
                ..Default::default()
            },
            Err(_) => Self {
                config: Config {
                    auto: false,
                    ..Config::default()
                },
                input: OFFICIAL.into(),
                status: "Setelan pembaruan tidak terbaca. Pemeriksaan otomatis dimatikan.".into(),
                ..Default::default()
            },
        }
    }
}
impl Studio {
    pub fn updater_action(&mut self, action: Action) -> Result<Task<Msg>> {
        use Action::*;
        let u = &mut self.updater;
        match action {
            Source(value) => u.input = value,
            Save | Auto(_) => {
                ensure!(
                    !u.checking || matches!(action, Auto(false)),
                    "Tunggu sampai pemeriksaan selesai."
                );
                let mut next = u.config.clone();
                if let Auto(b) = action {
                    next.auto = b;
                } else {
                    next.source = u.input.trim().to_string();
                    next.normalize()?;
                }
                next.save()?;
                u.input = next.source.clone();
                u.config = next;
                u.available = None;
                u.status = "Pengaturan tersimpan.".into();
            }
            Check(auto) => {
                if u.checking || auto && !u.config.auto {
                    return Ok(Task::none());
                }
                let source = u.config.source.clone();
                u.checking = true;
                u.available = None;
                u.status = "Memeriksa versi…".into();
                return Ok(Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || check(&source))
                            .await
                            .map_err(|e| e.to_string())
                            .and_then(|r| r.map_err(|e| format!("{e:#}")))
                    },
                    move |r| Msg::Update(Action::Checked(auto, Box::new(r))),
                ));
            }
            Checked(auto, result) => {
                u.checking = false;
                match *result {
                    Ok(Some(release)) => {
                        u.status = format!("Versi {} tersedia", release.version);
                        u.available = Some(release);
                        if auto
                            && u.config.auto
                            && !u.touched
                            && !self.busy
                            && self.worker.is_none()
                            && supported()
                        {
                            return self.updater_action(Install);
                        }
                    }
                    Ok(None) => u.status = "Versi ini sudah yang terbaru.".into(),
                    Err(err) => {
                        u.status = format!("Pemeriksaan gagal. {err}");
                        if !auto {
                            self.notify(
                                "Pembaruan gagal diperiksa. Lihat rincian di Setelan.",
                                true,
                            );
                        }
                    }
                }
            }
            Install => {
                ensure!(
                    !self.busy && self.worker.is_none(),
                    "Tunggu pekerjaan selesai sebelum memperbarui."
                );
                if let Some(v) = &self.vault {
                    self.chat.flush(v)?;
                }
                let release = u.available.clone().context("Periksa pembaruan dahulu.")?;
                let source = u.config.source.clone();
                u.installing = true;
                self.busy = true;
                self.notify(
                    "Mengunduh dan memeriksa rilis. Versi baru akan langsung dibuka.",
                    false,
                );
                return Ok(Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || install(&source, release))
                            .await
                            .map_err(|e| e.to_string())
                            .and_then(|r| r.map_err(|e| format!("{e:#}")))
                    },
                    |r| Msg::Update(Action::Finished(r)),
                ));
            }
            Finished(result) => {
                u.installing = false;
                self.busy = false;
                match result {
                    Ok(()) => return Ok(iced::exit()),
                    Err(e) => {
                        u.status = e.clone();
                        self.notify(e, true);
                    }
                }
            }
        }
        Ok(Task::none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use serde_json::json;
    #[test]
    fn official_by_default_and_preserve_opt_out() -> Result<()> {
        assert!(Config::default().auto);
        assert_eq!(
            Config::default().source,
            "https://studio.mahicenter.cloud/updates/"
        );
        for data in [json!({"auto":false,"source":""}), json!({"auto":false})] {
            let mut config: Config = serde_json::from_value(data)?;
            config.normalize()?;
            assert!(!config.auto);
            assert_eq!(config.source, OFFICIAL);
        }
        let mut config = Config {
            auto: false,
            source: "https://custom.example/updates/".into(),
        };
        config.normalize()?;
        assert_eq!(config.source, "https://custom.example/updates/");
        Ok(())
    }
    #[test]
    fn platform_feeds_are_distinct_and_bind_the_zip_name() -> Result<()> {
        let key = SigningKey::from_bytes(&[8; 32]);
        let pk = hex::encode(key.verifying_key().to_bytes());
        assert_eq!(channel("linux-aarch64"), "stable-arm64");
        assert_eq!(channel("linux-x86_64"), "stable");
        for target in [
            "windows-arm64",
            "windows-x86_64",
            "macos-arm64",
            "macos-x86_64",
            "macos-universal",
        ] {
            assert_eq!(channel(target), format!("stable-{target}"));
            let name = format!("MahiStudio-5.0.0-{target}.zip");
            let data = json!({"channel":"mahistudio-stable-v1","version":"5.0.0","notes":"","target":target,"files":{name:{"bytes":1,"sha256":"a".repeat(64)}}});
            let msg = serde_json::to_vec(&data)?;
            let sig = key.sign(&msg).to_bytes();
            assert!(parse(&msg, &sig, &pk, target)?.is_some());
            assert!(parse(&msg, &sig, &pk, "linux-aarch64").is_err());
            let wrong = data.to_string().replace(".zip", ".exe");
            assert!(
                parse(
                    wrong.as_bytes(),
                    &key.sign(wrong.as_bytes()).to_bytes(),
                    &pk,
                    target
                )
                .is_err()
            );
        }
        Ok(())
    }
    #[test]
    fn trust_version_target_and_file_set() -> Result<()> {
        const TARGET: &str = "linux-x86_64";
        let key = SigningKey::from_bytes(&[7; 32]);
        let pk = hex::encode(key.verifying_key().to_bytes());
        let f = json!({"bytes":1,"sha256":"a".repeat(64)});
        let mut data = json!({"channel":"mahistudio-stable-v1","version":"50.0.0","notes":"","target":TARGET,"files":{"mahistudio":f,"mahistudiod":f,"mstudio":f}});
        let signed = |v: &serde_json::Value| {
            let msg = v.to_string();
            parse(
                msg.as_bytes(),
                &key.sign(msg.as_bytes()).to_bytes(),
                &pk,
                TARGET,
            )
        };
        assert_eq!(signed(&data)?.unwrap().version(), "50.0.0");
        let mut legacy = data.clone();
        legacy.as_object_mut().unwrap().remove("channel");
        assert!(signed(&legacy).is_err());
        assert!(
            parse(
                data.to_string().as_bytes(),
                &key.sign(b"other").to_bytes(),
                &pk,
                TARGET
            )
            .is_err()
        );
        assert!(
            parse(
                data.to_string().as_bytes(),
                &key.sign(data.to_string().as_bytes()).to_bytes(),
                KEY,
                TARGET
            )
            .is_err()
        );
        data["version"] = json!(VERSION);
        assert!(signed(&data)?.is_none());
        data["version"] = json!("0.0.9");
        assert!(signed(&data)?.is_none());
        data["target"] = json!("another-os");
        assert!(signed(&data).is_err());
        data["target"] = json!(TARGET);
        data["files"]["other"] = f;
        assert!(signed(&data).is_err());
        Ok(())
    }
    #[test]
    fn check_bytes_and_origin() -> Result<()> {
        let f = FileInfo {
            bytes: 2,
            sha256: hex::encode(Sha256::digest(b"ok")),
        };
        for bad in ["o", "OK", "oku"] {
            assert!(copy_checked(bad.as_bytes(), Vec::new(), &f).is_err());
        }
        copy_checked(&b"ok"[..], Vec::new(), &f)?;
        for bad in [
            "file:///tmp/",
            "http://example.org/",
            "https://example.org/feed",
            "https://a@b.com/",
            "https://a.org/?t=1",
        ] {
            assert!(source_url(bad).is_err());
        }
        assert!(source_url("https://example.org/updates/").is_ok());
        Ok(())
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn switch_only_after_ready_signal() -> Result<()> {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let d = tempfile::tempdir()?;
        let root = d.path();
        let stage = root.join("new");
        fs::create_dir(&stage)?;
        symlink("old", root.join("bin"))?;
        let file = stage.join("mahistudio");
        fs::write(&file, "#!/bin/sh\nexit 1\n")?;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
        assert!(activate(root, &stage, "1.0.0").is_err());
        assert_eq!(fs::read_link(root.join("bin"))?, Path::new("old"));
        fs::write(&file, "#!/bin/sh\necho MAHI-READY-1.0.0\nsleep 0.2\n")?;
        activate(root, &stage, "1.0.0")?;
        assert_eq!(fs::read_link(root.join("bin"))?, Path::new("new"));
        Ok(())
    }
}
