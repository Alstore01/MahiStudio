//! Offline UI catalogue. Only literal interface copy is selected for translation.
//! No model traffic, saved chat, code or project paths pass through this module.
use anyhow::{Context, Result, ensure};
use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
};

pub const LANGUAGES: &[(&str, &str)] = &[
    ("id", "Bahasa Indonesia"),
    ("en", "English"),
    ("ms", "Bahasa Melayu"),
    ("es", "Español"),
    ("pt-BR", "Português"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("ru", "Русский"),
    ("tr", "Türkçe"),
    ("zh-CN", "简体中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
];
const DATA: &str = include_str!("../locales/ui.txt");
static CURRENT: AtomicUsize = AtomicUsize::new(0);
static ROWS: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| DATA.lines().filter_map(|row| row.split_once('|')).collect());

fn path() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context("Missing configuration folder")?
        .join("mahistudio/language"))
}
fn load(file: &Path) -> usize {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|s| LANGUAGES.iter().position(|(code, _)| *code == s.trim()))
        .unwrap_or(0)
}
pub fn init() {
    CURRENT.store(path().map_or(0, |file| load(&file)), Ordering::Relaxed);
}
pub fn current() -> usize {
    CURRENT.load(Ordering::Relaxed)
}
pub fn name() -> &'static str {
    LANGUAGES[current()].1
}
fn save(file: &Path, index: usize) -> Result<()> {
    ensure!(index < LANGUAGES.len(), "Unknown language");
    let folder = file.parent().context("Missing configuration folder")?;
    std::fs::create_dir_all(folder)?;
    let mut draft = tempfile::NamedTempFile::new_in(folder)?;
    draft.write_all(LANGUAGES[index].0.as_bytes())?;
    draft.persist(file)?;
    Ok(())
}
pub fn select(index: usize) -> Result<()> {
    save(&path()?, index)?;
    CURRENT.store(index, Ordering::Relaxed);
    Ok(())
}
fn translate(source: &str, index: usize) -> &str {
    if index == 0 {
        return source;
    }
    let Some(row) = ROWS.get(source) else {
        return source;
    };
    // Extended descriptions use the English copy if a translation is missing.
    row.split('|')
        .nth(index - 1)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| row.split('|').next().unwrap_or(source))
}
pub fn tr(source: &str) -> &str {
    translate(source, current())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_rows_and_unique_labels() {
        assert_eq!(DATA.lines().count(), ROWS.len(), "duplicate UI key");
        for row in DATA.lines() {
            let count = row.split('|').count();
            assert!(count == 2 || count == LANGUAGES.len(), "invalid row {row}");
            assert!(
                row.split('|').all(|s| !s.trim().is_empty()),
                "empty translation {row}"
            );
        }
        for key in [
            "Bahasa",
            "Pilih ruang",
            "Setelan",
            "Chat baru",
            "Tampilan",
            "Simpan",
            "Akun AI",
        ] {
            assert_eq!(ROWS[key].split('|').count(), LANGUAGES.len() - 1);
        }
    }
    #[test]
    fn remember_language_outside_a_project() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("prefs/language");
        assert_eq!(load(&file), 0);
        for n in 0..LANGUAGES.len() {
            save(&file, n)?;
            assert_eq!(load(&file), n);
            assert_eq!(
                translate("project/unchanged.txt", n),
                "project/unchanged.txt"
            );
        }
        assert!(save(&file, LANGUAGES.len()).is_err());
        std::fs::write(&file, "unsupported")?;
        assert_eq!(load(&file), 0);
        assert_eq!(translate("Pilih ruang", 1), "Choose a workspace");
        Ok(())
    }
}
