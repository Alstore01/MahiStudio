//! Browser sign-in for this device. Each grant belongs to a single profile in a
//! single space. Account endpoints are never interpreted as user-supplied URLs.
use super::*;
use crate::conversation::{IDENTITY, Model};
use std::{
    collections::BTreeMap,
    fs::OpenOptions,
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use zeroize::{Zeroize, Zeroizing};
mod browser;
mod inference;
const RESOURCE: &str = "https://api.openai.com/v1";
const DYNAMIC: &str = "dynamic_agent_client";
const DIRECT: &str = "chatgpt.tokens.use.direct";
#[derive(Clone, Copy, Serialize, Deserialize, Debug, Eq, PartialEq)]
pub enum Service {
    ChatGpt,
    OpenRouter,
}
impl Service {
    pub fn label(self) -> &'static str {
        match self {
            Self::ChatGpt => "ChatGPT",
            Self::OpenRouter => "OpenRouter",
        }
    }
    pub fn usage(self) -> &'static str {
        match self {
            Self::ChatGpt => "https://chatgpt.com/settings/usage",
            Self::OpenRouter => "https://openrouter.ai/settings/keys",
        }
    }
    fn token_url(self) -> &'static str {
        match self {
            Self::ChatGpt => "https://auth.openai.com/api/accounts/oauth/token",
            Self::OpenRouter => "https://openrouter.ai/api/v1/auth/keys",
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Profile {
    pub service: Service,
    pub id: String,
    pub label: String,
    pub connected: bool,
    client_id: String,
    subject: String,
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}
impl Profile {
    pub fn endpoint(&self) -> String {
        format!("account://{}/{}", self.service.label(), self.id)
    }
    pub fn models(&self, ids: Vec<String>) -> Vec<Model> {
        ids.into_iter()
            .map(|id| Model {
                endpoint: self.endpoint(),
                id,
                key: None,
            })
            .collect()
    }
    pub fn title(&self) -> String {
        format!(
            "{} · {} · {}",
            self.service.label(),
            self.label,
            self.id.chars().take(5).collect::<String>()
        )
    }
    fn slot(&self) -> String {
        format!("oauth-{}-{}", self.service.label(), self.id)
    }
    fn save(&self, v: &Vault, t: &Session) -> Result<()> {
        let bytes = Zeroizing::new(serde_json::to_string(t)?);
        v.set_secret(&self.slot(), &bytes)
    }
    fn load(&self, v: &Vault) -> Result<Session> {
        ensure!(self.connected, "Masuk lagi di Akun AI.");
        let token: Session = serde_json::from_str(&v.get_secret(&self.slot())?)
            .context("Sesi tidak terbaca. Masuk kembali.")?;
        ensure!(
            token.subject == self.subject
                && token.client_id == self.client_id
                && token.service == self.service,
            "Akun tidak sesuai."
        );
        Ok(token)
    }
    fn session(&self, v: &Vault) -> Result<Session> {
        let _guard = lock(v)?;
        let mut t = self.load(v)?;
        if self.service == Service::ChatGpt && t.expires < now().saturating_add(90) {
            ensure!(
                !t.refresh.is_empty(),
                "Sesi kedaluwarsa. Masuk kembali di Akun AI."
            );
            let mut fields = vec![
                ("client_id", t.client_id.as_str()),
                ("grant_type", "refresh_token"),
                ("refresh_token", &t.refresh),
            ];
            match self.service {
                Service::ChatGpt => fields.push(("resource", RESOURCE)),
                Service::OpenRouter => unreachable!(),
            }
            let value = exchange(self.service, &fields)
                .context("Gagal memperbarui sesi. Masuk kembali di Akun AI.")?;
            t.update(&value, false)?;
            self.save(v, &t)?;
        }
        Ok(t)
    }
    pub fn refresh(&mut self, v: &Vault) -> Result<Vec<Model>> {
        let session = self.session(v)?;
        let ids = inference::list(self, &session)?;
        Ok(self.models(ids))
    }
    pub fn meter_key(&self) -> String {
        format!(
            "{} · {}",
            self.service.label(),
            self.id.chars().take(5).collect::<String>()
        )
    }
    pub fn quota(&self, v: &Vault) -> Result<billing::Reading> {
        ensure!(
            self.service == Service::OpenRouter,
            "Periksa kuota di penyedia."
        );
        let session = self.session(v)?;
        inference::quota(&session)
    }
    pub fn sign_out(&mut self, v: &Vault, online: bool) -> Result<bool> {
        let _guard = lock(v)?;
        let mut confirmed = false;
        if online
            && self.service == Service::ChatGpt
            && let Ok(t) = self.load(v)
            && !t.refresh.is_empty()
        {
            for retry in 0..2 {
                if retry == 1 {
                    std::thread::sleep(Duration::from_millis(400));
                }
                let http = client(Duration::from_secs(10))?;
                let form = match self.service {
                    Service::OpenRouter => unreachable!(),
                    Service::ChatGpt => http
                        .post("https://auth.openai.com/api/accounts/oauth/revoke")
                        .form(&[
                            ("token", t.refresh.as_str()),
                            ("client_id", &t.client_id),
                            ("token_type_hint", "refresh_token"),
                        ]),
                };
                if let Ok(r) = form.send() {
                    confirmed = r.status().is_success();
                    if !r.status().is_server_error() {
                        break;
                    }
                }
            }
        }
        v.delete_secret(&self.slot())?;
        self.connected = false;
        self.names.clear();
        Ok(confirmed)
    }
    pub fn ask(
        &self,
        v: &Vault,
        m: &Model,
        internet: bool,
        instruction: &str,
        messages: &[Value],
        limit: u32,
    ) -> Result<(String, Option<u64>)> {
        ensure!(
            internet && self.endpoint() == m.endpoint && m.key.is_none(),
            "Izinkan koneksi ke akun terpilih di Setelan → Model."
        );
        let t = self.session(v)?;
        let system = redact(&format!("{IDENTITY}\nModel ID: {}\n{instruction}", m.id));
        inference::ask(&t, &m.id, &system, messages, limit, (v, &self.meter_key()))
    }
}
fn lock(v: &Vault) -> Result<std::fs::File> {
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(v.path().with_file_name("accounts.lock"))?;
    file.lock()?;
    Ok(file)
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Serialize, Deserialize)]
struct Session {
    service: Service,
    client_id: String,
    subject: String,
    access: String,
    refresh: String,
    identity: String,
    expires: u64,
    scope: String,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.access.zeroize();
        self.refresh.zeroize();
        self.identity.zeroize();
    }
}
impl Session {
    fn update(&mut self, body: &Value, initial: bool) -> Result<()> {
        if let Some(scope) = body["scope"].as_str() {
            self.scope = scope.to_owned();
        }
        if self.service == Service::ChatGpt {
            ensure!(
                self.scope.split_whitespace().any(|s| s == DIRECT),
                "Akun ini belum mengizinkan penggunaan paket ChatGPT."
            );
        }
        let field = if self.service == Service::OpenRouter {
            "key"
        } else {
            "access_token"
        };
        self.access = body[field]
            .as_str()
            .filter(|s| !s.is_empty())
            .context("Otorisasi tidak lengkap.")?
            .into();
        if let Some(fresh) = body["refresh_token"].as_str().filter(|s| !s.is_empty()) {
            self.refresh = fresh.into();
        }
        if initial {
            self.identity = body["id_token"].as_str().unwrap_or("").into();
        }
        self.expires = now().saturating_add(body["expires_in"].as_u64().unwrap_or(3600));
        Ok(())
    }
}
fn exchange(service: Service, fields: &[(&str, &str)]) -> Result<Value> {
    let http = client(Duration::from_secs(25))?;
    let req = http.post(service.token_url());
    let req = if service == Service::OpenRouter {
        req.json(&fields.iter().copied().collect::<BTreeMap<_, _>>())
    } else {
        req.form(&fields)
    };
    read_json(req).map_err(|_| {
        anyhow::anyhow!("Penyedia tidak menyelesaikan otorisasi. Periksa koneksi dan ulangi login.")
    })
}
pub fn login(
    v: &Vault,
    service: Service,
    prior: Option<&Profile>,
    cancel: &AtomicBool,
    open: impl FnOnce(&str) -> Result<()>,
) -> Result<(Profile, Vec<Model>)> {
    let client = match service {
        Service::ChatGpt => prior.map_or(DYNAMIC, |p| &p.client_id),
        Service::OpenRouter => {
            ensure!(prior.is_none(), "Gunakan koneksi OpenRouter baru.");
            ""
        }
    };
    if let Some(p) = prior {
        ensure!(
            p.service == service && p.client_id == client,
            "Pilih klien asli atau tambah akun lain."
        );
    }
    let (a, code) = browser::authorize(v, service, client.to_owned(), cancel, open)?;
    ensure!(!cancel.load(Ordering::Relaxed), "Login dibatalkan.");
    let mut fields = vec![
        ("code", code.as_str()),
        ("code_verifier", a.verifier.as_str()),
    ];
    if service == Service::OpenRouter {
        fields.push(("code_challenge_method", "S256"));
    } else {
        fields.extend([
            ("client_id", a.client.as_str()),
            ("redirect_uri", &a.redirect),
            ("grant_type", "authorization_code"),
        ]);
    }
    if service == Service::ChatGpt {
        fields.push(("resource", RESOURCE));
    }
    let raw = exchange(service, &fields)?;
    let mut t = Session {
        service,
        client_id: a.client.clone(),
        access: String::new(),
        refresh: String::new(),
        identity: String::new(),
        subject: String::new(),
        expires: 0,
        scope: String::new(),
    };
    t.update(&raw, true)?;
    let (subject, label) = if service == Service::OpenRouter {
        (String::new(), "Akses web".to_owned())
    } else {
        browser::identity(&t.identity, &a)?
    };
    t.subject = subject.clone();
    if let Some(p) = prior {
        ensure!(
            p.subject == subject,
            "Akun berbeda. Tambah sebagai akun baru."
        );
    }
    let mut p = Profile {
        service,
        id: match prior {
            Some(p) => p.id.clone(),
            None => browser::random()?,
        },
        label,
        client_id: a.client.clone(),
        subject,
        connected: true,
        names: Default::default(),
    };
    let models = inference::list(&mut p, &t)?;
    let _guard = lock(v)?;
    ensure!(!cancel.load(Ordering::Relaxed), "Login dibatalkan.");
    p.save(v, &t)?;
    let models = p.models(models);
    Ok((p, models))
}
