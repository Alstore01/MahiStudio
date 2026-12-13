use super::*;
use iced::Color;
use std::{
    io::Read,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
};
pub const COLORS: [(&str, Color, i32); 6] = [
    ("Kobalt", iced::color!(0x454aff), 0),
    ("Anggrek", iced::color!(0x8648dd), 38),
    ("Mawar", iced::color!(0xc53373), 98),
    ("Bara", iced::color!(0xbc4b23), 145),
    ("Giok", iced::color!(0x078368), -72),
    ("Laut", iced::color!(0x007bab), -40),
];
fn tinted(bytes: &[u8], hue: i32) -> image::RgbaImage {
    let mut img = image::load_from_memory(bytes)
        .expect("bundled icon")
        .into_rgba8();
    if hue != 0 {
        for pixel in img.pixels_mut() {
            let [r, g, b, _] = pixel.0;
            let top = r.max(g).max(b) as f32;
            let low = r.min(g).min(b) as f32;
            let delta = top - low;
            if delta < 6. || b < r || b < g {
                continue;
            }
            let h = (4. + (r as f32 - g as f32) / delta + hue as f32 / 60.).rem_euclid(6.);
            let x = delta * (1. - (h % 2. - 1.).abs());
            let rgb = match h as u8 {
                0 => [delta, x, 0.],
                1 => [x, delta, 0.],
                2 => [0., delta, x],
                3 => [0., x, delta],
                4 => [x, 0., delta],
                _ => [delta, 0., x],
            };
            for (channel, value) in rgb.iter().enumerate() {
                pixel[channel] = (low + value) as u8;
            }
        }
    }
    img
}
pub struct Video {
    child: Child,
    frames: Receiver<Vec<u8>>,
    still: bool,
}
impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Video {
    fn open(path: &std::path::Path, still: bool) -> Result<Self> {
        let mut cmd = Command::new(if cfg!(target_os = "linux") {
            "/usr/bin/ffmpeg"
        } else {
            "ffmpeg"
        });
        cmd.args([
            "-nostdin",
            "-loglevel",
            "error",
            "-threads",
            "1",
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            "mov,matroska,webm",
        ]);
        if !still {
            cmd.args(["-stream_loop", "-1"]);
        }
        cmd.arg("-i").arg(path).args([
            "-an",
            "-sn",
            "-dn",
            "-vf",
            "fps=12,scale=768:432:force_original_aspect_ratio=increase,crop=768:432",
            "-threads",
            "1",
            "-pix_fmt",
            "rgba",
            "-f",
            "rawvideo",
        ]);
        if still {
            cmd.args(["-frames:v", "1"]);
        }
        let mut child = cmd
            .arg("pipe:1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("Video memerlukan FFmpeg")?;
        let mut pipe = child.stdout.take().unwrap();
        let (tx, frames) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            loop {
                let mut frame = vec![0; 768 * 432 * 4];
                if pipe.read_exact(&mut frame).is_err() || tx.send(frame).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            frames,
            still,
        })
    }
}
impl Studio {
    pub fn accent(&self) -> Color {
        COLORS[self.settings.prefs.color % COLORS.len()].1
    }
    pub fn recolor(&mut self) {
        let hue = COLORS[self.settings.prefs.color % COLORS.len()].2;
        self.mark = picture::Handle::from_rgba(128, 128, tinted(ICON, hue).into_raw());
        self.hero = picture::Handle::from_rgba(512, 512, tinted(ART, hue).into_raw());
    }
    pub fn apply_icon(&self) -> Task<Msg> {
        let hue = COLORS[self.settings.prefs.color % COLORS.len()].2;
        window::latest().and_then(move |id| {
            let icon = window::icon::from_rgba(tinted(ICON, hue).into_raw(), 128, 128)
                .expect("bundled icon");
            window::set_icon(id, icon)
        })
    }
    pub fn reload_wallpaper(&mut self) -> Result<()> {
        self.video = None;
        self.background_image = None;
        let p = &self.settings.prefs;
        let Some(path) = &p.wallpaper else {
            return Ok(());
        };
        ensure!(
            path.is_file(),
            "Latar tidak ditemukan. Pilih berkas lain di Setelan."
        );
        match path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_lowercase()
            .as_str()
        {
            "mp4" | "mkv" | "webm" | "mov" => {
                self.video = Some(Video::open(path, p.saver || !self.focused)?)
            }
            "png" | "jpg" | "jpeg" | "webp" => {
                ensure!(
                    path.metadata()?.len() <= 32 * 1024 * 1024,
                    "Gunakan gambar di bawah 32 MiB"
                );
                let (w, h) = image::image_dimensions(path)?;
                ensure!(
                    u64::from(w) * u64::from(h) <= 24000000,
                    "Resolusi latar terlalu besar"
                );
                let img = image::open(path)?.thumbnail(1920, 1200).into_rgba8();
                self.background_image = Some(picture::Handle::from_rgba(
                    img.width(),
                    img.height(),
                    img.into_raw(),
                ));
            }
            _ => anyhow::bail!("Format latar tidak didukung"),
        }
        Ok(())
    }
    pub fn frame(&mut self) -> Result<()> {
        if let Some(video) = &self.video {
            match video.frames.try_recv() {
                Ok(data) => {
                    self.background_image = Some(picture::Handle::from_rgba(768, 432, data));
                    if video.still {
                        self.video = None;
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.video = None;
                    anyhow::bail!("Video berhenti. Periksa berkas dan dukungan FFmpeg.");
                }
                _ => {}
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recolor_preserves_alpha() {
        let a = tinted(ICON, 0);
        let b = tinted(ICON, 98);
        assert_ne!(a, b);
        assert!(a.pixels().zip(b.pixels()).all(|(a, b)| a[3] == b[3]));
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "requires FFmpeg with MPEG-4"]
fn video_first_frame_and_loop() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("wallpaper.mp4");
    assert!(
        Command::new("/usr/bin/ffmpeg")
            .args([
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=96x64:r=12:d=1",
                "-c:v",
                "mpeg4"
            ])
            .arg(&path)
            .status()?
            .success()
    );
    let wait = Duration::from_secs(5);
    let still = Video::open(&path, true)?;
    let first = still.frames.recv_timeout(wait)?;
    assert_eq!(first.len(), 768 * 432 * 4);
    assert!(matches!(
        still.frames.recv_timeout(wait),
        Err(mpsc::RecvTimeoutError::Disconnected)
    ));
    let playing = Video::open(&path, false)?;
    assert_eq!(playing.frames.recv_timeout(wait)?, first);
    assert!(playing.frames.recv_timeout(wait)? != first);
    for _ in 0..14 {
        playing.frames.recv_timeout(wait)?;
    }
    Ok(())
}

// Renderer selection takes effect before Iced creates the first window.
// On Linux, exec preserves the PID and the updater's ready signal. A per-process
// environment override always wins and prevents a second exec.
#[cfg(target_os = "linux")]
fn marker() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context("Folder konfigurasi tidak tersedia")?
        .join("mahistudio/cpu-renderer"))
}
#[cfg(target_os = "linux")]
pub fn lightweight() -> bool {
    marker().is_ok_and(|path| path.is_file())
}
#[cfg(target_os = "linux")]
pub fn set_lightweight(on: bool) -> Result<()> {
    let path = marker()?;
    if on {
        let dir = path.parent().context("Folder konfigurasi tidak tersedia")?;
        std::fs::create_dir_all(dir)?;
        tempfile::NamedTempFile::new_in(dir)?.persist(&path)?;
    } else if path.try_exists()? {
        std::fs::remove_file(path)?;
    }
    Ok(())
}
#[cfg(target_os = "linux")]
pub fn select_renderer() -> Result<()> {
    use std::os::unix::process::CommandExt;
    if std::env::var_os("ICED_BACKEND").is_some() {
        return Ok(());
    }
    let has_device = std::path::Path::new("/dev/nvidia0").exists()
        || std::path::Path::new("/dev/dxg").exists()
        || std::fs::read_dir("/dev/dri").is_ok_and(|items| {
            items
                .flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("renderD"))
        });
    if lightweight() || !has_device {
        let error = std::process::Command::new(std::env::current_exe()?)
            .args(std::env::args_os().skip(1))
            .env("ICED_BACKEND", "tiny-skia")
            .exec();
        return Err(error).context("Tidak dapat membuka mode hemat RAM");
    }
    Ok(())
}
