//! Each official ACP runtime owns its browser sign-in, the
//! conversation and all credentials. Never translate it into an API endpoint.
use anyhow::{Context, Result, bail, ensure};
use mahistudio_vault::Vault;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
mod package;
mod provider;
use package::Package;
pub use provider::Agent;

#[derive(Clone, Debug)]
pub struct Model {
    pub source: Agent,
    config: Option<String>,
    pub name: String,
    pub id: String,
}
#[derive(Clone)]
pub struct Account {
    pub source: Agent,
    pub models: Vec<Model>,
    pub tier: String,
    connection: Arc<Mutex<Connection>>,
}
impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.source.label())
    }
}

struct Connection {
    source: Agent,
    agent: Option<Peer>,
    package: Package,
    cwd: PathBuf,
}
struct Peer {
    process: Child,
    input: ChildStdin,
    lines: mpsc::Receiver<Value>,
    serial: u64,
    used: Instant,
    session: String,
    fresh: bool,
    resume: bool,
    load: bool,
    provider: Agent,
}
fn isolate(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
}
fn end(child: &mut Child) {
    #[cfg(unix)]
    if let Some(pid) = rustix::process::Pid::from_raw(child.id() as i32) {
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
    }
    let _ = child.kill();
    let _ = child.wait();
}
impl Drop for Peer {
    fn drop(&mut self) {
        end(&mut self.process);
    }
}
fn send(input: &mut impl Write, object: Value) -> Result<()> {
    serde_json::to_writer(&mut *input, &object)?;
    input.write_all(b"\n")?;
    input.flush()?;
    Ok(())
}

