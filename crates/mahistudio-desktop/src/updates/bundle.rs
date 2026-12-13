//! Windows and macOS share the signed portable ZIP with the download page.
//! Only materialize the explicit payload, never use an archive path as output.
use super::*;
use std::io::Seek;

const WINDOWS: [&str; 3] = ["mstudio.exe", "mahistudiod.exe", "MahiStudio.exe"];
const APP: &str = "MahiStudio.app";
const MAC: [&str; 6] = [
    "Contents/Info.plist",
    "Contents/MacOS/mahistudio",
    "Contents/MacOS/mstudio",
    "Contents/MacOS/mahistudiod",
    "Contents/Resources/mahistudio.icns",
    "Contents/_CodeSignature/CodeResources",
];

#[cfg(windows)]
pub(super) fn root() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let root = exe.parent().context("Folder aplikasi tidak ditemukan")?;
    ensure!(
        exe.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("MahiStudio.exe"))
            && WINDOWS
                .iter()
                .all(|n| root.join(n).symlink_metadata().is_ok_and(|m| m.is_file())),
        "Jalankan MahiStudio.exe dari instalasi lengkap."
    );
    Ok(root.to_owned())
}

#[cfg(target_os = "macos")]
pub(super) fn root() -> Result<PathBuf> {
    let exe = std::env::current_exe()?.canonicalize()?;
    ensure!(
        exe.ends_with("MahiStudio.app/Contents/MacOS/mahistudio")
            && !exe.starts_with("/Volumes")
            && !exe
                .components()
                .any(|c| c.as_os_str() == "AppTranslocation"),
        "Salin MahiStudio.app ke Applications sebelum memperbarui."
    );
    Ok(exe
        .ancestors()
        .nth(4)
        .context("Folder aplikasi tidak ditemukan")?
        .to_owned())
}

fn unpack(src: impl Read + Seek, label: &str, stage: &Path, mac: bool) -> Result<()> {
    let mut zip = zip::ZipArchive::new(src)?;
    let (prefix, output, files): (_, _, &[&str]) = if mac {
        (APP, stage.join(APP), &MAC)
    } else {
        (label, stage.to_owned(), &WINDOWS)
    };
    let mut budget = 768 * 1024 * 1024u64;
    for &name in files {
        let mut entry = zip.by_name(&format!("{prefix}/{name}"))?;
        let size = entry.size();
        ensure!(
            entry.is_file()
                && !entry.is_symlink()
                && (1..=384 * 1024 * 1024).contains(&size)
                && size <= budget,
            "Isi ZIP tidak sesuai."
        );
        budget -= size;
        let path = output.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut out = File::create_new(path)?;
        ensure!(
            std::io::copy(&mut entry.by_ref().take(size + 1), &mut out)? == size,
            "Berkas tidak lengkap."
        );
        #[cfg(unix)]
        if name.starts_with("Contents/MacOS/") {
            use std::os::unix::fs::PermissionsExt;
            out.set_permissions(fs::Permissions::from_mode(0o755))?;
        }
        out.sync_all()?;
    }
    Ok(())
}

#[cfg(any(target_os = "macos", windows))]
pub(super) fn install(root: &Path, base: Url, http: Client, release: Release) -> Result<()> {
    let label = format!("MahiStudio-{}-{}", release.version, release.target);
    let name = format!("{label}.zip");
    let meta = release
        .files
        .get(&name)
        .context("Arsip rilis tidak tersedia")?;
    let stage = tempfile::Builder::new()
        .prefix(".mahistudio-stage-")
        .tempdir_in(root)?;
    let mut archive = tempfile::tempfile_in(stage.path())?;
    let response = http
        .get(base.join(&format!("../download/{name}"))?)
        .send()?
        .error_for_status()?;
    ensure!(
        response.status() == reqwest::StatusCode::OK,
        "Respons unduhan tidak sesuai."
    );
    copy_checked(response, &mut archive, meta)?;
    archive.rewind()?;
    unpack(archive, &label, stage.path(), cfg!(target_os = "macos"))?;

    #[cfg(target_os = "macos")]
    {
        let status = Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict", "--all-architectures"])
            .arg(stage.path().join(APP))
            .status()?;
        ensure!(status.success(), "Verifikasi aplikasi macOS gagal.");
        activate_mac(root, stage, || {
            launch_ready(
                &root.join(APP).join("Contents/MacOS/mahistudio"),
                &release.version,
                || Ok(()),
            )
        })?;
    }
    #[cfg(windows)]
    {
        activate_windows(root, stage.path(), || {
            launch_ready(&root.join("MahiStudio.exe"), &release.version, || Ok(()))
        })?;
        update_version(root, &release.version);
    }
    Ok(())
}

