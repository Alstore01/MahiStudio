use super::*;
use mahistudio_adapters::Agent;

#[derive(Clone, Debug)]
pub enum Action {
    FromChat,
    Select(String),
    Assign(mahistudio_adapters::conversation::Model),
    Add(Role),
    Remove,
    Name(String),
    Prompt(text_editor::Action),
    Provider(String),
    Separate,
    Model(String),
    Endpoint(String),
    Discover,
    LineEdit(bool),
    Workers(usize),
    Rounds(String),
    Tokens(String),
    Output(String),
    Preset(usize),
    Reset,
    Advanced,
    Raw(text_editor::Action),
    Save,
}

pub struct Draft {
    pub config: Registry,
    pub selected: String,
    pub name: String,
    pub prompt: text_editor::Content,
    pub models: Vec<String>,
    pub rounds: String,
    pub tokens: String,
    pub output: String,
    pub raw: Option<text_editor::Content>,
    pub dirty: bool,
}
impl Draft {
    fn from_chat(p: &settings::Preferences, base: &Registry) -> Result<Self> {
        ensure!(
            p.primary.is_some() && !p.partners.is_empty(),
            "Pilih minimal dua model di Chat."
        );
        let mut conf = Registry {
            limits: base.limits.clone(),
            providers: Default::default(),
            agents: Default::default(),
        };
        let template = Registry::parse(PRESET)?;
        for (i, m) in p.team().enumerate() {
            ensure!(
                p.account(m).is_none(),
                "Akun browser saat ini tersedia di chat. Pilih model HTTP untuk War Room."
            );
            let (name, mut agent) = if i == 0 {
                ("coder".to_string(), template.agents["coder"].clone())
            } else {
                (format!("reviewer{i}"), template.agents["critic"].clone())
            };
            agent.provider = format!("model{i}");
            conf.providers.insert(agent.provider.clone(), m.provider());
            conf.agents.insert(name, agent);
        }
        conf.require_distinct()?;
        conf.validate()?;
        let mut draft = Self::new(conf);
        draft.dirty = true;
        Ok(draft)
    }
    pub fn new(conf: Registry) -> Self {
        let name = conf
            .members(Role::Implementer)
            .next()
            .expect("validated team")
            .to_owned();
        Self {
            selected: name.clone(),
            prompt: text_editor::Content::with_text(&conf.agents[&name].prompt),
            name,
            rounds: conf.limits.rounds.to_string(),
            tokens: conf.limits.tokens.to_string(),
            output: conf.limits.output.to_string(),
            config: conf,
            models: vec![],
            raw: None,
            dirty: false,
        }
    }
    pub fn provider(&self) -> &Provider {
        &self.config.providers[&self.config.agents[&self.selected].provider]
    }
    fn provider_mut(&mut self) -> &mut Provider {
        self.config
            .providers
            .get_mut(&self.config.agents[&self.selected].provider)
            .unwrap()
    }
    fn commit_agent(&mut self) -> Result<()> {
        ensure!(
            valid_id(&self.name) && self.name != "system",
            "Gunakan 1–48 huruf, angka, - atau _ untuk nama agen."
        );
        ensure!(
            self.selected == self.name || !self.config.agents.contains_key(&self.name),
            "Nama agen sudah digunakan."
        );
        let mut agent = self.config.agents.remove(&self.selected).unwrap();
        agent.prompt = self.prompt.text();
        self.selected.clone_from(&self.name);
        self.config.agents.insert(self.name.clone(), agent);
        Ok(())
    }
    fn select(&mut self, name: String) {
        self.prompt = text_editor::Content::with_text(&self.config.agents[&name].prompt);
        self.selected.clone_from(&name);
        self.name = name;
        self.models.clear();
    }
    fn serialized(&mut self) -> Result<String> {
        if let Some(raw) = &self.raw {
            return Ok(raw.text());
        }
        self.commit_agent()?;
        self.config.limits.rounds = self.rounds.parse().context("Periksa jumlah ronde")?;
        self.config.limits.tokens = self.tokens.parse().context("Periksa anggaran token")?;
        self.config.limits.output = self.output.parse().context("Periksa batas jawaban")?;
        Ok(toml::to_string_pretty(&self.config)?)
    }
    fn add(&mut self, role: Role) -> Result<()> {
        self.commit_agent()?;
        let (prefix, prompt) = match role {
            Role::Reviewer => (
                "reviewer",
                "Check tests and error handling independently. Cite specific evidence.",
            ),
            Role::Arbiter => (
                "arbiter",
                "Resolve disagreements from code and local test evidence. Reject unresolved risks.",
            ),
            _ => anyhow::bail!("Satu pembuat kode per tim"),
        };
        ensure!(
            role != Role::Arbiter || self.config.members(role).next().is_none(),
            "Tim sudah punya arbiter"
        );
        let name = unique(prefix, |n| self.config.agents.contains_key(n));
        let provider = self.config.agents[&self.selected].provider.clone();
        self.config.agents.insert(
            name.clone(),
            Agent {
                role,
                provider,
                prompt: prompt.into(),
            },
        );
        self.select(name);
        Ok(())
    }
    pub fn removable(&self) -> bool {
        match self.config.agents[&self.selected].role {
            Role::Implementer => false,
            Role::Reviewer => self.config.members(Role::Reviewer).count() > 1,
            Role::Arbiter => true,
        }
    }
    fn apply(&mut self, action: Action) -> Result<()> {
        let mut changed = true;
        match action {
            Action::Name(s) => self.name = s,
            Action::Prompt(a) => {
                changed = a.is_edit();
                self.prompt.perform(a)
            }
            Action::Raw(a) => {
                changed = a.is_edit();
                if let Some(raw) = &mut self.raw {
                    raw.perform(a)
                }
            }
            Action::Select(n) => {
                self.commit_agent()?;
                ensure!(self.config.agents.contains_key(&n), "Agen tidak ditemukan");
                self.select(n);
                changed = false;
            }
            Action::Add(role) => self.add(role)?,
            Action::Remove => {
                ensure!(self.removable(), "Agen wajib");
                self.config.agents.remove(&self.selected);
                let coder = self
                    .config
                    .members(Role::Implementer)
                    .next()
                    .unwrap()
                    .to_owned();
                self.select(coder);
            }
            Action::Provider(s) => {
                ensure!(
                    self.config.providers.contains_key(&s),
                    "Provider tidak ditemukan"
                );
                self.config.agents.get_mut(&self.selected).unwrap().provider = s;
                self.models.clear();
            }
            Action::Assign(model) => {
                ensure!(
                    !model.endpoint.starts_with("account://"),
                    "Pilih model HTTP untuk War Room."
                );
                let agent = self.config.agents.get_mut(&self.selected).unwrap();
                let old = agent.provider.clone();
                let mut provider = model.provider();
                if let Provider::Openai { line_edit, .. } = &mut provider {
                    *line_edit = matches!(
                        self.config.providers[&old],
                        Provider::Openai {
                            line_edit: true,
                            ..
                        }
                    );
                }
                let name = if self
                    .config
                    .agents
                    .values()
                    .filter(|a| a.provider == old)
                    .count()
                    > 1
                {
                    unique("model", |n| self.config.providers.contains_key(n))
                } else {
                    old
                };
                self.config.agents.get_mut(&self.selected).unwrap().provider = name.clone();
                self.config.providers.insert(name, provider);
                self.models.clear();
            }
            Action::Separate => {
                let name = unique("local", |n| self.config.providers.contains_key(n));
                let mut provider = self.provider().clone();
                if let Provider::Openai { key_ref, .. } = &mut provider {
                    *key_ref = None;
                } else {
                    provider = Registry::parse(PRESET)?.providers["local"].clone();
                }
                self.config.providers.insert(name.clone(), provider);
                self.config.agents.get_mut(&self.selected).unwrap().provider = name;
                self.models.clear();
            }
            Action::Endpoint(s) => {
                if let Provider::Openai {
                    endpoint, key_ref, ..
                } = self.provider_mut()
                {
                    *key_ref = None;
                    *endpoint = s;
                    self.models.clear()
                }
            }
            Action::Model(s) => {
                if let Provider::Openai { model, .. } = self.provider_mut() {
                    *model = s
                }
            }
            Action::LineEdit(b) => {
                if let Provider::Openai { line_edit, .. } = self.provider_mut() {
                    *line_edit = b
                }
            }
            Action::Rounds(s) => self.rounds = s,
            Action::Tokens(s) => self.tokens = s,
            Action::Output(s) => self.output = s,
            Action::Workers(n) => self.config.limits.review_workers = n,
            Action::Advanced => {
                if self.raw.is_some() {
                    let dirty = self.dirty;
                    *self = Self::new(Registry::parse(&self.serialized()?)?);
                    self.dirty = dirty;
                } else {
                    self.raw = Some(text_editor::Content::with_text(&self.serialized()?));
                }
                changed = false;
            }
            Action::Preset(n) => {
                let mut conf = Registry::parse(PRESET)?;
                if let Provider::Openai { .. } = self.provider() {
                    conf.providers
                        .insert("local".into(), self.provider().clone());
                }
                *self = Self::new(conf);
                if n == 1 {
                    self.add(Role::Reviewer)?;
                    self.config.limits.review_workers = 2;
                } else if n == 2 {
                    self.rounds = "1".into();
                    self.tokens = "12000".into();
                    self.output = "768".into();
                }
            }
            _ => anyhow::bail!("Perintah editor tidak sesuai"),
        }
        self.dirty |= changed;
        Ok(())
    }
}
fn unique(prefix: &str, exists: impl Fn(&str) -> bool) -> String {
    let mut i = 1;
    while exists(&format!("{prefix}{i}")) {
        i += 1;
    }
    format!("{prefix}{i}")
}
impl Studio {
    pub fn team_action(&mut self, action: Action) -> Result<Task<Msg>> {
        self.notify("", false);
        match action {
            Action::FromChat => {
                self.draft = Draft::from_chat(&self.settings.prefs, &self.crew)?;
                self.page = Page::Crew;
                self.notify(
                    "Draf tim siap. Periksa peran dan simpan untuk mengaktifkannya.",
                    false,
                );
            }
            Action::Reset => self.draft = Draft::new(self.crew.clone()),
            Action::Discover => {
                let root = PathBuf::from(&self.project);
                let provider = self.draft.provider().clone();
                let allowed = self.settings.prefs.allowed(&self.draft.config)?;
                self.busy = true;
                self.draft.models.clear();
                self.notify("Membaca daftar model…", false);
                return Ok(Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            provider.models(&Vault::open(&root)?, &allowed)
                        })
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|r| r.map_err(|e| format!("{e:#}")))
                    },
                    Msg::Models,
                ));
            }
            Action::Save => {
                let raw = self.draft.serialized()?;
                let conf = Registry::parse(&raw)?;
                conf.require_distinct()?;
                self.settings.prefs.allowed(&conf)?;
                self.vault
                    .as_ref()
                    .context("Vault terkunci")?
                    .append("@studio", "system", "crew", &raw)?;
                self.crew = conf;
                if let Some(raw) = self.draft.raw.take() {
                    self.draft = Draft::new(self.crew.clone());
                    self.draft.raw = Some(raw);
                }
                self.draft.dirty = false;
                self.notify(
                    "Tim disimpan di vault proyek. Konfigurasi berlaku untuk tugas berikutnya.",
                    false,
                );
            }
            Action::Preset(index) => {
                self.draft.apply(Action::Preset(index))?;
                let mut models = vec![];
                for m in self
                    .settings
                    .prefs
                    .primary
                    .iter()
                    .chain(self.settings.prefs.partners.iter())
                    .chain(self.settings.prefs.models.iter())
                {
                    if !models
                        .iter()
                        .any(|a: &&mahistudio_adapters::conversation::Model| a.id == m.id)
                    {
                        models.push(m);
                    }
                }
                for (name, model) in ["coder", "critic", "reviewer1"].into_iter().zip(models) {
                    if self.draft.config.agents.contains_key(name) {
                        self.draft.select(name.into());
                        self.draft.apply(Action::Assign(model.clone()))?;
                    }
                }
                self.draft.select("coder".into());
            }
            action => self.draft.apply(action)?,
        }
        Ok(Task::none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transfer_entire_chat_team_without_changing_saved_team() -> Result<()> {
        let model = |i| mahistudio_adapters::conversation::Model {
            id: format!("local-{i}"),
            endpoint: "http://127.0.0.1:11434/v1/chat/completions".into(),
            key: None,
        };
        let p = settings::Preferences {
            primary: Some(model(0)),
            partners: (1..=27).map(model).collect(),
            ..Default::default()
        };
        let base = Registry::parse(PRESET)?;
        let mut draft = Draft::from_chat(&p, &base)?;
        assert!(draft.dirty);
        assert_eq!(base.agents.len(), 2);
        let conf = Registry::parse(&draft.serialized()?)?;
        assert_eq!(conf.members(Role::Reviewer).count(), 27);
        conf.require_distinct()
    }
    #[test]
    fn visual_roundtrip_keeps_separate_models_and_roles() -> Result<()> {
        let mut d = Draft::new(Registry::parse(PRESET)?);
        d.apply(Action::Preset(1))?;
        d.apply(Action::Name("quality".into()))?;
        d.apply(Action::Separate)?;
        d.apply(Action::Model("second-model".into()))?;
        d.apply(Action::Add(Role::Arbiter))?;
        d.apply(Action::Advanced)?;
        d.apply(Action::Advanced)?;
        let conf = Registry::parse(&d.serialized()?)?;
        assert_eq!(conf.agents.len(), 4);
        assert_eq!(conf.limits.review_workers, 2);
        assert_eq!(conf.members(Role::Arbiter).count(), 1);
        let agent = &conf.agents["quality"];
        assert_ne!(agent.provider, conf.agents["coder"].provider);
        assert!(
            matches!(&conf.providers[&agent.provider],Provider::Openai{model,..} if model=="second-model")
        );
        Ok(())
    }
    #[test]
    fn editing_cannot_remove_required_roles_or_silently_replace_an_agent() -> Result<()> {
        let mut d = Draft::new(Registry::parse(PRESET)?);
        assert!(d.apply(Action::Remove).is_err());
        d.apply(Action::Select("critic".into()))?;
        assert!(d.apply(Action::Remove).is_err());
        d.apply(Action::Name("coder".into()))?;
        assert!(d.serialized().is_err());
        assert_eq!(d.config.agents.len(), 2);
        Ok(())
    }
}
