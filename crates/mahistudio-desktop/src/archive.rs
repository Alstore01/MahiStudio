use super::*;
use mahistudio_vault::Session;
pub const PAGE: usize = 16;

#[derive(Default)]
pub struct Archive {
    pub query: String,
    pub filter: String,
    pub sessions: Vec<Session>,
    pub selected: Option<usize>,
    pub events: Vec<Event>,
    pub session_page: usize,
    pub event_page: usize,
    pub expanded: Option<i64>,
    pub group: Option<&'static str>,
}
#[derive(Clone, Debug)]
pub enum Action {
    Query(String),
    Search(usize),
    Select(usize),
    Back,
    Reset,
    Group(&'static str),
    Toggle(i64),
    Reuse,
}
impl Archive {
    pub fn active(&self) -> Option<&Session> {
        self.sessions.get(self.selected?)
    }
    pub fn load(&mut self, vault: &Vault, page: usize) -> Result<()> {
        if let Some(session) = self.active() {
            self.events = vault.filtered(
                session,
                &self.filter,
                self.group.unwrap_or("all"),
                page * PAGE,
                PAGE + 1,
            )?;
            self.event_page = page;
            self.expanded = None;
        } else {
            self.sessions = vault.sessions(&self.query, page * PAGE, PAGE + 1)?;
            self.session_page = page;
        }
        Ok(())
    }
}
impl Studio {
    pub fn archive_action(&mut self, action: Action) -> Result<Task<Msg>> {
        let v = self.vault.as_ref().context("Vault terkunci")?;
        let a = &mut self.archive;
        match action {
            Action::Query(s) => {
                if a.selected.is_some() {
                    a.filter = s;
                } else {
                    a.query = s;
                }
            }
            Action::Search(page) => a.load(v, page)?,
            Action::Select(i) => {
                ensure!(i < a.sessions.len(), "Sesi tidak ditemukan");
                a.selected = Some(i);
                a.group = None;
                a.filter.clear();
                a.load(v, 0)?;
            }
            Action::Group(group) => {
                a.group = Some(group);
                a.load(v, 0)?;
                if group == "patch" {
                    a.expanded = a
                        .events
                        .iter()
                        .find(|e| e.kind == "candidate")
                        .map(|e| e.id);
                }
            }
            Action::Reset => {
                a.group = None;
                if a.selected.is_some() {
                    a.filter.clear()
                } else {
                    a.query.clear()
                }
                a.load(v, 0)?;
            }
            Action::Back => {
                a.selected = None;
                a.events.clear();
                a.load(v, a.session_page)?;
            }
            Action::Toggle(id) => {
                a.expanded = if a.expanded == Some(id) {
                    None
                } else {
                    Some(id)
                }
            }
            Action::Reuse => {
                let session = a.active().context("Pilih sesi")?;
                let goal = session.goal.clone();
                let target = session.target.as_ref().context("Sesi tanpa target")?;
                let (file, line): (String, usize) = serde_json::from_str(target)?;
                let task = self.handle(Msg::NewTask)?;
                self.goal = goal;
                self.file = file;
                self.line = line.to_string();
                self.notify(
                    "Tujuan dan lokasi disalin ke tugas baru. Tim aktif akan digunakan.",
                    false,
                );
                return Ok(task);
            }
        }
        Ok(Task::none())
    }
}