#[derive(Default)]
struct Turn {
    answer: String,
    blocked: bool,
    credits: Option<f64>,
}
impl Turn {
    fn update(&mut self, frame: &Value, session: &str) -> Result<()> {
        if frame["method"] != "session/update" || frame["params"]["sessionId"] != session {
            return Ok(());
        }
        let update = &frame["params"]["update"];
        if update["sessionUpdate"] == "usage_update" {
            // ACP's "used" and "size" describe the context window, not credits.
            let number = |v: &Value| {
                v.as_f64()
                    .or_else(|| v.as_str()?.parse::<f64>().ok())
                    .filter(|n| n.is_finite() && (0.0..=1e12).contains(n))
            };
            if let Some(credit) = [
                &update["usage"]["credit"],
                &update["_meta"]["usage"]["credit"],
                &update["_meta"]["codebuddy.ai/usage"]["credit"],
                &frame["params"]["_meta"]["usage"]["credit"],
                &frame["params"]["_meta"]["codebuddy.ai/usage"]["credit"],
            ]
            .into_iter()
            .find_map(number)
            {
                self.credits = Some(self.credits.unwrap_or(0.) + credit);
            }
        }
        if update["sessionUpdate"] == "agent_message_chunk" && update["content"]["type"] == "text" {
            self.answer
                .push_str(update["content"]["text"].as_str().unwrap_or_default());
            ensure!(self.answer.len() <= 245760, "Jawaban agen terlalu panjang.");
        }
        Ok(())
    }
}
fn client_response(frame: &Value, turn: &mut Turn) -> Value {
    let id = &frame["id"];
    if frame["method"] == "session/request_permission" {
        turn.blocked = true;
        json!({"jsonrpc":"2.0","id":id,"result":{"outcome":{"outcome":"cancelled"}}})
    } else {
        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Client method unavailable"}})
    }
}
fn ensure_success(frame: &Value) -> Result<&Value> {
    if let Some(error) = frame.get("error") {
        match error["code"].as_i64() {
            Some(-32000) => bail!("Masuk kembali melalui Akun AI."),
            Some(-32002) => bail!("Sesi agen sudah tidak tersedia. Mulai chat baru."),
            _ => bail!("Permintaan agen gagal. Periksa koneksi, izin akun dan kuota."),
        }
    }
    frame.get("result").context("Balasan ACP tidak lengkap.")
}
impl Peer {
    fn start(mut command: Command, provider: Agent, cancel: &AtomicBool) -> Result<Self> {
        isolate(&mut command);
        let mut process = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("Tidak dapat menjalankan komponen resmi penyedia.")?;
        let input = process.stdin.take().context("Input ACP")?;
        let mut output = BufReader::new(process.stdout.take().context("Output ACP")?);
        let (tx, lines) = mpsc::sync_channel(12);
        std::thread::spawn(move || {
            let mut line = Vec::new();
            loop {
                line.clear();
                if (&mut output)
                    .take(2 * 1024 * 1024)
                    .read_until(b'\n', &mut line)
                    .is_err()
                    || line.last() != Some(&b'\n')
                {
                    break;
                }
                let Ok(frame) = serde_json::from_slice(&line) else {
                    break;
                };
                if tx.send(frame).is_err() {
                    break;
                }
            }
        });
        let mut peer = Self {
            process,
            input,
            lines,
            serial: 0,
            used: Instant::now(),
            session: String::new(),
            fresh: false,
            load: false,
            resume: false,
            provider,
        };
        let init=peer.rpc("initialize",json!({"protocolVersion":1,"clientCapabilities":{},"clientInfo":{"name":"MahiStudio","version":env!("CARGO_PKG_VERSION")}}),cancel,&mut Turn::default())?;
        let init = ensure_success(&init)?;
        ensure!(init["protocolVersion"] == 1, "Versi ACP tidak didukung.");
        if let Some(auth) = provider.oauth() {
            ensure!(
                init["authMethods"]
                    .as_array()
                    .is_some_and(|methods| methods.iter().any(|m| m["id"] == auth)),
                "Login browser tidak tersedia dari agen ini."
            );
        }
        peer.resume = init["agentCapabilities"]["sessionCapabilities"]["resume"].is_object();
        peer.load = init["agentCapabilities"]["loadSession"] == true;
        Ok(peer)
    }
    fn rpc(
        &mut self,
        method: &str,
        params: Value,
        cancel: &AtomicBool,
        turn: &mut Turn,
    ) -> Result<Value> {
        self.serial += 1;
        send(
            &mut self.input,
            json!({"jsonrpc":"2.0","id":self.serial,"method":method,"params":params}),
        )?;
        let timeout = match method {
            "authenticate" => 300,
            "session/prompt" if params["prompt"][0]["text"] == "/usage" => 20,
            "session/prompt" => 600,
            _ => 65,
        };
        let deadline = Instant::now() + Duration::from_secs(timeout);
        loop {
            if cancel.load(Ordering::Relaxed) || Instant::now() >= deadline {
                if method == "session/prompt" {
                    let _ = send(
                        &mut self.input,
                        json!({"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":self.session}}),
                    );
                }
                bail!("Permintaan agen dibatalkan atau waktunya habis.");
            }
            let frame = match self.lines.recv_timeout(Duration::from_millis(120)) {
                Ok(f) => f,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => bail!("Koneksi agen berhenti. Hubungkan kembali akun."),
            };
            if frame.get("method").is_some() {
                if frame.get("id").is_some() {
                    send(&mut self.input, client_response(&frame, turn))?;
                } else {
                    turn.update(&frame, &self.session)?;
                }
            } else if frame["id"] == self.serial {
                self.used = Instant::now();
                return Ok(frame);
            }
        }
    }

    fn session(
        &mut self,
        cwd: &std::path::Path,
        existing: Option<&str>,
        login: bool,
        cancel: &AtomicBool,
    ) -> Result<Value> {
        let mut params = json!({"cwd":cwd,"mcpServers":[]});
        let method = if let Some(id) = existing {
            params["sessionId"] = json!(id);
            if self.resume {
                "session/resume"
            } else if self.load {
                "session/load"
            } else {
                bail!(
                    "Agen ini tidak mendukung melanjutkan sesi setelah ditutup. Gunakan chat baru atau Hanya pesan ini."
                )
            }
        } else {
            "session/new"
        };
        let mut discard = Turn::default();
        let mut reply = self.rpc(method, params.clone(), cancel, &mut discard)?;
        if login
            && reply["error"]["code"] == -32000
            && let Some(auth_method) = self.provider.oauth()
        {
            let auth = self.rpc(
                "authenticate",
                json!({"methodId":auth_method}),
                cancel,
                &mut discard,
            )?;
            ensure_success(&auth)?;
            reply = self.rpc(method, params, cancel, &mut discard)?;
        }
        let result = ensure_success(&reply)?;
        self.session = existing
            .or_else(|| result["sessionId"].as_str())
            .filter(|s| !s.is_empty() && s.len() <= 256)
            .context("Agen belum membuka sesi.")?
            .to_owned();
        self.fresh = existing.is_none();
        Ok(result.clone())
    }
}

