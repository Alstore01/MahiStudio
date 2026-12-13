//! Native authorization-code flow. Listen only while a user is signing in.
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

pub(super) fn random() -> Result<String> {
    let mut b = [0; 32];
    getrandom::fill(&mut b)?;
    Ok(B64.encode(b))
}
fn host(v: &Vault) -> Result<String> {
    let folder = v
        .path()
        .ancestors()
        .nth(3)
        .context("Lokasi aplikasi tidak tersedia")?;
    let path = folder.join("host-id");
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join("host.lock"))?;
    lock.lock()?;
    if path.try_exists()? {
        let val = std::fs::read_to_string(&path)?;
        ensure!(
            val.starts_with("urn:uuid:") && val.len() == 45,
            "ID instalasi rusak."
        );
        return Ok(val);
    }
    let mut b = [0; 16];
    getrandom::fill(&mut b)?;
    b[6] = (b[6] & 15) | 64;
    b[8] = (b[8] & 63) | 128;
    let h = hex::encode(b);
    let val = format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    );
    let mut f = tempfile::NamedTempFile::new_in(folder)?;
    f.write_all(val.as_bytes())?;
    f.as_file().sync_all()?;
    f.persist_noclobber(path)?;
    Ok(val)
}
pub(super) struct Attempt {
    pub service: Service,
    pub client: String,
    pub nonce: String,
    pub verifier: Zeroizing<String>,
    pub redirect: String,
    state: String,
}
impl Attempt {
    pub fn new(service: Service, port: u16, client: String) -> Result<Self> {
        Ok(Self {
            service,
            client,
            nonce: random()?,
            verifier: Zeroizing::new(random()?),
            redirect: format!("http://127.0.0.1:{port}/auth/callback"),
            state: random()?,
        })
    }
    pub fn url(&self, host_id: &str) -> Result<Url> {
        let mut url = Url::parse(match self.service {
            Service::ChatGpt => "https://auth.openai.com/api/accounts/authorize",
            Service::OpenRouter => "https://openrouter.ai/auth",
        })?;
        let challenge = B64.encode(Sha256::digest(self.verifier.as_bytes()));
        {
            let mut params = url.query_pairs_mut();
            params
                .append_pair("state", &self.state)
                .append_pair("code_challenge_method", "S256")
                .append_pair("code_challenge", &challenge);
            if self.service == Service::OpenRouter {
                params.append_pair("callback_url", &self.redirect);
                drop(params);
                return Ok(url);
            }
            params
                .append_pair("redirect_uri", &self.redirect)
                .append_pair("client_id", &self.client)
                .append_pair("response_type", "code")
                .append_pair("nonce", &self.nonce);
            params
                .append_pair(
                    "scope",
                    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct",
                )
                .append_pair("resource", RESOURCE)
                .append_pair("ext_agent_host_id", host_id);
            if self.client == DYNAMIC {
                params.append_pair("agent_name_hint", "MahiStudio");
            }
        }
        Ok(url)
    }
    fn parse(&self, path: &str) -> Result<Option<(String, String)>> {
        if !path.starts_with("/auth/callback?") {
            return Ok(None);
        }
        let url =
            Url::parse(&format!("http://127.0.0.1{path}")).context("Callback tidak valid.")?;
        let mut params = BTreeMap::new();
        for (k, v) in url.query_pairs() {
            if params.insert(k, v).is_some() {
                return Ok(None);
            }
        }
        let get = |k: &str| params.get(k).map(|s| s.as_ref()).unwrap_or_default();
        if get("state") != self.state {
            return Ok(None);
        }
        ensure!(
            !params.contains_key("error"),
            "Login ditolak atau dibatalkan di penyedia."
        );
        let code = get("code");
        ensure!(!code.is_empty(), "Penyedia tidak memberikan kode masuk.");
        let mut client = self.client.clone();
        if self.service == Service::ChatGpt {
            let issued = get("client_id");
            if client == DYNAMIC {
                ensure!(
                    !issued.is_empty() && issued != DYNAMIC && issued.len() <= 256,
                    "Registrasi aplikasi belum selesai."
                );
                client = issued.to_owned();
            } else {
                ensure!(
                    issued.is_empty() || issued == client,
                    "Registrasi berbeda. Tambahkan akun baru."
                );
            }
        }
        Ok(Some((client, code.to_owned())))
    }
    fn wait(&self, listener: TcpListener, cancel: &AtomicBool) -> Result<(String, String)> {
        listener.set_nonblocking(true)?;
        let start = Instant::now();
        loop {
            ensure!(!cancel.load(Ordering::Relaxed), "Login dibatalkan.");
            ensure!(
                start.elapsed() < Duration::from_secs(240),
                "Waktu masuk habis. Coba lagi."
            );
            let (mut socket, _) = match listener.accept() {
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(80));
                    continue;
                }
                other => other?,
            };
            socket.set_read_timeout(Some(Duration::from_secs(2)))?;
            socket.set_write_timeout(Some(Duration::from_secs(2)))?;
            let mut first = String::new();
            let mut input = BufReader::new((&socket).take(16384));
            if input.read_line(&mut first).is_err() {
                continue;
            }
            let mut host_ok = false;
            let mut done = false;
            for line in input.lines().map_while(Result::ok) {
                if line.is_empty() {
                    done = true;
                    break;
                }
                if let Some((name, addr)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("host")
                {
                    host_ok = addr.trim() == listener.local_addr()?.to_string();
                }
            }
            let reply = if host_ok && done && first.starts_with("GET ") {
                self.parse(first.split_whitespace().nth(1).unwrap_or_default())
            } else {
                Ok(None)
            };
            let (status, body) = match &reply {
                Ok(None) => ("400 Bad Request", "Permintaan tidak dikenali."),
                Ok(Some(_)) => (
                    "200 OK",
                    "Kembali ke MahiStudio untuk melihat hasil verifikasi. Tab ini bisa ditutup.",
                ),
                Err(_) => (
                    "400 Bad Request",
                    "Login belum selesai. Kembali ke MahiStudio.",
                ),
            };
            let _ = write!(
                socket,
                "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            if let Some(result) = reply? {
                return Ok(result);
            }
        }
    }
}
pub(super) fn authorize(
    v: &Vault,
    service: Service,
    client: String,
    cancel: &AtomicBool,
    open: impl FnOnce(&str) -> Result<()>,
) -> Result<(Attempt, String)> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let mut a = Attempt::new(service, listener.local_addr()?.port(), client)?;
    let id = if service == Service::ChatGpt {
        host(v)?
    } else {
        String::new()
    };
    open(a.url(&id)?.as_str())?;
    let (client, code) = a.wait(listener, cancel)?;
    a.client = client;
    Ok((a, code))
}
fn decode(s: &str) -> Result<Vec<u8>> {
    B64.decode(s).context("Format identitas tidak sesuai.")
}
fn validate_claims(claims: &Value, a: &Attempt) -> Result<()> {
    let issuer = match a.service {
        Service::ChatGpt => "https://auth.openai.com",
        Service::OpenRouter => anyhow::bail!("Profil bukan OIDC."),
    };
    let aud = &claims["aud"];
    let audience = aud == &a.client
        || aud.as_array().is_some_and(|list| {
            list.iter().any(|v| v == &a.client) && (list.len() == 1 || claims["azp"] == a.client)
        });
    ensure!(
        claims["iss"] == issuer
            && audience
            && (claims.get("azp").is_none() || claims["azp"] == a.client)
            && claims["exp"].as_u64().is_some_and(|t| t > now())
            && claims["nonce"] == a.nonce
            && claims["sub"].as_str().is_some_and(|sub| !sub.is_empty()),
        "Verifikasi akun gagal. Ulangi login."
    );
    Ok(())
}
pub(super) fn identity(id: &str, a: &Attempt) -> Result<(String, String)> {
    let [header, body, sig] = id
        .split('.')
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| anyhow::anyhow!("Identitas tidak lengkap."))?;
    let meta: Value = serde_json::from_slice(&decode(header)?)?;
    ensure!(
        meta["alg"] == "RS256" && meta["kid"].is_string(),
        "Algoritme identitas tidak didukung."
    );
    let address = match a.service {
        Service::ChatGpt => "https://auth.openai.com/.well-known/jwks.json",
        Service::OpenRouter => anyhow::bail!("Profil bukan OIDC."),
    };
    let jwks = read_json(client(Duration::from_secs(15))?.get(address))?;
    let key = jwks["keys"]
        .as_array()
        .and_then(|keys| {
            keys.iter()
                .find(|k| k["kid"] == meta["kid"] && k["kty"] == "RSA")
        })
        .context("Kunci verifikasi penyedia tidak ditemukan.")?;
    let rsa = RsaPublicKeyComponents {
        n: decode(key["n"].as_str().unwrap_or_default())?,
        e: decode(key["e"].as_str().unwrap_or_default())?,
    };
    rsa.verify(
        &RSA_PKCS1_2048_8192_SHA256,
        format!("{header}.{body}").as_bytes(),
        &decode(sig)?,
    )
    .map_err(|_| anyhow::anyhow!("Identitas belum terverifikasi."))?;
    let claims: Value = serde_json::from_slice(&decode(body)?)?;
    validate_claims(&claims, a)?;
    Ok((
        claims["sub"].as_str().unwrap_or_default().into(),
        claims["email"]
            .as_str()
            .unwrap_or(a.service.label())
            .chars()
            .filter(|c| !c.is_control())
            .take(100)
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_authorization_round_trip_over_loopback() -> Result<()> {
        for provider in [Service::ChatGpt, Service::OpenRouter] {
            let listener = TcpListener::bind(("127.0.0.1", 0))?;
            let addr = listener.local_addr()?;
            let a = Attempt::new(provider, addr.port(), DYNAMIC.into())?;
            let url = a.url("urn:uuid:example")?;
            let p: BTreeMap<_, _> = url.query_pairs().collect();
            assert_eq!(p["state"], a.state);
            assert_eq!(p["code_challenge_method"], "S256");
            assert!(!url.as_str().contains(a.verifier.as_str()));
            if provider == Service::ChatGpt {
                assert_eq!(p["agent_name_hint"], "MahiStudio");
                assert_eq!(p["client_id"], DYNAMIC);
                assert_eq!(p["redirect_uri"], a.redirect);
            } else {
                assert_eq!(p["callback_url"], a.redirect);
                assert_eq!(url.host_str(), Some("openrouter.ai"));
            }
            let path = format!(
                "/auth/callback?code=demo&client_id=demo-client&state={}",
                a.state
            );
            let client = std::thread::spawn(move || -> Result<()> {
                let mut socket = std::net::TcpStream::connect(addr)?;
                socket.set_read_timeout(Some(Duration::from_secs(4)))?;
                write!(socket, "GET {path} HTTP/1.1\r\nHost: {addr}\r\n\r\n")?;
                let mut reply = String::new();
                socket.read_to_string(&mut reply)?;
                assert!(reply.starts_with("HTTP/1.1 200"));
                Ok(())
            });
            let (id, code) = a.wait(listener, &AtomicBool::new(false))?;
            assert_eq!(code, "demo");
            if provider == Service::ChatGpt {
                assert_eq!(id, "demo-client");
            }
            client.join().unwrap()?;
        }
        Ok(())
    }
    #[test]
    fn cancellation_and_declined_consent_stop_the_pending_login() -> Result<()> {
        let a = Attempt::new(Service::ChatGpt, 4055, "registered".into())?;
        let url = a.url("example")?;
        assert!(!url.as_str().contains("agent_name_hint"));
        assert!(
            a.parse(&format!(
                "/auth/callback?state={}&error=access_denied",
                a.state
            ))
            .is_err()
        );
        assert!(
            a.wait(TcpListener::bind(("127.0.0.1", 0))?, &AtomicBool::new(true))
                .is_err()
        );
        let valid = json!({"aud":"registered","iss":"https://auth.openai.com","exp":now()+600,"nonce":a.nonce,"sub":"example"});
        validate_claims(&valid, &a)?;
        Ok(())
    }
}
