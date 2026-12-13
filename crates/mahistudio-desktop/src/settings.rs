pub mod catalog;
use super::*;
use mahistudio_adapters::conversation::{self as api, SubscriptionInfo};
use mahistudio_adapters::{
    conversation::{Model, key_name, normalized_endpoint, origin},
    integrations::{self as link, Catalog, Operation, Report, Skill},
};
use serde::{Deserialize, Serialize};
use std::io::Write;
use zeroize::Zeroizing;

// Upgrade existing spaces without rewriting their conversation archives.
fn members<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Vec<Model>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Many(Vec<Model>),
        One(Option<Model>),
    }
    Ok(match Stored::deserialize(d)? {
        Stored::Many(ms) => ms,
        Stored::One(m) => m.into_iter().collect(),
    })
}
fn mode<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Mode, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Current(Mode),
        Plan(bool),
    }
    Ok(match Stored::deserialize(d)? {
        Stored::Current(m) => m,
        Stored::Plan(true) => Mode::Automatic,
        Stored::Plan(false) => Mode::Edit,
    })
}
#[derive(Clone, Serialize, Deserialize)]
pub struct QuotaNote {
    #[serde(default = "legacy_source")]
    pub provider: String,
    #[serde(default)]
    pub reset: Option<i64>,
    pub group: String,
    pub percent: u8,
    pub date: String,
}
fn legacy_source() -> String {
    "Antigravity".into()
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub daily_limit: u32,
    #[serde(alias = "antigravity")]
    pub notes_quota: Vec<QuotaNote>,
    pub reports: std::collections::BTreeMap<String, quotas::Snapshot>,
    pub auto_quota: bool,
    pub idle_suspend: bool,
    pub pins: std::collections::BTreeSet<String>,
    pub primary: Option<Model>,
    #[serde(alias = "partner", deserialize_with = "members")]
    pub partners: Vec<Model>,
    pub models: Vec<Model>,
    pub profiles: Vec<Profile>,
    pub linked_agents: Vec<Agent>,
    pub welcomed: bool,
    pub economy: bool,
    pub share_history: bool,
    pub auto_compact: bool,
    #[serde(alias = "plan", deserialize_with = "mode")]
    pub mode: Mode,
    pub policy: Policy,
    pub parallelism: usize,
    pub continue_on_error: bool,
    pub skill: String,
    pub custom: Vec<Skill>,
    #[serde(skip)]
    pub internet: bool,
    pub color: usize,
    pub saver: bool,
    pub wallpaper: Option<PathBuf>,
    pub notes: Option<PathBuf>,
    pub mcp: String,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            daily_limit: 0,
            notes_quota: Vec::new(),
            reports: Default::default(),
            auto_quota: false,
            idle_suspend: true,
            pins: Default::default(),
            primary: None,
            partners: Vec::new(),
            models: vec![],
            profiles: vec![],
            linked_agents: vec![],
            welcomed: false,
            economy: true,
            share_history: true,
            auto_compact: true,
            mode: Mode::default(),
            policy: Policy::default(),
            parallelism: 2,
            continue_on_error: false,
            skill: "Otomatis".into(),
            custom: vec![],
            internet: false,
            color: 0,
            saver: true,
            wallpaper: None,
            notes: None,
            mcp: "http://127.0.0.1:8000/mcp".into(),
        }
    }
}
impl Preferences {
    pub fn account(&self, m: &Model) -> Option<&Profile> {
        if !m.endpoint.starts_with("account://") {
            return None;
        }
        self.profiles
            .iter()
            .find(|p| p.connected && p.endpoint() == m.endpoint)
    }
    pub fn description(&self, m: &Model) -> String {
        self.account(m)
            .map_or_else(|| m.to_string(), |p| format!("{} · {}", m.id, p.title()))
    }
    pub fn save(&self, v: &Vault) -> Result<()> {
        let data = serde_json::to_string(self)?;
        v.save_preferences(&data)
    }
    pub fn allowed(&self, crew: &Registry) -> Result<Vec<String>> {
        let mut hosts = Vec::new();
        for a in crew.agents.values() {
            if let Provider::Openai {
                endpoint, key_ref, ..
            } = &crew.providers[&a.provider]
            {
                let host = origin(endpoint, self.internet)?;
                if !host.is_empty() {
                    ensure!(
                        self.models
                            .iter()
                            .any(|m| &m.endpoint == endpoint && &m.key == key_ref),
                        "Hubungkan URL API ini melalui Setelan → Model dahulu"
                    );
                }
                hosts.extend(host);
            }
        }
        Ok(hosts)
    }
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Models,
    Accounts,
    Keys,
    Quota,
    Workflow,
    Look,
    Skills,
    Notes,
    Mcp,
    Updates,
}
#[derive(Default)]
pub struct Settings {
    pub agents: std::collections::BTreeMap<Agent, agents::Account>,
    pub pending_agent: Option<Agent>,
    pub agent_model: Option<agents::Model>,
    pub usage: Vec<mahistudio_vault::Meter>,
    pub days: u32,
    pub usage_date: String,
    pub limit_input: String,
    pub group_input: String,
    pub remaining_input: String,
    pub dashboard: quotas::Dashboard,
    pub pending_service: Option<Service>,
    pub login_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    pub router: bool,
    pub api: catalog::Picker,
    pub status: Option<SubscriptionInfo>,
    pub prefs: Preferences,
    pub tab: Tab,
    pub base: String,
    pub key: Zeroizing<String>,
    pub manual: String,
    pub repo: String,
    pub report: Option<Report>,
    pub preview: Option<(Skill, Vec<String>)>,
    pub mcp_url: String,
    pub catalog: Option<Catalog>,
    pub tool: Option<String>,
    pub arguments: String,
    pub confirm: bool,
    pub preview_note: String,
}
#[derive(Clone)]
pub struct Hidden(pub Zeroizing<String>);
impl std::fmt::Debug for Hidden {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("••••")
    }
}
#[derive(Clone, Debug)]
pub enum Action {
    Tab(Tab),
    SignIn(Service, Option<String>),
    CancelLogin,
    Limit(String),
    StoreLimit,
    Period(u32),
    RefreshQuota(Option<String>),
    QuotaTimer,
    IdleTimer,
    IdleSuspend(bool),
    AutoQuota(bool),
    SelectQuota(String),
    QuotaLow(bool),
    QuotaFilter(String),
    Cap(String),
    StoreCap,
    ResetAfter(String),
    Group(String),
    Remaining(String),
    SaveReading,
    RemoveReading(String),
    Antigravity,
    CodeBuddyUsage(bool),
    CopilotUsage,
    LoginAgent(Agent),
    UseAgent(Agent, usize),
    DetachAgent(Agent),
    FilterKeys(String),
    PinApi(catalog::Preset),
    KeyPage(usize),
    Builtin(bool),
    EditNote(String),
    SavedKeys(bool),
    PickKey(Option<catalog::Preset>),
    ProviderSite(catalog::Preset),
    CustomBase(Option<catalog::Preset>),
    Usage(Service),
    RefreshAccount(String, bool),
    Disconnect(String),
    RouterStatus,
    Router(bool),
    RouterWebsite(bool),
    Base(String),
    Key(Hidden),
    Manual(String),
    Connect,
    RefreshPackage,
    Forget(String),
    Internet(bool),
    Economy(bool),
    ShareHistory(bool),
    AutoCompact(bool),
    Parallel(usize),
    KeepGoing(bool),
    Color(usize),
    Saver(bool),
    #[cfg(target_os = "linux")]
    LightRenderer(bool),
    Picker(Pick),
    Picked(Pick, Option<PathBuf>),
    ClearBg,
    Export,
    Repo(String),
    Scan,
    Preview(String),
    Import,
    Remove(String),
    Mcp(String),
    List,
    Read(String),
    Tool(String),
    Args(String),
    Confirm(bool),
    Call,
    Attach,
}
#[derive(Clone, Copy, Debug)]
pub enum Pick {
    Wallpaper,
    Notes,
    Read,
}
#[derive(Debug, Clone)]
pub enum Loaded {
    Models(Vec<Model>, Option<SubscriptionInfo>),
    Connected(agents::Account),
    CopilotUsage(String),
    Account(Profile, Vec<Model>, bool),
    SignedOut(Profile, bool),
    Balances(Vec<(String, Option<quotas::Snapshot>)>),
    Package(SubscriptionInfo, Option<String>),
    Report(Report),
    Preview(Skill, Vec<String>),
    Catalog(Catalog),
    Text(String),
}
impl Settings {
    fn choose_api(&mut self, preset: Option<catalog::Preset>) {
        self.api.selected = preset;
        self.api.builtin = false;
        self.key = Default::default();
        self.status = None;
    }
    pub fn load(v: &Vault) -> Result<Self> {
        let mut prefs: Preferences = if let Some(data) = v.preferences()? {
            serde_json::from_str(&data)?
        } else if let Some(e) = v.recent("@preferences", 1)?.first() {
            serde_json::from_str(&e.body)?
        } else {
            Preferences::default()
        };
        prefs.retain_team();
        prefs.parallelism = prefs.parallelism.clamp(1, mahistudio_adapters::MAX_WORKERS);
        let mut base = "http://127.0.0.1:11434/v1".to_owned();
        let mut router = false;
        if let Some(model) = &prefs.primary
            && prefs.account(model).is_none()
        {
            base = model
                .endpoint
                .trim_end_matches("/chat/completions")
                .to_string();
            router = matches!(base.as_str(), api::MAHI_CLOUD | api::MAHI_LOCAL);
        }
        Ok(Self {
            limit_input: if prefs.daily_limit == 0 {
                String::new()
            } else {
                prefs.daily_limit.to_string()
            },
            days: 1,
            mcp_url: prefs.mcp.clone(),
            base,
            router,
            arguments: "{}".into(),
            prefs,
            ..Self::default()
        })
    }
}
fn open_browser(url: &str) -> Result<()> {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(target_os = "windows") {
        "explorer.exe"
    } else {
        "xdg-open"
    };
    let mut child = std::process::Command::new(opener)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .spawn()
        .context("Tidak bisa membuka browser.")?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
fn export(v: &Vault, id: &str, folder: &std::path::Path) -> Result<PathBuf> {
    ensure!(id.starts_with("@chat-"), "Pilih chat dahulu");
    let dir = folder.canonicalize()?;
    let name = Vault::new_chat_id()?;
    let path = dir.join(format!("MahiStudio-{}.md", &name[6..18]));
    let mut output = tempfile::Builder::new()
        .prefix(".mahi-")
        .tempfile_in(&dir)?;
    output.write_all(b"# MahiStudio\n\n")?;
    let mut after = 0;
    let end = v
        .chat_messages(id, i64::MAX, 1)?
        .pop()
        .context("Chat masih kosong")?
        .id;
    while after < end {
        let next = v.chat_export_page(id, after, end)?;
        ensure!(!next.is_empty(), "Riwayat berubah saat ekspor.");
        for e in next {
            after = e.id;
            writeln!(
                output,
                "## {} · {}\n",
                mahistudio_harness::redact(&e.agent),
                e.kind
            )?;
            for line in mahistudio_harness::redact(&e.body).lines() {
                writeln!(output, "    {line}")?;
            }
            writeln!(output)?;
        }
    }
    output.as_file().sync_all()?;
    output.persist_noclobber(&path)?;
    Ok(path)
}
impl Studio {
    fn fetch(
        &mut self,
        label: &str,
        job: impl FnOnce() -> Result<Loaded> + Send + 'static,
    ) -> Task<Msg> {
        self.busy = true;
        self.notify(label, false);
        Task::perform(
            async move {
                tokio::task::spawn_blocking(job)
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r.map_err(|e| format!("{e:#}")))
            },
            |reply| Msg::Fetched(Box::new(reply)),
        )
    }
    pub fn loaded(&mut self, reply: Result<Loaded, String>) -> Result<Task<Msg>> {
        self.busy = false;
        self.settings.pending_service = None;
        self.settings.pending_agent = None;
        if let Some(cancel) = self.settings.login_cancel.take()
            && cancel.load(std::sync::atomic::Ordering::Relaxed)
            && reply.is_err()
        {
            self.notify("Login dibatalkan.", false);
            return Ok(Task::none());
        }
        let r = reply.map_err(anyhow::Error::msg)?;
        let v = self.vault.as_ref().context("Vault terkunci")?;
        let s = &mut self.settings;
        let message = match r {
            Loaded::CopilotUsage(text) => {
                s.dashboard.copilot = Some(text);
                "Pemakaian sesi Copilot diperbarui.".into()
            }
            Loaded::Connected(account) => {
                let n = account.models.len();
                let source = account.source;
                let name = source.label();
                let mut prefs = s.prefs.clone();
                if !prefs.linked_agents.contains(&source) {
                    prefs.linked_agents.push(source);
                }
                prefs.internet = true;
                prefs.save(v)?;
                s.prefs = prefs;
                s.agents.insert(source, account);
                format!("{name} terhubung · {n} pilihan di menu model chat.")
            }
            Loaded::Account(profile, models, activate) => {
                let mut p = s.prefs.clone();
                let welcome = profile.service == Service::ChatGpt && !p.welcomed;
                let ep = profile.endpoint();
                let n = models.len();
                let selected = models
                    .first()
                    .context("Belum ada model untuk akun ini.")?
                    .clone();
                p.models.retain(|m| m.endpoint != ep);
                p.profiles.retain(|a| a.id != profile.id);
                p.profiles.push(profile);
                p.models.extend(models);
                if activate || p.primary.as_ref().is_none_or(|m| !p.models.contains(m)) {
                    p.primary = Some(selected);
                    p.partners.clear();
                }
                p.retain_team();
                p.internet = true;
                p.welcomed |= welcome;
                p.save(v)?;
                view::set_models(p.models.iter().map(|m| m.id.as_str()));
                s.prefs = p;
                if activate {
                    s.agent_model = None;
                    self.page = Page::Chat;
                }
                if welcome {
                    self.dialog("Akun ChatGPT terhubung","Permintaan yang memenuhi syarat pada model akun ini akan memakai paket atau kredit ChatGPT milikmu. Kelola pemakaian dan izin melalui Setelan → Model → Akun AI.","Mengerti",Msg::Settings(Action::Tab(Tab::Accounts)));
                }
                format!("{n} model akun tersedia di Chat.")
            }
            Loaded::Balances(rows) => {
                let mut count = 0;
                let total = rows.len();
                for (id, snap) in rows {
                    if let Some(snapshot) = snap {
                        s.dashboard.errors.remove(&id);
                        s.prefs.reports.insert(id, snapshot);
                        count += 1;
                    } else {
                        s.dashboard.errors.insert(id);
                    }
                }
                s.prefs.save(v)?;
                s.reload_usage(v)?;
                format!("{count} dari {total} sumber kuota diperbarui.")
            }
            Loaded::SignedOut(profile, confirmed) => {
                s.prefs.reports.remove(&profile.meter_key());
                let ep = profile.endpoint();
                let p = &mut s.prefs;
                p.models.retain(|m| m.endpoint != ep);
                if p.primary.as_ref().is_some_and(|m| m.endpoint == ep) {
                    p.primary = p.models.first().cloned();
                }
                p.profiles.retain(|a| a.id != profile.id);
                if profile.service == Service::ChatGpt {
                    p.profiles.push(profile);
                }
                p.retain_team();
                p.save(v)?;
                view::set_models(p.models.iter().map(|m| m.id.as_str()));
                if confirmed {
                    "Sesi dicabut dan akun dilepas.".into()
                } else {
                    "Keluar lokal. Pencabutan di penyedia belum dikonfirmasi. Cek izin di halaman penyedia.".into()
                }
            }
            Loaded::Models(models, status) => {
                s.status = status;
                ensure!(!models.is_empty(), "Tidak ada model yang diimpor.");
                let n = models.len();
                let endpoint = &models[0].endpoint;
                let mut p = s.prefs.clone();
                p.internet |= s.tab == Tab::Keys;
                p.reports.remove(&models[0].meter_key());
                if let Some(st) = &s.status {
                    quotas::record_router(
                        &mut p,
                        endpoint.trim_end_matches("/chat/completions"),
                        st,
                        v,
                    )?;
                }
                p.models.retain(|m| &m.endpoint != endpoint);
                p.models.extend(models);
                if p.primary.as_ref().is_none_or(|m| !p.models.contains(m)) {
                    p.primary = p.models.first().cloned();
                }
                p.retain_team();
                p.save(v)?;
                view::set_models(p.models.iter().map(|m| m.id.as_str()));
                s.prefs = p;
                if s.tab == Tab::Keys && std::mem::take(&mut s.api.builtin) {
                    format!("{n} ID bawaan disimpan. Akses belum diuji. Pilih model di Chat.")
                } else {
                    format!("{n} model diimpor. Akses tiap model mengikuti izin penyedia.")
                }
            }
            Loaded::Package(status, error) => {
                quotas::record_router(
                    &mut s.prefs,
                    s.api.selected.map_or(s.base.as_str(), |a| a.base),
                    &status,
                    v,
                )?;
                s.prefs.save(v)?;
                s.status = Some(status);
                if let Some(reason) = error {
                    self.notify(format!("Status diterima. Impor gagal. {reason}"), true);
                    return Ok(Task::none());
                }
                "Status paket diperbarui. Koneksi model tetap sama.".into()
            }
            Loaded::Report(report) => {
                s.report = Some(report);
                "Daftar berkas diperiksa. Baca peringatan dan pratinjau skill.".into()
            }
            Loaded::Preview(skill, flags) => {
                s.preview = Some((skill, flags));
                "Pratinjau tersedia di bawah daftar.".into()
            }
            Loaded::Catalog(c) => {
                s.catalog = Some(c);
                s.prefs.mcp = s.mcp_url.clone();
                s.prefs.save(v)?;
                "MCP terhubung.".into()
            }
            Loaded::Text(t) => {
                s.preview_note = t;
                "Tinjau isi sebelum melampirkan ke chat.".into()
            }
        };
        self.notify(message, false);
        Ok(Task::none())
    }
    pub fn configure(&mut self, a: Action) -> Result<Task<Msg>> {
        use Action::*;
        if !matches!(a, QuotaTimer | IdleTimer) {
            self.notify("", false);
        }
        if let Tab(tab) = a {
            if tab == self::Tab::Quota {
                let v = self.vault.as_ref().context("Vault terkunci")?;
                self.settings.reload_usage(v)?;
            }
            if tab == self::Tab::Keys || self.settings.tab == self::Tab::Keys {
                self.settings.choose_api(None);
            }
            self.settings.tab = tab;
            self.settings.confirm = false;
            self.page = Page::Settings;
            let scroll = iced::widget::operation::scroll_to(
                "settings-content",
                iced::widget::operation::AbsoluteOffset {
                    x: Some(0.),
                    y: Some(0.),
                },
            );
            if tab == self::Tab::Quota {
                return Ok(Task::batch([scroll, self.configure(QuotaTimer)?]));
            }
            return Ok(scroll);
        }
        let v = self.vault.as_ref().context("Vault terkunci")?;
        let s = &mut self.settings;
        let p = &mut s.prefs;
        match a {
            Tab(_) => return Ok(Task::none()),
            Period(days) => {
                s.days = days;
                s.reload_usage(v)?;
            }
            IdleSuspend(on) => {
                p.idle_suspend = on;
                p.save(v)?;
            }
            IdleTimer => {
                if p.idle_suspend {
                    for a in s.agents.values() {
                        a.suspend(Duration::from_secs(300));
                    }
                }
            }
            QuotaTimer => {
                if self.page != Page::Settings || s.tab != self::Tab::Quota {
                    return Ok(Task::none());
                }
                s.reload_usage(v)?;
                if s.prefs.auto_quota
                    && s.prefs.internet
                    && quotas::now() - s.dashboard.last_sync >= 300
                    && !quotas::targets(&s.prefs).is_empty()
                {
                    return self.configure(RefreshQuota(None));
                }
            }
            RefreshQuota(one) => {
                let mut list = quotas::targets(p);
                list.retain(|k, _| one.as_ref().is_none_or(|i| k == i));
                if list.is_empty() {
                    s.reload_usage(v)?;
                    self.notify(
                        "Data lokal diperbarui. Belum ada koneksi yang menyediakan saldo otomatis.",
                        false,
                    );
                } else {
                    ensure!(
                        p.internet,
                        "Aktifkan izin koneksi di Akun AI sebelum menyinkronkan kuota."
                    );
                    let root = self.project.clone();
                    s.dashboard.last_sync = quotas::now();
                    return Ok(self.fetch("Memperbarui saldo penyedia…", move || {
                        Ok(Loaded::Balances(quotas::sync(&chat::scope(&root)?, list)?))
                    }));
                }
            }
            AutoQuota(on) => {
                p.auto_quota = on;
                p.save(v)?;
                if on {
                    return self.configure(QuotaTimer);
                }
            }
            QuotaLow(on) => s.dashboard.low = on,
            QuotaFilter(q) => {
                if q.len() <= 128 {
                    s.dashboard.query = q;
                }
            }
            SelectQuota(id) => {
                s.dashboard.selected = if s.dashboard.selected.as_ref() == Some(&id) {
                    None
                } else {
                    Some(id.clone())
                };
                s.dashboard.cap = s
                    .dashboard
                    .state
                    .caps
                    .get(&id)
                    .map(|n| n.to_string())
                    .unwrap_or_default();
                s.group_input.clear();
                s.remaining_input.clear();
                s.dashboard.reset.clear();
            }
            Cap(value) => {
                if value.len() <= 9 && value.bytes().all(|c| c.is_ascii_digit()) {
                    s.dashboard.cap = value;
                }
            }
            StoreCap => {
                let id = s.dashboard.selected.as_deref().context("Pilih akun.")?;
                v.set_account_cap(id, s.dashboard.cap.parse().unwrap_or(0))?;
                s.reload_usage(v)?;
                self.notify("Batas harian akun tersimpan.", false);
            }
            ResetAfter(value) => {
                if value.len() <= 5 && value.bytes().all(|b| b.is_ascii_digit()) {
                    s.dashboard.reset = value;
                }
            }
            Limit(t) => {
                if t.len() <= 9 && t.bytes().all(|b| b.is_ascii_digit()) {
                    s.limit_input = t;
                }
            }
            StoreLimit => {
                let mut next = p.clone();
                next.daily_limit = s.limit_input.parse().unwrap_or(0);
                next.save(v)?;
                *p = next;
                self.notify("Batas harian ruang ini tersimpan.", false);
            }
            Group(t) => {
                if t.chars().count() <= 55 {
                    s.group_input = t;
                }
            }
            Remaining(t) => {
                if t.len() <= 3 && t.bytes().all(|b| b.is_ascii_digit()) {
                    s.remaining_input = t;
                }
            }
            SaveReading => {
                let group = mahistudio_harness::redact(s.group_input.trim());
                ensure!(
                    !group.is_empty(),
                    "Isi nama kelompok model, misalnya Gemini · mingguan."
                );
                let percent = s
                    .remaining_input
                    .parse::<u8>()
                    .ok()
                    .filter(|p| *p <= 100)
                    .context("Isi persentase 0 hingga 100.")?;
                let provider = s.dashboard.selected.clone().context("Pilih penyedia.")?;
                let reset = s
                    .dashboard
                    .reset
                    .parse::<i64>()
                    .ok()
                    .filter(|m| *m > 0)
                    .map(|m| quotas::now() + m * 60);
                let mut next = p.clone();
                next.notes_quota
                    .retain(|r| r.provider != provider || !r.group.eq_ignore_ascii_case(&group));
                next.notes_quota.insert(
                    0,
                    QuotaNote {
                        provider,
                        reset,
                        group,
                        percent,
                        date: v.clock_label()?,
                    },
                );
                next.save(v)?;
                *p = next;
                s.remaining_input.clear();
                s.group_input.clear();
                s.dashboard.reset.clear();
            }
            RemoveReading(group) => {
                let mut next = p.clone();
                next.notes_quota.retain(|r| {
                    Some(&r.provider) != s.dashboard.selected.as_ref() || r.group != group
                });
                next.save(v)?;
                *p = next;
            }
            CodeBuddyUsage(cn) => open_browser(if cn {
                "https://www.codebuddy.cn/"
            } else {
                "https://www.codebuddy.ai/"
            })?,
            CopilotUsage => {
                ensure!(p.internet, "Izinkan jaringan dahulu.");
                let account = s
                    .agents
                    .get(&Agent::Copilot)
                    .cloned()
                    .context("Hubungkan Copilot terlebih dahulu.")?;
                return Ok(self.fetch("Meminta /usage dari sesi Copilot…", move || {
                    Ok(Loaded::CopilotUsage(account.copilot_usage()?))
                }));
            }
            Antigravity => {
                if cfg!(target_os = "linux")
                    && std::path::Path::new("/usr/share/applications/antigravity-ide.desktop")
                        .is_file()
                {
                    let mut child = std::process::Command::new("/usr/bin/gtk-launch")
                        .arg("antigravity-ide.desktop")
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                        .context("Tidak bisa membuka Antigravity IDE.")?;
                    std::thread::spawn(move || {
                        let _ = child.wait();
                    });
                } else {
                    open_browser("https://antigravity.google/")?;
                }
            }
            FilterKeys(query) => {
                s.api.query = query;
                s.api.page = 0;
            }
            SavedKeys(saved) => {
                s.api.saved_only = saved;
                s.api.page = 0;
            }
            KeyPage(page) => {
                s.api.page = page;
            }
            PinApi(provider) => {
                let value = provider.base;
                if !p.pins.remove(value) {
                    p.pins.insert(value.into());
                }
                p.save(v)?;
                s.api.page = 0;
            }
            Builtin(on) => {
                s.api.builtin = on;
            }
            EditNote(group) => {
                if let Some(n) = p.notes_quota.iter().find(|n| {
                    n.group == group && s.dashboard.selected.as_ref() == Some(&n.provider)
                }) {
                    s.group_input = n.group.clone();
                    s.remaining_input = n.percent.to_string();
                    s.dashboard.reset = n
                        .reset
                        .filter(|r| *r > quotas::now())
                        .map(|r| ((r - quotas::now() + 59) / 60).to_string())
                        .unwrap_or_default();
                }
            }
            PickKey(provider) => {
                ensure!(s.tab == self::Tab::Keys, "Buka API Key lebih dulu.");
                s.choose_api(provider);
                return Ok(iced::widget::operation::scroll_to(
                    "settings-content",
                    iced::widget::operation::AbsoluteOffset {
                        x: Some(0.),
                        y: Some(0.),
                    },
                ));
            }
            ProviderSite(provider) => open_browser(provider.portal)?,
            CustomBase(provider) => {
                s.base = provider
                    .map_or("http://127.0.0.1:11434/v1", |p| p.base)
                    .into();
                s.router = s.base == api::MAHI_CLOUD;
                s.key = Default::default();
                s.manual.clear();
                s.status = None;
                return self.configure(Action::Tab(self::Tab::Models));
            }
            LoginAgent(source) => {
                let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                s.pending_agent = Some(source);
                s.login_cancel = Some(cancel.clone());
                return Ok(self.fetch(&format!("Menyiapkan {}. Unduhan awal sekitar {}. Lanjutkan di browser jika diminta.",source.label(),source.download()),move||{
                    Ok(Loaded::Connected(agents::Account::login(source,&cancel)?))
                }));
            }
            UseAgent(source, index) => {
                let m = s
                    .agents
                    .get(&source)
                    .and_then(|a| a.models.get(index))
                    .context("Hubungkan kembali agen ini.")?;
                ensure!(p.internet, "Izinkan koneksi eksternal terlebih dahulu.");
                s.agent_model = Some(m.clone());
                self.page = Page::Chat;
                self.notify(
                    format!(
                        "{} aktif. Riwayat penyedia lain tetap lokal.",
                        source.label()
                    ),
                    false,
                );
            }
            DetachAgent(source) => {
                p.linked_agents.retain(|a| *a != source);
                p.save(v)?;
                if s.agent_model.as_ref().is_some_and(|m| m.source == source) {
                    s.agent_model = None;
                }
                s.agents.remove(&source);
                if source == Agent::Copilot {
                    s.dashboard.copilot = None;
                }
                self.notify(
                    format!(
                        "{} dilepas dari ruang ini. Sesi perangkat dikelola oleh penyedia.",
                        source.label()
                    ),
                    false,
                );
            }
            SignIn(service, previous) => {
                let prior = previous
                    .map(|id| {
                        p.profiles
                            .iter()
                            .find(|a| a.id == id && a.service == service)
                            .cloned()
                            .context("Profil akun tidak ditemukan.")
                    })
                    .transpose()?;
                let root = self.project.clone();
                let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                s.pending_service = Some(service);
                s.login_cancel = Some(cancel.clone());
                return Ok(self.fetch(
                    "Lanjutkan di browser. Kembali ke MahiStudio setelah menyetujui akses.",
                    move || {
                        let v = chat::scope(&root)?;
                        let (profile, models) =
                            accounts::login(&v, service, prior.as_ref(), &cancel, open_browser)?;
                        Ok(Loaded::Account(profile, models, false))
                    },
                ));
            }
            CancelLogin => {
                if let Some(cancel) = &s.login_cancel {
                    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            RefreshAccount(id, use_it) => {
                ensure!(p.internet, "Aktifkan izin koneksi untuk sesi ini.");
                let mut profile = p
                    .profiles
                    .iter()
                    .find(|a| a.id == id && a.connected)
                    .cloned()
                    .context("Masuk dahulu.")?;
                let root = self.project.clone();
                return Ok(self.fetch("Memuat katalog akun…", move || {
                    let models = profile.refresh(&chat::scope(&root)?)?;
                    Ok(Loaded::Account(profile, models, use_it))
                }));
            }
            Disconnect(id) => {
                let mut profile = p
                    .profiles
                    .iter()
                    .find(|a| a.id == id && a.connected)
                    .cloned()
                    .context("Profil tidak ditemukan.")?;
                let root = self.project.clone();
                let online = p.internet;
                return Ok(self.fetch("Melepas akun…", move || {
                    let revoked = profile.sign_out(&chat::scope(&root)?, online)?;
                    Ok(Loaded::SignedOut(profile, revoked))
                }));
            }
            Usage(service) => open_browser(service.usage())?,
            RouterStatus => {
                let _task = self.configure(Action::Router(true))?;
                return self.configure(Action::Tab(self::Tab::Models));
            }
            RouterWebsite(buy) => {
                let url = if buy {
                    "https://t.me/mahicenterrouterbot?start=buy"
                } else {
                    "https://mahirouter.cv/docs.html"
                };
                open_browser(url)?;
            }
            Router(cloud) => {
                s.base = if cloud {
                    api::MAHI_CLOUD
                } else {
                    api::MAHI_LOCAL
                }
                .into();
                s.key = Default::default();
                s.router = true;
                s.status = None;
                s.manual.clear();
            }
            Base(b) => {
                s.base = b;
                s.key = Default::default();
                s.router = false;
                s.status = None;
            }
            Key(k) => {
                s.key = k.0;
                s.status = None;
            }
            Manual(m) => s.manual = m,
            Internet(b) => {
                p.internet = b;
                if !b {
                    s.agent_model = None;
                    s.dashboard.copilot = None;
                    s.agents.clear();
                }
            }
            Connect | RefreshPackage => {
                let refresh = matches!(a, RefreshPackage);
                ensure!(!refresh || s.router, "Pilih MahiRouter");
                s.status = None;
                let preset = if s.tab == self::Tab::Keys {
                    Some(s.api.selected.context("Pilih penyedia API.")?)
                } else {
                    None
                };
                let ep = normalized_endpoint(preset.map_or(s.base.as_str(), |p| p.base))?;
                let internet = p.internet || preset.is_some();
                let allowed = origin(&ep, internet)?;
                let key = key_name(&ep);
                let entered = std::mem::take(&mut s.key);
                let saved = p
                    .models
                    .iter()
                    .any(|m| m.endpoint == ep && m.key.as_ref() == Some(&key));
                ensure!(
                    preset.is_none() || saved || !entered.trim().is_empty(),
                    "Isi API key penyedia yang dipilih."
                );
                let router = preset.map_or(s.router, |p| p.base == api::MAHI_CLOUD);
                let root = self.project.clone();
                let manual = if preset.is_some() {
                    String::new()
                } else {
                    s.manual.trim().to_owned()
                };
                let fallback = preset.filter(|a| s.api.builtin && !a.ids().is_empty() && !saved);
                let existing: Vec<_> = if manual.is_empty() {
                    Vec::new()
                } else {
                    p.models
                        .iter()
                        .filter(|m| m.endpoint == ep && m.id != manual)
                        .map(|m| m.id.clone())
                        .collect()
                };
                let progress = if fallback.is_some() {
                    "Menyimpan daftar bawaan…"
                } else if refresh {
                    "Memeriksa langganan…"
                } else {
                    "Mengimpor model dari server…"
                };
                return Ok(self.fetch(progress, move || {
                    let vault = chat::scope(&root)?;
                    let token = if !entered.trim().is_empty() {
                        Some(Zeroizing::new(entered.trim().to_owned()))
                    } else if saved {
                        Some(vault.get_secret(&key)?)
                    } else {
                        None
                    };
                    let status = if router {
                        Some(api::subscription(
                            &ep,
                            token.as_ref().context("Isi kunci langganan MahiRouter")?,
                            internet,
                        )?)
                    } else {
                        None
                    };
                    if refresh && let Some(info) = status {
                        return Ok(Loaded::Package(info, None));
                    }
                    let mut ids = if let Some(a) = fallback {
                        a.ids().iter().map(|id| id.to_string()).collect()
                    } else if manual.is_empty() {
                        match api::directory(&ep, &allowed, token.as_ref().map(|k| k.as_str())) {
                            Ok(ids) => ids,
                            Err(err) => match status {
                                Some(info) => {
                                    return Ok(Loaded::Package(info, Some(err.to_string())));
                                }
                                None => return Err(err),
                            },
                        }
                    } else {
                        ensure!(
                            manual.len() <= 200 && !manual.chars().any(char::is_control),
                            "ID model tidak valid"
                        );
                        let mut ids = vec![manual.clone()];
                        ids.extend(existing);
                        ids
                    };
                    if let Some(info) = &status {
                        info.restrict(&mut ids);
                    }
                    if ids.is_empty()
                        && let Some(info) = status
                    {
                        return Ok(Loaded::Package(
                            info,
                            Some("Tidak ada model untuk paket ini.".into()),
                        ));
                    }
                    let key_ref = token.as_ref().map(|_| key.clone());
                    let models: Vec<_> = ids
                        .into_iter()
                        .map(|id| Model {
                            endpoint: ep.clone(),
                            id,
                            key: key_ref.clone(),
                        })
                        .collect();
                    if !entered.trim().is_empty() {
                        vault.set_secret(&key, entered.trim())?;
                    }
                    Ok(Loaded::Models(models, status))
                }));
            }
            Forget(endpoint) => {
                s.key = Default::default();
                s.status = None;
                if p.models
                    .iter()
                    .any(|m| m.endpoint == endpoint && m.key.is_some())
                {
                    v.delete_secret(&key_name(&endpoint))?;
                }
                if let Some(model) = p.models.iter().find(|m| m.endpoint == endpoint) {
                    p.reports.remove(&model.meter_key());
                }
                p.models.retain(|m| m.endpoint != endpoint);
                if p.primary.as_ref().is_some_and(|m| m.endpoint == endpoint) {
                    p.primary = p.models.first().cloned();
                }
                p.retain_team();
                p.save(v)?;
                view::set_models(p.models.iter().map(|m| m.id.as_str()));
            }
            Parallel(n) => {
                p.parallelism = n.clamp(1, mahistudio_adapters::MAX_WORKERS);
                p.save(v)?;
            }
            KeepGoing(on) => {
                p.continue_on_error = on;
                p.save(v)?;
            }
            AutoCompact(on) => {
                p.auto_compact = on;
                p.save(v)?;
            }
            ShareHistory(on) => {
                p.share_history = on;
                p.save(v)?;
            }
            Economy(b) => {
                p.economy = b;
                p.save(v)?;
            }
            Color(n) => {
                p.color = n;
                p.save(v)?;
                self.recolor();
                return Ok(self.apply_icon());
            }
            #[cfg(target_os = "linux")]
            LightRenderer(on) => {
                look::set_lightweight(on)?;
                self.light_renderer = on;
                self.notify("Pilihan tampilan disimpan untuk semua ruang. Berlaku saat aplikasi dibuka kembali.",false);
            }
            Saver(b) => {
                p.saver = b;
                p.save(v)?;
                self.reload_wallpaper()?;
            }
            ClearBg => {
                p.wallpaper = None;
                p.save(v)?;
                self.reload_wallpaper()?;
            }
            Picker(kind) => return self.browse(picker::Purpose::Settings(kind)),
            Picked(_, None) => {}
            Picked(Pick::Notes, Some(dir)) => {
                p.notes = Some(dir.canonicalize()?);
                p.save(v)?;
            }
            Picked(Pick::Wallpaper, Some(path)) => {
                p.wallpaper = Some(path.canonicalize()?);
                p.save(v)?;
                self.reload_wallpaper()?;
            }
            Picked(Pick::Read, Some(path)) => {
                ensure!(
                    path.is_file() && path.metadata()?.len() <= 65536 && !path.is_symlink(),
                    "Pilih catatan biasa hingga 64 KiB"
                );
                ensure!(
                    matches!(
                        path.extension().and_then(|e| e.to_str()),
                        Some("md" | "markdown" | "txt")
                    ),
                    "Pilih catatan teks"
                );
                s.preview_note = mahistudio_harness::redact(&std::fs::read_to_string(path)?);
            }
            Export => {
                let path = export(
                    v,
                    &self.chat.id,
                    p.notes.as_ref().context("Pilih folder catatan")?,
                )?;
                self.notify(format!("Tersimpan di {}", path.display()), false);
            }
            Repo(url) => {
                s.repo = url;
                s.preview = None;
                s.report = None;
            }
            Scan => {
                s.preview = None;
                s.report = None;
                let url = s.repo.clone();
                return Ok(
                    self.fetch("Membaca daftar berkas publik di GitHub…", move || {
                        Ok(Loaded::Report(link::scan_repo(&url)?))
                    }),
                );
            }
            Preview(name) => {
                let report = s.report.clone().context("Pindai repo dahulu")?;
                s.preview = None;
                return Ok(self.fetch("Membaca SKILL.md…", move || {
                    let (skill, flags) = link::preview_skill(&report, &name)?;
                    Ok(Loaded::Preview(skill, flags))
                }));
            }
            Import => {
                let (skill, flags) = s.preview.as_ref().context("Pilih SKILL.md")?;
                ensure!(flags.is_empty(), "Skill ditahan karena peringatan.");
                let mut next = p.clone();
                next.custom.retain(|x| x.name != skill.name);
                next.custom.push(skill.clone());
                next.save(v)?;
                *p = next;
                self.notify(
                    "Skill tersimpan. Pilih di Chat untuk menggunakannya.",
                    false,
                );
            }
            Remove(name) => {
                if p.skill == name {
                    p.skill = "Otomatis".into();
                }
                p.custom.retain(|x| x.name != name);
                p.save(v)?;
            }
            Mcp(url) => {
                s.mcp_url = url;
                s.catalog = None;
                s.tool = None;
                s.confirm = false;
                s.preview_note.clear();
            }
            Tool(tool) => {
                s.tool = Some(tool);
                s.confirm = false;
            }
            Args(args) => {
                s.arguments = args;
                s.confirm = false;
            }
            Confirm(b) => s.confirm = b,
            List | Read(_) | Call => {
                let endpoint = s.mcp_url.trim().to_owned();
                let op = match a {
                    Read(uri) => Operation::Read(uri),
                    Call => {
                        ensure!(s.confirm, "Tinjau argumen dan setujui dahulu");
                        let name = s.tool.clone().context("Pilih tool")?;
                        let args: serde_json::Value = serde_json::from_str(&s.arguments)?;
                        ensure!(args.is_object(), "Argumen harus objek JSON");
                        Operation::Call(name, args)
                    }
                    _ => {
                        s.catalog = None;
                        s.tool = None;
                        Operation::List
                    }
                };
                s.preview_note.clear();
                s.confirm = false;
                return Ok(self.fetch("Menghubungi MCP lokal…", move || {
                    Ok(match link::mcp(&endpoint, op)? {
                        link::ResultData::Catalog(c) => Loaded::Catalog(c),
                        link::ResultData::Text(t) => Loaded::Text(t),
                    })
                }));
            }
            Attach => {
                self.chat.attachment = std::mem::take(&mut s.preview_note);
                self.page = Page::Chat;
            }
        }
        Ok(Task::none())
    }
}

#[test]
fn markdown_export_preserves_every_page_and_never_overwrites() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let v = Vault::open_with_key(&dir.path().join("notes.db"), &[1; 32])?;
    let id = Vault::new_chat_id()?;
    for i in 0..133 {
        v.append(&id, "user", "user", &format!("message {i}"))?;
    }
    let a = export(&v, &id, dir.path())?;
    let b = export(&v, &id, dir.path())?;
    assert_ne!(a, b);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&a)?.permissions().mode() & 0o077, 0);
    }
    let text = std::fs::read_to_string(a)?;
    assert_eq!(text.matches("## user").count(), 133);
    assert!(text.find("message 0").unwrap() < text.find("message 132").unwrap());
    Ok(())
}

#[test]
fn reopen_router_without_restoring_network_permission() -> Result<()> {
    let d = tempfile::tempdir()?;
    let path = d.path().join("db");
    let vault = Vault::open_with_key(&path, &[1; 32])?;
    let ep = normalized_endpoint("https://mahirouter.cv/v1")?;
    let model = Model {
        id: "mahi/demo".into(),
        key: Some(key_name(&ep)),
        endpoint: ep,
    };
    let mut prefs = Preferences {
        primary: Some(model.clone()),
        models: vec![model],
        internet: true,
        share_history: false,
        auto_compact: false,
        ..Default::default()
    };
    prefs.save(&vault)?;
    prefs.color = 4;
    prefs.save(&vault)?;
    drop(vault);
    let vault = Vault::open_with_key(&path, &[1; 32])?;
    assert!(vault.recent("@preferences", 10)?.is_empty());
    let settings = Settings::load(&vault)?;
    assert!(!settings.prefs.share_history && !settings.prefs.auto_compact);
    assert_eq!(settings.prefs.color, 4);
    assert!(settings.router);
    assert_eq!(settings.base, "https://mahirouter.cv/v1");
    assert!(!settings.prefs.internet);
    assert!(settings.key.is_empty());
    Ok(())
}
