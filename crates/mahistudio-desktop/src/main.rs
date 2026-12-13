#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]
mod agents;
mod archive;
mod chat;
mod compact;
mod i18n;
mod look;
mod quotas;
mod settings;
mod team;
mod updates;
mod view;
mod workflow;
use agents::Agent;
use anyhow::{Context, Result, ensure};
use iced::{
    Element, Subscription, Task, Theme,
    widget::{image as picture, text_editor},
    window,
};
use mahistudio_adapters::accounts::{self, Profile, Service};
use mahistudio_adapters::{PRESET, Provider, Registry, check_origin};
use mahistudio_harness::verify;
use mahistudio_orchestrator::{self as engine, Request};
use mahistudio_protocol::{Budget, Role, SystemFact, valid_id};
use mahistudio_vault::{Event, Vault};
use mahistudio_worktrees::Workspace;
use std::{path::PathBuf, time::Duration};
use view::{frame, menu, picker};
use workflow::{Mode, Policy};

const ART: &[u8] = include_bytes!("../../../assets/icons/png/512.png");
const ICON: &[u8] = include_bytes!("../../../assets/icons/png/128.png");
const SYMBOL: &[u8] = include_bytes!("../../../assets/icons/png/32.png");

fn main() -> Result<()> {
    if std::env::args_os().len() > 1 && !after_update() {
        return mahistudio_cli::run();
    }
    #[cfg(target_os = "linux")]
    look::select_renderer()?;
    let png = image::load_from_memory(ICON)?.into_rgba8();
    let icon = window::icon::from_rgba(png.into_raw(), 128, 128)?;
    iced::application(Studio::new, Studio::update, Studio::view)
        .title("MahiStudio")
        .theme(|s: &Studio| view::theme(s.accent()))
        .window(window::Settings {
            icon: Some(icon),
            decorations: false,
            exit_on_close_request: false,
            size: iced::Size::new(1120., 730.),
            min_size: Some(iced::Size::new(900., 620.)),
            position: window::Position::Centered,
            ..Default::default()
        })
        .subscription(Studio::subscriptions)
        .run()?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Welcome,
    Chat,
    Settings,
    Room,
    Changes,
    Crew,
    History,
    Jobs,
}
#[derive(Debug, Clone, Copy)]
enum Field {
    Project,
    Task,
    Goal,
    File,
    Line,
}
#[derive(Debug, Clone)]
enum Msg {
    Language(usize),
    Update(updates::Action),
    Menu(menu::Action),
    Window(frame::Action),
    Resize(iced::Size),
    ToggleSidebar,
    Shortcut(char),
    Expire(u64),
    Global,
    Focus(bool),
    Frame,
    Chat(chat::Action),
    Settings(settings::Action),
    Fetched(Box<Result<settings::Loaded, String>>),
    Renderer(String),
    Tick,
    Browse(bool),
    Pick(picker::Action),
    Selected(PathBuf, bool),
    Open(bool),
    Edit(Field, String),
    Page(Page),
    Archive(archive::Action),
    Load(String),
    NewTask,
    Run,
    Queue,
    Start(bool),
    Worker,
    Check,
    Done(Result<String, String>),
    Team(team::Action),
    Models(Result<Vec<String>, String>),
    Approve,
    Restore(String, String),
    UndoConfirm,
    Ask(Box<Msg>),
    Reload,
}

fn after_update() -> bool {
    std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--after-update")
}

struct Studio {
    updater: updates::Updater,
    size: iced::Size,
    collapsed: bool,
    picker: Option<picker::Picker>,
    dialog: Option<menu::Dialog>,
    menu: Option<menu::Dropdown>,
    note_id: u64,
    launched: bool,
    page: Page,
    project: String,
    location: String,
    git: bool,
    settings: settings::Settings,
    chat: chat::Chat,
    background_image: Option<picture::Handle>,
    video: Option<look::Video>,
    focused: bool,
    task: String,
    goal: String,
    file: String,
    line: String,
    hero: picture::Handle,
    mark: picture::Handle,
    vault: Option<Vault>,
    events: Vec<Event>,
    jobs: Vec<mahistudio_vault::JobStatus>,
    worker: Option<std::process::Child>,
    archive: archive::Archive,
    crew: Registry,
    draft: team::Draft,
    busy: bool,
    note: String,
    problem: bool,
    renderer: String,
    #[cfg(target_os = "linux")]
    light_renderer: bool,
    diff: String,
    inspected: bool,
    confirm_restore: Option<(String, String)>,
}