// The exchange is atomic, including during a rollback. If the OS refuses
// the second exchange keep the previous bundle for manual recovery.
#[cfg(any(target_os = "macos", all(test, target_os = "linux")))]
fn activate_mac(
    root: &Path,
    stage: tempfile::TempDir,
    start: impl FnOnce() -> Result<()>,
) -> Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    let swap = || {
        renameat_with(
            CWD,
            root.join(APP),
            CWD,
            stage.path().join(APP),
            RenameFlags::EXCHANGE,
        )
    };
    swap()?;
    if let Err(err) = start() {
        if let Err(undo) = swap() {
            anyhow::bail!(
                "{err}. Pemulihan gagal ({undo}). Versi sebelumnya di {}",
                stage.keep().display()
            );
        }
        return Err(err);
    }
    Ok(())
}

// A running Windows image can be renamed on its own volume, but not
// overwritten or immediately deleted. Retain one generation until next time.
#[cfg(any(windows, test))]
fn activate_windows(root: &Path, stage: &Path, start: impl FnOnce() -> Result<()>) -> Result<()> {
    let previous = root.join(".mahistudio-previous");
    if previous.try_exists()? {
        ensure!(
            previous.symlink_metadata()?.is_dir(),
            "Folder cadangan tidak valid."
        );
        for name in WINDOWS {
            let path = previous.join(name);
            if path.try_exists()? {
                ensure!(path.symlink_metadata()?.is_file(), "Cadangan tidak valid.");
                fs::remove_file(path)?;
            }
        }
    } else {
        fs::create_dir(&previous)?;
    }
    let mut saved = vec![];
    let result = (|| {
        for name in WINDOWS {
            let path = root.join(name);
            let backup = previous.join(name);
            fs::rename(&path, &backup)?;
            saved.push((path.clone(), backup, stage.join(name)));
            fs::rename(stage.join(name), path)?;
        }
        start()
    })();
    if let Err(err) = result {
        let mut failed = false;
        for (path, backup, incoming) in saved.into_iter().rev() {
            let recover = || -> Result<()> {
                if path.try_exists()? {
                    fs::rename(&path, incoming)?;
                }
                fs::rename(backup, path)?;
                Ok(())
            };
            if recover().is_err() {
                failed = true;
            }
        }
        ensure!(
            !failed,
            "{err}. Pemulihan belum lengkap. Cadangan di {}",
            previous.display()
        );
        return Err(err);
    }
    Ok(())
}

