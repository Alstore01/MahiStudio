//! One in-app browser for projects, backgrounds and Markdown notes.
use super::*;
use crate::settings::{Action as Pref, Pick};
use iced::widget::column;
use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub enum Purpose {
    Project(bool),
    Settings(Pick),
}
impl Purpose {
    fn label(self) -> &'static str {
        match self {
            Self::Project(false) => tr("Buka folder proyek"),
            Self::Project(true) => tr("Pilih lokasi untuk MahiLab"),
            Self::Settings(Pick::Notes) => tr("Folder catatan"),
            Self::Settings(Pick::Read) => tr("Buka catatan"),
            Self::Settings(Pick::Wallpaper) => tr("Gambar atau video latar"),
        }
    }
    fn folder(self) -> bool {
        matches!(self, Self::Project(_) | Self::Settings(Pick::Notes))
    }
    fn accepts(self, path: &Path) -> bool {
        let ext = path
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or_default();
        match self {
            Self::Settings(Pick::Read) => matches!(ext, "md" | "markdown" | "txt"),
            Self::Settings(Pick::Wallpaper) => matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "mp4" | "webm" | "mkv" | "mov"
            ),
            _ => false,
        }
    }
}
#[derive(Debug, Clone)]
pub enum Action {
    Path(String),
    Go,
    Enter(PathBuf),
    Search(String),
    Hidden(bool),
    Select,
    Page(usize),
}
struct Entry {
    path: PathBuf,
    name: String,
    folder: bool,
    mark: Mark,
}
pub struct Picker {
    purpose: Purpose,
    dir: PathBuf,
    address: String,
    filter: String,
    hidden: bool,
    entries: Vec<Entry>,
    error: String,
    offset: usize,
}
const PAGE: usize = 60;
fn msg(a: Action) -> Msg {
    Msg::Pick(a)
}
impl Picker {
    fn load(&mut self, path: &Path) -> Result<()> {
        let dir = path.canonicalize().context(tr("Folder tidak ditemukan"))?;
        ensure!(dir.is_dir(), tr("Pilih folder."));
        let mut entries = vec![];
        for item in std::fs::read_dir(&dir)
            .context(tr("Folder tidak bisa dibuka"))?
            .flatten()
        {
            let path = item.path();
            let name = item.file_name().to_string_lossy().into_owned();
            let folder = path.is_dir();
            if folder || self.purpose.accepts(&path) && path.is_file() {
                let mark = if folder {
                    if path.join(".git").exists() {
                        Mark::Project
                    } else {
                        Mark::Folder
                    }
                } else {
                    match path
                        .extension()
                        .and_then(|x| x.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .as_str()
                    {
                        "png" | "webp" | "jpg" | "jpeg" => Mark::Picture,
                        "mp4" | "mkv" | "webm" | "mov" => Mark::Video,
                        "md" | "markdown" => Mark::Markdown,
                        _ => Mark::Note,
                    }
                };
                entries.push(Entry {
                    path,
                    name,
                    folder,
                    mark,
                });
            }
        }
        entries.sort_by_cached_key(|e| (!e.folder, e.name.to_lowercase()));
        self.entries = entries;
        self.filter.clear();
        self.offset = 0;
        self.address = dir.display().to_string();
        self.dir = dir;
        Ok(())
    }
    fn target(&self) -> PathBuf {
        if self.address == self.dir.to_string_lossy() {
            return self.dir.clone();
        }
        let path = Path::new(&self.address);
        if let Ok(rest) = path.strip_prefix("~")
            && let Some(home) = dirs::home_dir()
        {
            return home.join(rest);
        }
        self.dir.join(path)
    }
    fn visible(&self) -> impl Iterator<Item = &Entry> {
        let term = self.filter.to_lowercase();
        self.entries.iter().filter(move |e| {
            (self.hidden || !e.name.starts_with('.')) && e.name.to_lowercase().contains(&term)
        })
    }
    fn change(&mut self, a: Action) -> Result<Option<Msg>> {
        self.error.clear();
        match a {
            Action::Path(value) => self.address = value,
            Action::Search(value) => {
                self.filter = value;
                self.offset = 0;
            }
            Action::Hidden(b) => {
                self.hidden = b;
                self.offset = 0;
            }
            Action::Page(n) => self.offset = n,
            Action::Enter(path) => self.load(&path)?,
            Action::Go | Action::Select => {
                let path = self.target();
                if path.is_dir() && (matches!(a, Action::Go) || !self.purpose.folder()) {
                    self.load(&path)?;
                } else {
                    ensure!(
                        if self.purpose.folder() {
                            path.is_dir()
                        } else {
                            self.purpose.accepts(&path) && path.is_file()
                        },
                        tr("Lokasi atau format berkas tidak sesuai.")
                    );
                    return Ok(Some(match self.purpose {
                        Purpose::Project(make) => {
                            Msg::Selected(if make { path.join("MahiLab") } else { path }, make)
                        }
                        Purpose::Settings(pick) => Msg::Settings(Pref::Picked(pick, Some(path))),
                    }));
                }
            }
        }
        Ok(None)
    }
}
impl Studio {
    pub fn browse(&mut self, purpose: Purpose) -> Result<Task<Msg>> {
        let p = &self.settings.prefs;
        let start = match purpose {
            Purpose::Project(_) => Some(PathBuf::from(&self.location)),
            Purpose::Settings(Pick::Wallpaper) => p
                .wallpaper
                .as_ref()
                .and_then(|x| x.parent())
                .map(Path::to_owned),
            _ => p.notes.clone(),
        }
        .filter(|x| x.is_dir())
        .or_else(|| (!self.project.is_empty()).then(|| PathBuf::from(&self.project)))
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
        let mut picker = Picker {
            purpose,
            dir: PathBuf::new(),
            address: String::new(),
            filter: String::new(),
            entries: vec![],
            hidden: false,
            error: String::new(),
            offset: 0,
        };
        picker.load(&start)?;
        self.picker = Some(picker);
        Ok(iced::widget::operation::focus("picker-filter"))
    }
    pub fn pick(&mut self, a: Action) -> Result<Task<Msg>> {
        let reset = matches!(
            a,
            Action::Go | Action::Enter(_) | Action::Page(_) | Action::Search(_) | Action::Hidden(_)
        );
        let Some(p) = &mut self.picker else {
            return Ok(Task::none());
        };
        match p.change(a) {
            Ok(Some(next)) => {
                self.picker = None;
                return self.handle(next);
            }
            Err(e) => p.error = e.to_string(),
            _ => {}
        }
        Ok(if reset {
            iced::widget::operation::scroll_to(
                "files",
                iced::widget::operation::AbsoluteOffset {
                    x: Some(0.),
                    y: Some(0.),
                },
            )
        } else {
            Task::none()
        })
    }
}
pub fn panel_body(p: &Picker) -> Element<'_, Msg> {
    let mut nav = row![].align_y(Center).spacing(6);
    if let Some(home) = dirs::home_dir() {
        nav = nav.push(icon_btn(Mark::Home, msg(Action::Enter(home))));
    }
    if let Some(parent) = p.dir.parent() {
        nav = nav.push(icon_btn(Mark::Up, msg(Action::Enter(parent.to_owned()))));
    }
    nav = nav
        .push(
            text_input(tr("Lokasi"), &p.address)
                .on_input(|s| msg(Action::Path(s)))
                .on_submit(msg(Action::Go))
                .size(13)
                .style(input_style)
                .padding(10),
        )
        .push(icon_btn(Mark::Arrow, msg(Action::Go)));
    let mut files = column![].spacing(2);
    let count = p.visible().count();
    for e in p.visible().skip(p.offset).take(PAGE) {
        files = files.push(
            button(
                row![
                    icon(e.mark, 17, if e.folder { GOLD } else { MUTED }),
                    text(short(&e.name, 58)).size(14).width(Fill),
                    icon(if e.folder { Mark::Arrow } else { Mark::Tick }, 14, MUTED)
                ]
                .spacing(10)
                .align_y(Center),
            )
            .width(Fill)
            .padding([8, 10])
            .on_press(if e.folder {
                msg(Action::Enter(e.path.clone()))
            } else {
                msg(Action::Path(e.path.display().to_string()))
            })
            .style(move |t: &Theme, state| {
                let mut style = quiet(state, false);
                if p.address == e.path.to_string_lossy() {
                    style.background = Some(t.palette().primary.scale_alpha(0.2).into());
                }
                style
            }),
        );
    }
    if count == 0 {
        files = files.push(container(muted(tr("Tidak ada item yang sesuai."))).padding(16));
    }
    let mut footer = row![mono(format!("{count} item"))]
        .align_y(Center)
        .spacing(6);
    if p.offset > 0 {
        footer = footer.push(link(
            Mark::Up,
            tr("Sebelumnya"),
            msg(Action::Page(p.offset.saturating_sub(PAGE))),
        ));
    }
    if p.offset + PAGE < count {
        footer = footer.push(link(
            Mark::Down,
            tr("Berikutnya"),
            msg(Action::Page(p.offset + PAGE)),
        ));
    }
    let caption = match p.purpose {
        Purpose::Project(true) => tr("Buat MahiLab"),
        _ if p.purpose.folder() => tr("Pilih folder"),
        _ => tr("Buka berkas"),
    };
    footer = footer
        .push(space().width(Fill))
        .push(btn(
            tr("Batal"),
            Some(Msg::Menu(menu::Action::Dismiss)),
            false,
        ))
        .push(btn(caption, Some(msg(Action::Select)), true));
    let mut body = column![
        row![
            icon(Mark::Folder, 20, MUTED),
            title(p.purpose.label(), 18).width(Fill),
            icon_btn(Mark::Close, Msg::Menu(menu::Action::Dismiss))
        ]
        .align_y(Center)
        .spacing(10),
        nav,
        row![
            icon(Mark::Search, 16, MUTED),
            text_input(tr("Cari dalam folder"), &p.filter)
                .id("picker-filter")
                .style(clear_input)
                .on_input(|q| msg(Action::Search(q)))
                .size(14)
                .padding(7),
            switch(p.hidden, tr("Tersembunyi"), |v| msg(Action::Hidden(v)))
        ]
        .align_y(Center)
        .spacing(8),
        divider(),
        scrollable(files).id("files").height(260),
        divider()
    ]
    .spacing(10);
    if !p.error.is_empty() {
        body = body.push(muted(&p.error).color(CORAL));
    }
    body.push(footer).into()
}

#[test]
fn browse_filters_and_selection() -> Result<()> {
    let d = tempfile::tempdir()?;
    let f = d.path().join("a.md");
    std::fs::write(&f, "hi")?;
    std::fs::write(d.path().join("a.png"), "")?;
    std::fs::create_dir(d.path().join(".config"))?;
    let mut p = Picker {
        purpose: Purpose::Settings(Pick::Read),
        dir: PathBuf::new(),
        address: String::new(),
        filter: String::new(),
        entries: vec![],
        hidden: false,
        error: String::new(),
        offset: 0,
    };
    p.load(d.path())?;
    assert_eq!(p.visible().count(), 1);
    p.change(Action::Hidden(true))?;
    assert_eq!(p.visible().count(), 2);
    p.change(Action::Path("a.png".into()))?;
    assert!(p.change(Action::Go).is_err());
    p.change(Action::Path("a.md".into()))?;
    assert!(
        matches!(p.change(Action::Select)?,Some(Msg::Settings(Pref::Picked(Pick::Read,Some(path)))) if path==f)
    );
    Ok(())
}