async fn tokio_delay() {
    tokio::time::sleep(Duration::from_millis(400)).await;
}
fn device(backend: &str, adapter: &str) -> String {
    let lower = adapter.to_lowercase();
    if backend == "tiny-skia"
        || [
            "llvmpipe",
            "swiftshader",
            "lavapipe",
            "software",
            "basic render",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        format!("CPU  /  {backend}")
    } else {
        format!("GPU  /  {backend}")
    }
}

impl Studio {
    fn new() -> (Self, Task<Msg>) {
        i18n::init();
        let state = Self {
            updater: updates::Updater::load(),
            size: iced::Size::new(1120., 730.),
            collapsed: false,
            dialog: None,
            picker: None,
            menu: None,
            note_id: 0,
            launched: false,
            page: Page::Welcome,
            project: String::new(),
            location: String::new(),
            git: false,
            settings: Default::default(),
            chat: Default::default(),
            background_image: None,
            video: None,
            focused: true,
            task: "tugas-1".into(),
            goal: String::new(),
            file: "src/lib.rs".into(),
            line: "1".into(),
            hero: picture::Handle::from_bytes(ART),
            mark: picture::Handle::from_bytes(SYMBOL),
            events: vec![],
            jobs: vec![],
            worker: None,
            archive: Default::default(),
            vault: None,
            crew: Registry::parse(PRESET).expect("valid built-in crew"),
            draft: team::Draft::new(Registry::parse(PRESET).expect("valid preset")),
            busy: false,
            note: String::new(),
            problem: false,
            renderer: "Otomatis".into(),
            #[cfg(target_os = "linux")]
            light_renderer: look::lightweight(),
            diff: String::new(),
            inspected: false,
            confirm_restore: None,
        };
        // Iced's dual compositor requests wgpu first, then tiny-skia. Report what actually started.
        let info = Task::perform(tokio_delay(), |_| Msg::Tick);
        (state, Task::batch([info, Task::done(Msg::Global)]))
    }