#[cfg(windows)]
fn update_version(root: &Path, version: &str) {
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE},
    };
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\MahiStudio",
        KEY_QUERY_VALUE | KEY_SET_VALUE,
    ) && let Ok(location) = key.get_value::<String, _>("InstallLocation")
        && root == Path::new(&location)
    {
        let _ = key.set_value("DisplayVersion", &version);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn archive(mac: bool) -> Result<std::io::Cursor<Vec<u8>>> {
        use zip::{ZipWriter, write::SimpleFileOptions};
        let mut z = ZipWriter::new(std::io::Cursor::new(vec![]));
        let (prefix, names): (_, &[&str]) = if mac {
            (APP, &MAC)
        } else {
            ("bundle", &WINDOWS)
        };
        for name in names.iter().copied().chain(["../extra.txt"]) {
            z.start_file(format!("{prefix}/{name}"), SimpleFileOptions::default())?;
            z.write_all(b"new")?;
        }
        Ok(z.finish()?)
    }
    // Use the actual Rust verifier and ZIP reader on a complete production build.
    #[test]
    #[ignore = "requires a signed dist/site for the current version"]
    fn packaged_release() -> Result<()> {
        let site = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist/site");
        for platform in [
            "linux-x86_64",
            "linux-aarch64",
            "macos-arm64",
            "macos-x86_64",
            "macos-universal",
            "windows-arm64",
            "windows-x86_64",
        ] {
            let base = site.join("updates").join(channel(platform));
            let manifest = fs::read(base.with_extension("json"))?;
            let signature = fs::read(base.with_extension("sig"))?;
            assert!(parse(&manifest, &signature, KEY, platform)?.is_none());
            let release: Release = serde_json::from_slice(&manifest)?;
            assert_eq!(release.version, VERSION);
            let stage = tempfile::tempdir()?;
            let mac = platform.starts_with("macos-");
            let linux = platform.starts_with("linux-");
            for (name, info) in &release.files {
                let mut payload = if linux {
                    File::open(site.join("updates").join(VERSION).join(platform).join(name))?
                } else {
                    File::open(site.join("download").join(name))?
                };
                copy_checked(&mut payload, std::io::sink(), info)?;
                if !linux {
                    payload.rewind()?;
                    unpack(
                        payload,
                        name.strip_suffix(".zip").unwrap(),
                        stage.path(),
                        mac,
                    )?;
                }
            }
            let exe = if mac {
                stage.path().join(APP).join("Contents/MacOS/mahistudio")
            } else if linux {
                site.join("updates")
                    .join(VERSION)
                    .join(platform)
                    .join("mahistudio")
            } else {
                stage.path().join("MahiStudio.exe")
            };
            let bytes = fs::read(exe)?;
            assert!(
                bytes.split(|b| *b == 0).any(|s| s
                    .windows(OFFICIAL.len())
                    .any(|part| part == OFFICIAL.as_bytes())),
                "{platform}"
            );
            println!("OK {platform}");
        }
        Ok(())
    }

    #[test]
    fn windows_commit_rollback_and_missing_file() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        for name in WINDOWS {
            fs::write(root.join(name), "old")?;
        }
        for case in ["missing", "launch", "success"] {
            let stage = tempfile::tempdir_in(root)?;
            unpack(archive(false)?, "bundle", stage.path(), false)?;
            assert!(!root.join("extra.txt").exists());
            if case == "missing" {
                fs::remove_file(stage.path().join(WINDOWS[2]))?;
            }
            let result = activate_windows(root, stage.path(), || {
                for name in WINDOWS {
                    assert_eq!(fs::read(root.join(name))?, b"new");
                }
                ensure!(case == "success", "startup failed");
                Ok(())
            });
            assert_eq!(result.is_ok(), case == "success");
            for name in WINDOWS {
                assert_eq!(
                    fs::read(root.join(name))?,
                    if case == "success" { b"new" } else { b"old" }
                );
            }
        }
        Ok(())
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn mac_bundle_swaps_all_contents_or_reverts() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir(root.join(APP))?;
        fs::write(root.join(APP).join("old"), "old")?;
        for success in [false, true] {
            let stage = tempfile::tempdir_in(root)?;
            unpack(archive(true)?, "bundle", stage.path(), true)?;
            assert!(!stage.path().join("extra.txt").exists());
            let result = activate_mac(root, stage, || {
                for name in MAC {
                    assert_eq!(fs::read(root.join(APP).join(name))?, b"new");
                }
                ensure!(success, "startup failed");
                Ok(())
            });
            assert_eq!(result.is_ok(), success);
            assert_ne!(root.join(APP).join("old").exists(), success);
        }
        Ok(())
    }
}