fn catalogue(source: Agent, data: &Value) -> Result<(String, Vec<Model>)> {
    let tier = data["_meta"]["antigravity"]["tier"]["name"]
        .as_str()
        .unwrap_or(source.hint())
        .chars()
        .take(60)
        .collect();
    let mut models = Vec::new();
    let config = data["configOptions"].as_array().and_then(|list| {
        list.iter()
            .find(|c| c["category"] == "model" || c["id"] == "model")
    });
    let (items, current, key, option) = if let Some(c) = config.filter(|c| {
        c["options"].as_array().is_some_and(|l| {
            l.iter()
                .any(|i| i["value"].is_string() || i["options"].is_array())
        })
    }) {
        let mut items = Vec::new();
        for i in c["options"].as_array().into_iter().flatten() {
            if let Some(opts) = i["options"].as_array() {
                items.extend(opts)
            } else {
                items.push(i)
            }
        }
        (
            items,
            c["currentValue"].as_str(),
            "value",
            c["id"].as_str().map(str::to_owned),
        )
    } else {
        (
            data["models"]["availableModels"]
                .as_array()
                .into_iter()
                .flatten()
                .collect(),
            data["models"]["currentModelId"].as_str(),
            "modelId",
            None,
        )
    };
    for m in items {
        if let Some(id) = m[key]
            .as_str()
            .filter(|v| !v.is_empty() && v.len() <= 256 && !v.chars().any(char::is_control))
        {
            let name = m["name"]
                .as_str()
                .unwrap_or(id)
                .chars()
                .filter(|c| !c.is_control())
                .take(54)
                .collect();
            models.push(Model {
                source,
                config: option.clone(),
                id: id.into(),
                name,
            });
        }
    }
    if models.is_empty() && source != Agent::Antigravity && data["sessionId"].is_string() {
        models.push(Model {
            source,
            config: None,
            id: String::new(),
            name: format!("{} · bawaan", source.label()),
        });
    }
    ensure!(!models.is_empty(), "Agen tidak memberikan katalog model.");
    models.sort_by_key(|m| Some(m.id.as_str()) != current);
    Ok((tier, models))
}
impl Connection {
    fn command(&self) -> Command {
        let mut cmd = self.package.command();
        cmd.current_dir(&self.cwd).env_clear();
        for key in [
            "HOME",
            "PATH",
            "USER",
            "LANG",
            "TMPDIR",
            "TEMP",
            "TMP",
            "XDG_RUNTIME_DIR",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_CACHE_HOME",
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "XAUTHORITY",
            "DBUS_SESSION_BUS_ADDRESS",
            "SystemRoot",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "HOMEDRIVE",
            "HOMEPATH",
        ] {
            if let Some(value) = std::env::var_os(key) {
                cmd.env(key, value);
            }
        }
        if self.source == Agent::CodeBuddyCn {
            cmd.env("CODEBUDDY_INTERNET_ENVIRONMENT", "internal");
        }
        if self.source == Agent::Augment {
            cmd.env("AUGMENT_DISABLE_AUTO_UPDATE", "1");
        }
        if let Some(node) = &self.package.node
            && let Some(dir) = node.parent()
        {
            let mut paths = vec![dir.to_path_buf()];
            paths.extend(std::env::split_paths(
                &std::env::var_os("PATH").unwrap_or_default(),
            ));
            if let Ok(path) = std::env::join_paths(paths) {
                cmd.env("PATH", path);
            }
        }
        cmd
    }
    fn open(&self, cancel: &AtomicBool) -> Result<Peer> {
        let mut cmd = self.command();
        cmd.args(self.source.acp());
        Peer::start(cmd, self.source, cancel)
    }
    fn browser_login(&self, args: &[&str], cancel: &AtomicBool) -> Result<()> {
        let mut cmd = self.command();
        isolate(&mut cmd);
        let mut child = cmd
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let now = Instant::now();
        loop {
            if cancel.load(Ordering::Relaxed) || now.elapsed() > Duration::from_secs(300) {
                end(&mut child);
                bail!("Login dibatalkan atau waktu habis.");
            }
            if let Some(status) = child.try_wait()? {
                ensure!(
                    status.success(),
                    "Login {} gagal. Periksa browser dan keyring perangkat.",
                    self.source.label()
                );
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
pub fn agent_key(agent: Agent, chat: &str) -> String {
    if agent == Agent::Antigravity {
        chat.to_owned()
    } else {
        format!("@chat-{}{chat}", agent.label())
    }
}
impl Account {
    pub fn login(source: Agent, cancel: &AtomicBool) -> Result<Self> {
        let package = Package::load(source, cancel)?;
        ensure!(!cancel.load(Ordering::Relaxed), "Login dibatalkan.");
        let cwd = dirs::data_local_dir()
            .context("Penyimpanan lokal tidak tersedia.")?
            .join("mahistudio")
            .join(if source == Agent::CodeBuddyCn {
                "codebuddy-cn"
            } else {
                source.package()
            })
            .join("workspace");
        std::fs::create_dir_all(&cwd)?;
        let mut connection = Connection {
            source,
            agent: None,
            package,
            cwd: cwd.canonicalize()?,
        };
        let mut agent = connection.open(cancel)?;
        let data = if let Some(args) = source.browser_command() {
            let ready = agent.rpc(
                "session/new",
                json!({"cwd":connection.cwd,"mcpServers":[]}),
                cancel,
                &mut Turn::default(),
            )?;
            if ready["error"]["code"] == -32000 {
                drop(agent);
                connection.browser_login(args, cancel)?;
                agent = connection.open(cancel)?;
                agent.session(&connection.cwd, None, false, cancel)?
            } else {
                let result = ensure_success(&ready)?;
                agent.session = result["sessionId"]
                    .as_str()
                    .filter(|s| !s.is_empty() && s.len() <= 256)
                    .context("Agen belum membuka sesi.")?
                    .to_owned();
                agent.fresh = true;
                result.clone()
            }
        } else {
            agent.session(&connection.cwd, None, true, cancel)?
        };
        let (tier, models) = catalogue(source, &data)?;
        ensure!(!cancel.load(Ordering::Relaxed), "Login dibatalkan.");
        connection.agent = Some(agent);
        Ok(Self {
            source,
            models,
            tier,
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    // Keep the catalogue and verified package available. An in-flight prompt
    // owns the mutex and must not be interrupted by the idle timer.
    pub fn sleeping(&self) -> bool {
        self.connection.try_lock().is_ok_and(|c| c.agent.is_none())
    }
    pub fn suspend(&self, after: Duration) -> bool {
        let Ok(mut conn) = self.connection.try_lock() else {
            return false;
        };
        if conn
            .agent
            .as_ref()
            .is_some_and(|p| p.used.elapsed() >= after && (p.fresh || p.resume || p.load))
        {
            let peer = conn.agent.take();
            drop(conn);
            drop(peer);
            return true;
        }
        false
    }
    pub fn copilot_usage(&self) -> Result<String> {
        ensure!(
            self.source == Agent::Copilot,
            "Perintah hanya tersedia di Copilot."
        );
        let mut conn = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("Hubungkan kembali Copilot."))?;
        if conn.agent.is_none() {
            let cancel = AtomicBool::new(false);
            let mut peer = conn.open(&cancel)?;
            peer.session(&conn.cwd, None, false, &cancel)?;
            conn.agent = Some(peer);
        }
        let peer = conn
            .agent
            .as_mut()
            .context("Buka sesi Copilot terlebih dahulu.")?;
        let mut turn = Turn::default();
        let reply = peer.rpc(
            "session/prompt",
            json!({"sessionId":peer.session,"prompt":[{"type":"text","text":"/usage"}]}),
            &AtomicBool::new(false),
            &mut turn,
        )?;
        ensure_success(&reply)?;
        ensure!(
            !turn.answer.trim().is_empty(),
            "Copilot tidak memberikan ringkasan."
        );
        Ok(mahistudio_harness::redact(mahistudio_harness::clip(
            turn.answer.trim(),
            1800,
        )))
    }

    pub fn prompt(
        &self,
        v: &Vault,
        chat: &str,
        model: &Model,
        text: &str,
        policy: (u32, bool),
        cancel: &AtomicBool,
    ) -> Result<()> {
        let mut conn = self
            .connection
            .lock()
            .map_err(|_| anyhow::anyhow!("Sambungkan kembali agen."))?;
        ensure!(self.source == model.source, "Model bukan milik akun ini.");
        let label = self.source.label();
        let (limit, history) = policy;
        let bind = agent_key(self.source, chat);
        let existing = if history {
            v.agent_session(&bind)?
        } else {
            None
        };
        let mut peer = match conn.agent.take() {
            Some(peer)
                if existing.as_ref() == Some(&peer.session)
                    || (existing.is_none() && peer.fresh) =>
            {
                peer
            }
            old => {
                drop(old);
                let mut peer = conn.open(cancel)?;
                peer.session(&conn.cwd, existing.as_deref(), false, cancel)?;
                peer
            }
        };
        let mut turn = Turn::default();
        if !model.id.is_empty() {
            let (method, params) = if let Some(ref id) = model.config {
                (
                    "session/set_config_option",
                    json!({"sessionId":peer.session,"configId":id,"value":model.id}),
                )
            } else {
                (
                    "session/set_model",
                    json!({"sessionId":peer.session,"modelId":model.id}),
                )
            };
            ensure_success(&peer.rpc(method, params, cancel, &mut turn)?)?;
        }
        peer.fresh = false;
        if history {
            v.bind_agent_session(&bind, &peer.session)?;
        }
        let meter = v.begin_call(label, &model.name, limit)?;
        let reply = peer.rpc(
            "session/prompt",
            json!({"sessionId":peer.session,"prompt":[{"type":"text","text":text}]}),
            cancel,
            &mut turn,
        )?;
        let result = ensure_success(&reply)?;
        let tokens = result["usage"]["totalTokens"].as_u64().or_else(|| {
            let u = &result["_meta"]["tokenUsage"];
            u["inputTokens"]
                .as_u64()?
                .checked_add(u["outputTokens"].as_u64()?)
        });
        if turn.blocked {
            turn.answer
                .push_str("\n\nMahiStudio menolak permintaan izin alat dari agen.")
        }
        ensure!(
            !turn.answer.trim().is_empty(),
            "Agen tidak memberikan jawaban teks."
        );
        v.append(
            chat,
            &format!("{label} · {}", model.name),
            "assistant",
            &mahistudio_harness::redact(turn.answer.trim()),
        )?;
        let credits = if matches!(self.source, Agent::CodeBuddy | Agent::CodeBuddyCn) {
            turn.credits
        } else {
            None
        };
        v.finish_usage(meter, tokens, credits)?;
        conn.agent = Some(peer);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_model_no_connection_and_no_cross_session_text() -> Result<()> {
        assert!(
            catalogue(
                Agent::Antigravity,
                &json!({"models":{"availableModels":[]}})
            )
            .is_err()
        );
        assert!(ensure_success(&json!({"error":{"code":-32000}})).is_err());
        let mut turn = Turn::default();
        for (sid, kind) in [
            ("other", "agent_message_chunk"),
            ("one", "agent_thought_chunk"),
            ("one", "agent_message_chunk"),
        ] {
            turn.update(
                &json!({"method":"session/update","params":{"sessionId":sid,"update":{
                    "sessionUpdate":kind,"content":{"type":"text","text":"x"}
                }}}),
                "one",
            )?;
        }
        assert_eq!(turn.answer, "x");
        assert_eq!(
            client_response(
                &json!({"method":"session/request_permission","id":4}),
                &mut turn
            )["result"]["outcome"]["outcome"],
            "cancelled"
        );
        assert!(turn.blocked);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn acp_login_model_selection_and_two_turns_with_meter() -> Result<()> {
        // Only simulated stdio. The fixture contains neither a web request nor a key.
        let fake = r#"
        set -eu
        read_msg() { IFS= read -r msg; case "$msg" in *"$1"*) ;; *) exit 1;; esac; }
        read_msg initialize
        echo '{"id":1,"result":{"protocolVersion":1,"authMethods":[{"id":"oauth-personal"}]}}'
        read_msg session/new
        echo '{"id":2,"error":{"code":-32000}}'
        read_msg oauth-personal
        echo '{"id":3,"result":{}}'
        read_msg session/new
        echo '{"id":4,"result":{"sessionId":"sess","models":{"currentModelId":"m2","availableModels":[{"modelId":"m1"},{"modelId":"m2","name":"Second"}]},"_meta":{"antigravity":{"tier":{"name":"Demo"}}}}}'
        for n in 5 7; do
            read_msg session/set_model
            case "$msg" in *'"modelId":"m2"'*) ;; *) exit 1;; esac
            echo '{"id":'$n',"result":{}}'
            read_msg session/prompt
            echo '{"method":"session/update","params":{"sessionId":"sess","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Jawaban"}}}}'
            echo '{"id":'$((n+1))',"result":{"stopReason":"end_turn","usage":{"totalTokens":17}}}'
        done"#;
        let d = tempfile::tempdir()?;
        let v = Vault::open_with_key(&d.path().join("test"), &[8; 32])?;
        let c = AtomicBool::new(false);
        let mut cmd = Command::new("sh");
        cmd.args(["-c", fake]);
        let mut peer = Peer::start(cmd, Agent::Antigravity, &c)?;
        let info = peer.session(d.path(), None, true, &c)?;
        let (tier, models) = catalogue(Agent::Antigravity, &info)?;
        assert_eq!(tier, "Demo");
        assert_eq!(models[0].name, "Second");
        let connection = Connection {
            source: Agent::Antigravity,
            agent: Some(peer),
            cwd: d.path().into(),
            package: Package::fixture()?,
        };
        let a = Account {
            source: Agent::Antigravity,
            tier,
            models,
            connection: Arc::new(Mutex::new(connection)),
        };
        let chat = Vault::new_chat_id()?;
        for q in ["halo", "lanjut"] {
            v.submit_chat(&chat, &chat, q)?;
            a.prompt(&v, &chat, &a.models[0], q, (2, true), &c)?;
        }
        assert_eq!(v.chat_turns(&chat)?.len(), 4);
        assert_eq!(v.agent_session(&chat)?.as_deref(), Some("sess"));
        assert!(v.bind_agent_session(&chat, "different").is_err());
        assert!(
            !a.suspend(Duration::ZERO),
            "a non-resumable chat must stay available"
        );
        let mut guard = a.connection.lock().unwrap();
        guard.agent.as_mut().unwrap().resume = true;
        assert!(!a.suspend(Duration::ZERO), "never interrupt a busy agent");
        drop(guard);
        assert!(!a.suspend(Duration::from_secs(300)));
        assert!(a.suspend(Duration::ZERO));
        assert!(a.sleeping());
        assert_eq!(v.meter(1)?[0].tokens, 34);
        assert!(v.check_calls(2, 1).is_err());
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn official_package_handshake_in_disposable_home() -> Result<()> {
    // This opt-in smoke test expects a network-isolated disposable home
    // and the pinned archives prefilled by the release test runner.
    if std::env::var_os("MAHI_ACP_TEST_PACKAGES").is_none() {
        return Ok(());
    }
    let cancel = AtomicBool::new(false);
    let dir = tempfile::tempdir()?;
    let mut failures = Vec::new();
    for source in Agent::ALL {
        if source == Agent::Antigravity {
            continue;
        }
        let test = || -> Result<()> {
            let package = Package::load(source, &cancel)?;
            let conn = Connection {
                agent: None,
                source,
                package,
                cwd: dir.path().to_path_buf(),
            };
            let mut peer = conn.open(&cancel)?;
            let reply = peer.rpc(
                "session/new",
                json!({"cwd":dir.path(),"mcpServers":[]}),
                &cancel,
                &mut Turn::default(),
            )?;
            ensure!(
                reply["error"]["code"] == -32000,
                "Expected an authentication request"
            );
            Ok(())
        };
        match test() {
            Ok(()) => eprintln!("OK {}", source.label()),
            Err(e) => {
                eprintln!("{} · {e:#}", source.label());
                failures.push(source);
            }
        }
    }
    ensure!(failures.is_empty(), "Failed {failures:?}");
    Ok(())
}

#[test]
fn model_options_and_session_keys_are_provider_specific() -> Result<()> {
    let data = json!({"sessionId":"x","configOptions":[{"id":"cb.model","category":"model","currentValue":"b","options":[{"options":[{"value":"a","name":"Alpha"},{"value":"b","name":"Beta"}]}]}]});
    let (_, models) = catalogue(Agent::CodeBuddy, &data)?;
    assert_eq!(models[0].config.as_deref(), Some("cb.model"));
    assert_eq!(models[0].id, "b");
    assert_eq!(
        Agent::ALL
            .map(|source| agent_key(source, "@chat-test"))
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        Agent::ALL.len()
    );
    assert_eq!(Agent::CodeBuddy.oauth(), Some("external"));
    assert_eq!(Agent::CodeBuddyCn.oauth(), Some("internal"));
    Ok(())
}

#[test]
fn codebuddy_credit_is_separate_from_context_and_other_chats() -> Result<()> {
    let mut t = Turn::default();
    for (sid, charge) in [("other", 100.0), ("s", 0.5), ("s", 0.25)] {
        t.update(&json!({"method":"session/update","params":{"sessionId":sid,"update":{"sessionUpdate":"usage_update","size":131072,"used":3000,"usage":{"credit":charge}}}}),"s")?;
    }
    assert_eq!(t.credits, Some(0.75));
    Ok(())
}