    fn subscriptions(&self) -> Subscription<Msg> {
        let updates = if self.busy
            || self.renderer == "Otomatis"
            || self.page == Page::Jobs
            || self.worker.is_some()
        {
            iced::time::every(Duration::from_millis(if self.busy { 800 } else { 1800 }))
                .map(|_| Msg::Tick)
        } else {
            Subscription::none()
        };
        let keys = iced::event::listen_with(|e, _, _| {
            use iced::keyboard::{Event, Key, key::Named};
            match e {
                iced::Event::Keyboard(Event::KeyPressed { key, modifiers, .. }) => match key {
                    Key::Named(Named::Escape) => Some(Msg::Menu(menu::Action::Dismiss)),
                    Key::Named(Named::ArrowDown) => Some(Msg::Menu(menu::Action::Move(true))),
                    Key::Named(Named::ArrowUp) => Some(Msg::Menu(menu::Action::Move(false))),
                    Key::Character(c)
                        if modifiers.command()
                            && matches!(c.as_str(), "n" | "k" | "," | "b" | "f") =>
                    {
                        Some(Msg::Shortcut(c.chars().next()?))
                    }
                    _ => None,
                },
                iced::Event::Window(window::Event::Resized(size)) => Some(Msg::Resize(size)),
                _ => None,
            }
        });
        let sync = if (self.chat.dirty && !self.chat.save_failed)
            || self.chat.pending_search
            || self.chat.pending_find
        {
            iced::time::every(Duration::from_millis(300)).map(|_| Msg::Chat(chat::Action::Sync))
        } else {
            Subscription::none()
        };
        let closing = window::close_requests().map(|_| Msg::Window(frame::Action::Close));
        let quota = if self.page == Page::Settings
            && self.settings.tab == settings::Tab::Quota
            && !self.busy
        {
            iced::time::every(Duration::from_secs(30))
                .map(|_| Msg::Settings(settings::Action::QuotaTimer))
        } else {
            Subscription::none()
        };
        let idle = if self.settings.prefs.idle_suspend
            && !self.busy
            && self.settings.agents.values().any(|a| !a.sleeping())
        {
            iced::time::every(Duration::from_secs(30))
                .map(|_| Msg::Settings(settings::Action::IdleTimer))
        } else {
            Subscription::none()
        };
        let updates = Subscription::batch([updates, keys, sync, closing, quota, idle]);
        if self.settings.prefs.wallpaper.is_none() {
            return updates;
        }
        let focus = window::events().filter_map(|(_, e)| match e {
            window::Event::Focused => Some(Msg::Focus(true)),
            window::Event::Unfocused => Some(Msg::Focus(false)),
            _ => None,
        });
        let frames = if self.video.is_some() {
            iced::time::every(Duration::from_millis(84)).map(|_| Msg::Frame)
        } else {
            Subscription::none()
        };
        Subscription::batch([updates, focus, frames])
    }
    fn coder(&self) -> &str {
        self.events
            .iter()
            .find(|e| e.kind == "approval" || e.kind == "patch")
            .map(|e| e.agent.as_str())
            .or_else(|| self.crew.members(Role::Implementer).next())
            .unwrap_or("coder")
    }
    fn pending(&self) -> bool {
        self.events
            .iter()
            .find(|e| {
                matches!(
                    e.kind.as_str(),
                    "decision" | "start" | "accepted" | "error" | "restored"
                )
            })
            .is_some_and(|e| e.kind == "decision" && e.body == "awaiting_approval")
    }
    fn budget(&self) -> Option<Budget> {
        self.events
            .iter()
            .find(|e| e.kind == "usage")
            .and_then(|e| serde_json::from_str(&e.body).ok())
    }
    fn notify(&mut self, note: impl Into<String>, err: bool) {
        self.note_id += 1;
        self.note = note.into();
        self.problem = err;
    }
    fn refresh(&mut self) -> Result<()> {
        if let Some(v) = &self.vault {
            if self.page == Page::Jobs {
                self.jobs = v.worklist()?;
            } else if matches!(self.page, Page::Room | Page::Changes) {
                self.events = v.war_room(&self.task)?;
            }
        }
        if self.page == Page::Changes {
            self.diff.clear();
            self.inspected = false;
            let ws = Workspace::open(&PathBuf::from(&self.project))?;
            if self.events.iter().any(|e| e.kind == "checkpoint")
                || ws.path(&self.task, self.coder()).is_ok()
            {
                self.diff = ws.diff(&self.task, self.coder())?;
                self.inspected = !self.diff.is_empty();
            }
        }
        Ok(())
    }
    fn open(&mut self, make: bool) -> Result<()> {
        if let Some(v) = &self.vault {
            self.chat.flush(v)?;
        }
        let requested = PathBuf::from(self.location.trim());
        let global = requested.as_os_str().is_empty();
        if make {
            ensure!(!global, "Pilih folder proyek");
            engine::create_project(&requested)?;
        }
        let root = if global {
            PathBuf::new()
        } else {
            requested.canonicalize().context("Lokasi tidak ditemukan")?
        };
        ensure!(global || root.is_dir(), "Pilih folder");
        self.git = !global && Workspace::open(&root).is_ok();
        self.project = root.display().to_string();
        self.location.clear();
        self.chat = Default::default();
        self.settings = Default::default();
        view::set_models(std::iter::empty());
        self.video = None;
        self.background_image = None;
        self.goal = String::new();
        self.task = "tugas-1".into();
        self.file = if !global && root.join("src/lib.rs").exists() {
            "src/lib.rs"
        } else {
            "src/main.rs"
        }
        .into();
        self.line = "1".into();
        self.crew = Registry::parse(PRESET)?;
        self.draft = team::Draft::new(self.crew.clone());
        self.events.clear();
        self.jobs.clear();
        self.archive = Default::default();
        self.diff.clear();
        self.page = if make { Page::Room } else { Page::Chat };
        self.confirm_restore = None;
        self.inspected = false;
        self.vault = None;
        let opened = chat::scope(&self.project);
        let reason = opened
            .as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default();
        self.vault = opened.ok();
        if let Some(v) = &self.vault {
            self.settings = settings::Settings::load(v)?;
            view::set_models(self.settings.prefs.models.iter().map(|m| m.id.as_str()));
            self.chat.restore(v)?;
            if let Some(last) = v.recent("@studio", 1)?.first() {
                self.crew = Registry::parse(&last.body)?;
                self.draft = team::Draft::new(self.crew.clone());
            }

            let mut n = 1;
            while !v.recent(&format!("tugas-{n}"), 1)?.is_empty()
                || v.in_queue(&format!("tugas-{n}"))?
            {
                n += 1
            }
            self.task = format!("tugas-{n}");
            self.notify(
                if make {
                    "Proyek Rust siap. Coba periksa kode sebelum memulai tugas."
                } else {
                    ""
                },
                false,
            );
        } else {
            self.notify(
                format!("Vault tidak tersedia. {reason}. Pemeriksaan lokal tetap aktif."),
                true,
            );
        }
        self.recolor();
        self.reload_wallpaper()?;
        if make {
            self.goal="Gunakan saturating_add untuk mencegah overflow pada total dan tambahkan pengujian batas u32.".into();
        }
        Ok(())
    }

    fn background(
        &mut self,
        label: &str,
        f: impl FnOnce() -> Result<String> + Send + 'static,
    ) -> Task<Msg> {
        self.busy = true;
        self.notify(label, false);
        Task::perform(
            async move {
                tokio::task::spawn_blocking(f)
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r.map_err(|e| format!("{e:#}")))
            },
            Msg::Done,
        )
    }
    fn update(&mut self, msg: Msg) -> Task<Msg> {
        if let Msg::Window(a) = msg {
            if self.updater.installing && matches!(a, frame::Action::Close) {
                return Task::none();
            }
            if matches!(a, frame::Action::Close)
                && let Some(v) = &self.vault
                && let Err(err) = self.chat.flush(v)
            {
                self.menu = None;
                self.picker = None;
                self.dialog(
                    "Draf belum tersimpan",
                    format!("{err} Tutup tanpa menyimpan perubahan terakhir?"),
                    "Tutup",
                    Msg::Window(frame::Action::Close),
                );
                return Task::none();
            }
            if matches!(a, frame::Action::Close) {
                self.chat.stop();
            }
            if matches!(a, frame::Action::Close)
                && let Some(cancel) = &self.settings.login_cancel
            {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            return frame::run(a);
        }
        let prev = self.note_id;
        let system = matches!(
            msg,
            Msg::Tick
                | Msg::Chat(chat::Action::Sync)
                | Msg::Renderer(_)
                | Msg::Frame
                | Msg::Resize(_)
                | Msg::Focus(_)
                | Msg::Global
                | Msg::Update(
                    updates::Action::Checked(..)
                        | updates::Action::Finished(_)
                        | updates::Action::Check(true)
                )
                | Msg::Expire(_)
                | Msg::Done(_)
                | Msg::Fetched(_)
                | Msg::Models(_)
        );
        if !system {
            self.updater.touched = true;
        }
        if self.picker.is_some()
            && !system
            && !matches!(msg, Msg::Pick(_) | Msg::Menu(menu::Action::Dismiss))
        {
            return Task::none();
        }
        if self.dialog.is_some()
            && !system
            && !matches!(
                msg,
                Msg::Menu(menu::Action::Dismiss | menu::Action::Confirm)
            )
        {
            return Task::none();
        }
        if self.menu.is_some()
            && !system
            && !matches!(msg, Msg::Menu(_) | Msg::Settings(settings::Action::Tab(_)))
        {
            return Task::none();
        }
        if matches!(msg, Msg::Settings(settings::Action::Tab(_))) {
            self.menu = None;
        }
        let task = match self.handle(msg) {
            Ok(t) => t,
            Err(e) => {
                self.notify(format!("{e:#}"), true);
                Task::none()
            }
        };
        if self.note_id != prev && !self.note.is_empty() && !self.busy && !self.problem {
            let id = self.note_id;
            Task::batch([
                task,
                Task::perform(
                    async { tokio::time::sleep(Duration::from_secs(5)).await },
                    move |_| Msg::Expire(id),
                ),
            ])
        } else {
            task
        }
    }
    fn handle(&mut self, msg: Msg) -> Result<Task<Msg>> {
        if self.busy
            && !matches!(msg,Msg::Page(Page::Room|Page::Changes) if matches!(self.page,Page::Room|Page::Changes))
            && !matches!(
                msg,
                Msg::Done(_)
                    | Msg::Settings(settings::Action::CancelLogin)
                    | Msg::Chat(chat::Action::Stop | chat::Action::Sync)
                    | Msg::Frame
                    | Msg::Focus(_)
                    | Msg::Fetched(_)
                    | Msg::Resize(_)
                    | Msg::Update(updates::Action::Checked(..) | updates::Action::Finished(_))
                    | Msg::Models(_)
                    | Msg::Tick
                    | Msg::Renderer(_)
            )
        {
            return Ok(Task::none());
        }
        match msg {
            Msg::Window(a)=>return Ok(frame::run(a)),
            Msg::Language(index)=>i18n::select(index)?,
            Msg::Menu(action)=>return self.menu_action(action),
            Msg::Update(action)=>return self.updater_action(action),
            Msg::Resize(size)=>{self.size=size;self.menu=None;}
            Msg::ToggleSidebar=>self.collapsed = !self.collapsed,
            Msg::Shortcut(c)=>{if self.page!=Page::Welcome{
                match c{
                    'b'=>self.collapsed = !self.collapsed,
                    'n'=>return self.chat_action(chat::Action::New),
                    ','=>return self.handle(Msg::Page(Page::Settings)),
                    'f' if self.page==Page::Chat=>return self.chat_action(chat::Action::Locate),
                    'k'=>{self.collapsed=false;return Ok(iced::widget::operation::focus("history-filter"));},
                    _=>{}
                }
            }},
            Msg::Expire(id)=>if self.note_id==id&&!self.busy {self.note.clear();},
            Msg::Focus(focused) => {
                if focused != self.focused {
                    self.focused = focused;
                    if !focused {
                        self.video = None;
                    } else if !self.settings.prefs.saver || self.background_image.is_none() {
                        self.reload_wallpaper()?;
                    }
                }
            }
            Msg::Frame => self.frame()?,
            Msg::Chat(a) => return self.chat_action(a),
            Msg::Settings(a) => return self.configure(a),
            Msg::Fetched(r) => return self.loaded(*r),
            Msg::Global => {
                self.location.clear();
                self.open(false)?;
                return Ok(self.apply_icon());
            }
            Msg::Tick => {
                if self.renderer == "Otomatis" {
                    return Ok(iced::system::information()
                        .map(|i| Msg::Renderer(device(&i.graphics_backend, &i.graphics_adapter))));
                }
                if let Some(worker) = self.worker.as_mut()
                    && let Some(status) = worker.try_wait()?
                {
                    self.worker = None;
                    if self.page == Page::Jobs {
                        if status.success() {
                            self.notify("Pekerja selesai. Buka tugas untuk melihat hasil.", false);
                        } else {
                            self.notify("Pekerja berhenti. Periksa rincian pekerjaan.", true);
                        }
                    }
                }
                if self.page == Page::Chat
                    && self.busy
                    && !self.chat.id.is_empty()
                    && let Some(v) = &self.vault
                    && let Some(event) = v.chat_messages(&self.chat.id, i64::MAX, 1)?.pop()
                    && self.chat.messages.last().is_none_or(|e| e.id != event.id)
                {
                    self.chat.load(v)?;
                    if let Some(job)=&self.chat.progress {
                        self.notify(job.status(self.settings.prefs.partners.len()),false);
                    }
                    return Ok(chat::bottom());
                }
                if self.page != Page::Welcome {
                    self.refresh()?;
                }
            }
            Msg::Renderer(device) => {
                self.renderer=device;
                if !self.launched{
                    self.launched=true;
                    if after_update(){
                        updates::signal_ready()?;
                        if !self.problem{self.notify(format!("MahiStudio {} siap digunakan.",updates::VERSION),false);}
                    }else if self.updater.config.auto&&updates::supported(){
                        return self.updater_action(updates::Action::Check(true));
                    }
                }
            },
            Msg::Edit(field, value) => match field {
                Field::Project => self.location = value,
                Field::Task => {
                    self.task = value;
                    self.events.clear();
                    self.diff.clear();
                    self.inspected = false;
                    self.confirm_restore = None;
                }
                Field::Goal => self.goal = value,
                Field::File => self.file = value,
                Field::Line => self.line = value,
            },
            Msg::Browse(make)=>return self.browse(picker::Purpose::Project(make)),
            Msg::Pick(a)=>return self.pick(a),
            Msg::Selected(path, make) => {
                self.location = path.display().to_string();
                self.open(make)?;
                return Ok(self.apply_icon());
            }

            Msg::Open(make) => {
                ensure!(!self.location.trim().is_empty(), "Pilih folder");
                self.open(make)?;
                return Ok(self.apply_icon());
            }
            Msg::Archive(action) => return self.archive_action(action),
            Msg::Page(p) => {
                self.confirm_restore = None;
                self.inspected = false;
                self.page = p;
                if p == Page::Welcome {
                    self.location.clear();
                    self.notify("", false);
                } else if p == Page::Chat || p == Page::Settings || p == Page::Crew {
                    self.notify("", false);
                    if p == Page::Chat {
                        return Ok(chat::bottom());
                    }
                } else if p == Page::Jobs || p == Page::Room {
                    self.notify("", false);
                    self.refresh()?;
                } else if p == Page::History {
                    self.notify("", false);
                    self.archive.selected = None;
                    self.archive
                        .load(self.vault.as_ref().context("Vault terkunci")?, 0)?;
                } else if p == Page::Changes {
                    self.refresh()?;
                }
            }
            Msg::Check => {
                let project = PathBuf::from(&self.project);
                let task = self.task.clone();
                let agent = self.coder().to_owned();
                ensure!(valid_id(&task), "ID tugas tidak valid");
                let save_history = self.vault.is_some();
                return Ok(self.background("Memeriksa kode di sandbox…", move || {
                    let ws = Workspace::open(&project)?;
                    let slot = project
                        .join(".mahistudio/worktrees")
                        .join(&task)
                        .join(&agent);
                    let dir = if slot.try_exists()? {
                        ws.path(&task, &agent)?
                    } else {
                        project.clone()
                    };
                    let facts = verify(&dir);
                    if save_history {
                        let vault = Vault::open(&project)?;
                        let body = match &facts {
                            Ok(f) => serde_json::to_string(f)?,
                            Err(e) => mahistudio_harness::redact(&e.to_string()),
                        };
                        vault.append(&task, "system", "manual", &body)?;
                    }
                    let facts = facts?;
                    for f in &facts {
                        ensure!(f.ok, "{} gagal. {}", f.check, f.detail);
                    }
                    Ok(facts
                        .iter()
                        .map(|f| format!("{} lulus", f.check))
                        .collect::<Vec<_>>()
                        .join("   /   "))
                }));
            }
            Msg::Worker => {
                ensure!(self.settings.prefs.mode!=Mode::Plan,"Pilih Edit atau Otomatis untuk memulai antrean.");
                use std::process::{Command, Stdio};
                ensure!(
                    self.worker.is_none() && self.jobs.iter().any(|j| j.status == "queued"),
                    "Belum ada pekerjaan menunggu."
                );
                let binary = std::env::current_exe()?
                    .with_file_name(format!("mahistudiod{}", std::env::consts::EXE_SUFFIX));
                let child=Command::new(binary).arg("--project").arg(&self.project).arg("--once")
                    .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
                    .context("Pastikan mahistudiod tersedia di samping aplikasi. Gunakan cargo build --workspace --bins.")?;
                self.worker = Some(child);
                self.notify("Pekerja lokal dimulai.", false);
            }
            Msg::Run | Msg::Queue | Msg::Start(_) => {
                let queued=matches!(msg, Msg::Queue|Msg::Start(true));
                ensure!(self.settings.prefs.mode!=Mode::Plan,"Mode Plan hanya menyusun rencana. Pilih Edit atau Otomatis untuk menjalankan tim.");
                ensure!(
                    valid_id(&self.task) && self.task.as_bytes()[0].is_ascii_alphanumeric(),
                    "Awali ID tugas dengan huruf atau angka. Tanda - dan _ boleh dipakai di tengah."
                );
                ensure!(!self.goal.trim().is_empty(), "Masukkan tujuan tugas.");
                let mut req = Request {
                    task: self.task.clone(),
                    goal: self.goal.clone(),
                    file: self.file.clone().into(),
                    line: self.line.parse().context("Nomor baris tidak valid")?,
                    crew: self.crew.clone(),
                    allowed: self.settings.prefs.allowed(&self.crew)?,
                };
                req.crew.require_distinct()?;
                if self.settings.prefs.policy==Policy::Turbo{
                    req.crew.limits.review_workers=self.settings.prefs.workers();
                }
                if queued {
                    local_only(&req.crew)?;
                }
                let v = self.vault.as_ref().context("Vault terkunci")?;
                ensure!(!v.in_queue(&self.task)?, "Tugas sudah masuk antrean.");
                ensure!(
                    req.line > 0 && !req.file.as_os_str().is_empty() && req.goal.len() <= 2048,
                    "Periksa tujuan, berkas, dan nomor baris."
                );
                if !matches!(msg,Msg::Start(_)) && self.settings.prefs.policy==Policy::RequestReview {
                    self.dialog("Tinjau tugas Git",format!("{} anggota · {} baris {}\n\n{}\n\nTim bekerja di worktree terpisah. Periksa perubahan sebelum menyimpan commit.",req.crew.agents.len(),self.file,self.line,self.goal),if queued{"Antrekan"}else{"Jalankan"},Msg::Start(queued));
                    return Ok(Task::none());
                }
                if queued {
                    ensure!(
                        v.recent(&req.task, 1)?.is_empty(),
                        "Pilih ID tugas baru untuk antrean."
                    );
                    let id = v.enqueue(&req.task, &serde_json::to_string(&req)?)?;
                    self.page = Page::Jobs;
                    self.refresh()?;
                    self.notify(format!("Tugas #{id} masuk antrean lokal."), false);
                    return Ok(Task::none());
                }
                let root = PathBuf::from(&self.project);
                self.inspected = false;
                self.events.clear();
                self.diff.clear();
                return Ok(self.background(
                    "Menyiapkan worktree dan memanggil tim…",
                    move || {
                        let outcome = engine::run(&root, &Vault::open(&root)?, &req)?;
                        Ok(if outcome.status == "awaiting_approval" {
                            "Tinjauan selesai. Buka Perubahan untuk memeriksa patch."
                        } else {
                            "Batas ronde tercapai. Periksa riwayat tugas sebelum melanjutkan."
                        }
                        .into())
                    },
                ));
            }
            Msg::Done(r) => {
                self.busy = false;
                self.chat.progress=None;
                match r {
                    Ok(note) => self.notify(note, false),
                    Err(e) => self.notify(e, true),
                }
                if self.page == Page::Chat {
                    self.chat
                        .load(self.vault.as_ref().context("Vault terkunci")?)?;
                    return Ok(chat::bottom());
                }
                self.refresh()?;
            }
            Msg::NewTask => {
                let mut n = 1;
                let vault = self.vault.as_ref().context("Vault tidak tersedia")?;
                while !vault.recent(&format!("tugas-{n}"), 1)?.is_empty()
                    || vault.in_queue(&format!("tugas-{n}"))?
                {
                    n += 1;
                }
                return self.handle(Msg::Load(format!("tugas-{n}")));
            }
            Msg::Load(task) => {
                self.task = task;
                self.inspected = false;
                self.confirm_restore = None;
                self.diff.clear();
                self.notify("", false);
                self.page = Page::Room;
                self.refresh()?;
                if let Some(info) = self.events.iter().find(|e| e.kind == "target") {
                    let (file, line): (String, usize) = serde_json::from_str(&info.body)?;
                    self.file = file;
                    self.line = line.to_string();
                }
                self.goal = self
                    .events
                    .iter()
                    .find(|e| e.kind == "start")
                    .map(|e| e.body.clone())
                    .unwrap_or_default();
            }
            Msg::Reload => self.refresh()?,
            Msg::Team(action) => return self.team_action(action),
            Msg::Models(result) => {
                self.busy = false;
                match result {
                    Ok(models) => {
                        self.notify(
                            format!(
                                "{} model tersedia. Pilih model lalu simpan tim.",
                                models.len()
                            ),
                            false,
                        );
                        self.draft.models = models;
                    }
                    Err(error) => self.notify(error, true),
                }
            }
            Msg::Approve => {
                ensure!(
                    self.inspected && self.pending(),
                    "Buka dan periksa hasil perubahan dahulu."
                );
                let root = PathBuf::from(&self.project);
                let task = self.task.clone();
                let agent = self.coder().to_owned();
                let seen = self.diff.clone();
                return Ok(self.background(
                    "Mencocokkan hasil tinjauan dengan patch…",
                    move || {
                        let id = engine::approve_seen(
                            &root,
                            &Vault::open(&root)?,
                            &task,
                            Some((&agent, &seen)),
                        )?;
                        Ok(format!(
                            "Commit {} di branch mahistudio/{task}/{agent}.",
                            &id[..10]
                        ))
                    },
                ));
            }
            Msg::Restore(agent, id) => {
                self.dialog("Pulihkan checkpoint?",format!("Perubahan {} akan dicadangkan sebelum kembali ke {}.",agent,mahistudio_harness::clip(&id,10)),"Pulihkan",Msg::UndoConfirm);
                self.confirm_restore=Some((agent,id));
            }
            Msg::Ask(next)=>match *next{
                Msg::Team(team::Action::FromChat)=>self.dialog("Buat draf dari tim chat?", "Draf editor yang belum disimpan akan diganti. Tim aktif tetap sama hingga kamu menyimpan draf baru.", "Buat draf",*next),
                Msg::Settings(settings::Action::Export)=> {
                    let dir=self.settings.prefs.notes.as_ref().context("Pilih folder catatan")?;
                    self.dialog("Ekspor percakapan?",format!("Salinan Markdown berisi pesan, jawaban, dan tinjauan akan disimpan tanpa enkripsi di {}. Folder ini mungkin disinkronkan oleh aplikasi catatan. Draf yang belum dikirim tetap di MahiStudio.",dir.display()),"Ekspor",*next)
                }
                Msg::Approve=>self.dialog("Simpan commit?",format!("Perubahan akan disimpan di branch mahistudio/{}/{}. Branch utama tetap seperti semula.",self.task,self.coder()),"Simpan commit",*next),
                Msg::Settings(settings::Action::LoginAgent(a))=>self.dialog(format!("Login {}?",a.label()),format!("{}\n\nMahiStudio akan mengunduh komponen resmi yang belum tersedia (sekitar {}) dan menjalankannya untuk login. Penyedia dapat membuka browser atau melanjutkan sesi perangkat yang aktif. Setelah terhubung, izin jaringan berlaku sampai keluar atau berganti ruang.\n\nAgen memiliki alat, izin, dan riwayat sendiri. Kamu bertanggung jawab atas penggunaan akun dan biaya. Pengembang MahiStudio tidak bertanggung jawab atas perubahan layanan atau pembatasan oleh penyedia.",a.hint(),a.download()),"Setuju & login",*next),
                Msg::Settings(settings::Action::SignIn(service,_))=>{
                    let (name,note)=match service{
                        Service::ChatGpt=>("Codex via ChatGPT","Akses model mengikuti paket ChatGPT. Codex tersedia bila ada di katalog akun. Pengguna di bawah 18 tahun perlu izin orang tua atau wali."),
                        Service::OpenRouter=>("OpenRouter","Tetapkan batas kredit di OpenRouter sebelum memberi akses.")
                    };
                    self.dialog(format!("Login {name}?"),format!("{note}\n\nLogin berlangsung di browser. Setelah terhubung, koneksi eksternal aktif di ruang ini sampai keluar atau berganti ruang. Akses disimpan di keyring perangkat.\n\nKamu bertanggung jawab atas penggunaan akun dan biayanya. Pengembang MahiStudio tidak bertanggung jawab atas pembatasan atau perubahan layanan oleh penyedia."),if service==Service::ChatGpt{"Continue with ChatGPT"}else{"Setuju & login"},*next)
                }
                Msg::Settings(settings::Action::DetachAgent(a))=>self.dialog(format!("Lepas {}?",a.label()),"Koneksi agen di ruang ini akan ditutup. Riwayat lokal tetap tersimpan. Kelola sesi perangkat melalui penyedia untuk keluar sepenuhnya.","Lepas",*next),
                Msg::Settings(settings::Action::Antigravity)=>self.dialog("Buka Google Antigravity?", "Login, pemakaian akun, dan kuota dikelola oleh Google di aplikasi resminya. Kamu bertanggung jawab atas penggunaan akun dan biaya yang kamu setujui. MahiStudio tidak mengelola layanan pihak ketiga ini dan tidak menerima sesi login atau kuota otomatis.","Saya mengerti, buka",*next),
                Msg::Settings(settings::Action::Disconnect(_))=>self.dialog("Keluar dari akun?", "Koneksi akun dan daftar model di ruang ini akan dilepas. Jika terhubung, MahiStudio akan meminta pencabutan sesi ke ChatGPT. Cabut kunci OpenRouter secara terpisah melalui Kelola pemakaian. Riwayat chat tetap ada.","Keluar",*next),
                Msg::Settings(settings::Action::Forget(ref url))=>self.dialog("Lupakan koneksi?",format!("Model dan kunci untuk {url} akan dihapus dari ruang ini. Riwayat chat tetap tersimpan."),"Lupakan",*next),
                Msg::Settings(settings::Action::Remove(ref n))=>self.dialog("Lepas skill?",format!("{n} akan dilepas dari ruang ini."),"Lepas",*next),
                Msg::Update(updates::Action::Install)=>self.dialog("Perbarui MahiStudio?", "Jendela baru akan terbuka otomatis. Simpan draf chat dan perubahan setelan terlebih dahulu.", "Perbarui",*next),
                _=>{}
            },
            Msg::UndoConfirm => {
                if let Some((agent, id)) = self.confirm_restore.take() {
                    let v = self.vault.as_ref().context("Vault terkunci")?;
                    let ws = Workspace::open(&PathBuf::from(&self.project))?;
                    let safety = ws.snapshot(&self.task, &agent)?;
                    v.append(&self.task, &agent, "checkpoint", &safety)?;
                    ws.restore(&self.task, &agent, &id)?;
                    v.append(&self.task, &agent, "restored", &id)?;
                    self.notify("Checkpoint dipulihkan di worktree agen.", false);
                    self.refresh()?;
                }
            }
        }
        Ok(Task::none())
    }
    fn view(&self) -> Element<'_, Msg> {
        view::render(self)
    }
}
fn local_only(crew: &Registry) -> Result<()> {
    for p in crew.providers.values() {
        if let Provider::Openai { endpoint, .. } = p {
            check_origin(endpoint, &[])?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renderer_labels() {
        assert!(device("tiny-skia", "CPU").starts_with("CPU"));
        assert!(device("Vulkan", "llvmpipe").starts_with("CPU"));
        assert!(device("Metal", "Apple").starts_with("GPU"));
    }
}
