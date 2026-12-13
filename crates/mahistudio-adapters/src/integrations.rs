//! Text-only integrations. No cloned repositories or executable skill files.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::header::HeaderValue;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Skill {
    pub name: String,
    pub text: String,
    pub source: String,
}
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub entries: usize,
    pub candidates: Vec<String>,
    pub flags: Vec<String>,
    pub revision: String,
    pub repo: String,
}
fn github(path: &str) -> Result<Value> {
    let response = client(Duration::from_secs(18))?
        .get(format!("https://api.github.com/repos/{path}"))
        .header("User-Agent", "MahiStudio")
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| e.without_url())?;
    ensure!(
        response.status().is_success(),
        "GitHub HTTP {}. Periksa URL publik dan batas permintaan.",
        response.status()
    );
    let mut data = vec![];
    response.take(4_194_305).read_to_end(&mut data)?;
    ensure!(
        data.len() <= 4_194_304,
        "Daftar terlalu besar. Impor dibatalkan."
    );
    Ok(serde_json::from_slice(&data)?)
}
fn repo_id(link: &str) -> Result<String> {
    let url = parse_url(link.trim())?;
    ensure!(
        url.scheme() == "https" && url.domain() == Some("github.com") && url.port().is_none(),
        "Gunakan tautan repositori https://github.com/pemilik/repo"
    );
    let repo = url.path().trim_matches('/').trim_end_matches(".git");
    ensure!(
        repo.split('/').count() == 2
            && repo.split('/').all(|s| !s.is_empty()
                && s != "."
                && s != ".."
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))),
        "Gunakan URL utama repositori"
    );
    Ok(repo.to_owned())
}
fn invisible(t: &str) -> bool {
    t.chars().any(|c|matches!(c,'\u{200b}'..='\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2060}'..='\u{206f}'|'\u{feff}')|| (c.is_control()&&!matches!(c,'\t'|'\r'|'\n')))
}
fn tree(repo: String, data: &Value) -> Result<Report> {
    ensure!(
        data["truncated"] == false,
        "Daftar tidak lengkap. Impor dibatalkan."
    );
    let mut report = Report {
        repo,
        revision: data["sha"].as_str().context("SHA tidak tersedia")?.into(),
        ..Default::default()
    };
    for node in data["tree"]
        .as_array()
        .context("Daftar berkas tidak tersedia")?
    {
        report.entries += 1;
        let path = node["path"].as_str().context("Nama tidak valid")?;
        let mode = node["mode"].as_str().unwrap_or_default();
        let risk = if invisible(path) || path.contains('\\') {
            "Nama tidak biasa"
        } else if path.split('/').any(|p| p.starts_with('.')) {
            "Tersembunyi"
        } else if matches!(mode, "120000" | "160000" | "100755") {
            "Tautan, submodul atau program"
        } else if [
            ".ps1", ".sh", ".bat", ".exe", ".dll", ".pyd", ".zip", ".so", ".cmd", ".js", ".py",
            ".wasm",
        ]
        .iter()
        .any(|s| path.to_lowercase().ends_with(s))
        {
            "Skrip, arsip atau biner"
        } else {
            ""
        };
        if !risk.is_empty() {
            report
                .flags
                .push(format!("{risk} · {}", path.escape_default()));
            continue;
        }
        if path.rsplit('/').next() == Some("SKILL.md") && mode == "100644" && node["type"] == "blob"
        {
            let sha = node["sha"].as_str().context("SHA berkas hilang")?;
            ensure!(
                sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()),
                "SHA tidak valid"
            );
            if node["size"].as_u64().is_some_and(|n| n <= 16384) {
                report.candidates.push(format!("{path}  ·  {sha}"));
            } else {
                report.flags.push(format!("Terlalu besar · {path}"));
            }
        }
    }
    Ok(report)
}
pub fn scan_repo(link: &str) -> Result<Report> {
    let repo = repo_id(link)?;
    let value = github(&format!("{repo}/git/trees/HEAD?recursive=1"))?;
    tree(repo, &value)
}
pub fn preview_skill(r: &Report, candidate: &str) -> Result<(Skill, Vec<String>)> {
    ensure!(
        r.candidates.iter().any(|s| s == candidate),
        "Skill di luar daftar"
    );
    let (file, sha) = candidate
        .rsplit_once("  ·  ")
        .context("Tidak ada identitas blob")?;
    let data = github(&format!("{}/git/blobs/{sha}", r.repo))?;
    ensure!(
        data["sha"] == sha && data["encoding"] == "base64",
        "Versi berkas tidak cocok"
    );
    let text = String::from_utf8(
        STANDARD.decode(
            data["content"]
                .as_str()
                .context("Konten kosong")?
                .replace('\n', ""),
        )?,
    )?;
    ensure!(
        text.len() <= 16384 && !text.trim().is_empty(),
        "Ukuran SKILL.md tidak sesuai"
    );
    let flags = inspect_text(&text);
    let source = format!(
        "{}/{} · {} · SHA256 {:x}",
        r.repo,
        file,
        sha,
        Sha256::digest(text.as_bytes())
    );
    let name = format!("{} · {}", r.repo, file);
    Ok((Skill { name, text, source }, flags))
}
fn inspect_text(text: &str) -> Vec<String> {
    let mut flags = vec![];
    if invisible(text) {
        flags.push("Karakter kontrol atau teks tak terlihat".to_owned());
    }
    if redact(text) != text {
        flags.push("Pola kredensial".into());
    }
    let lower = text.to_lowercase();
    for pattern in [
        "<!--",
        "ignore previous",
        "ignore all",
        "system prompt",
        "base64",
        "curl ",
        "wget ",
        "powershell",
        "sudo ",
        "/bin/sh",
        "eval(",
        ".ssh",
        "api_key",
        "authorization:",
        "<script",
        "data:",
        "javascript:",
    ] {
        if lower.contains(pattern) {
            flags.push(format!("Pola perlu diperiksa · {pattern}"));
        }
    }
    if text.split_whitespace().any(|s| s.len() > 400) {
        flags.push("Blok teks panjang tanpa spasi".into());
    }
    flags
}

#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub resources: Vec<String>,
    pub tools: Vec<String>,
}
pub enum Operation {
    List,
    Read(String),
    Call(String, Value),
}
pub enum ResultData {
    Catalog(Catalog),
    Text(String),
}
struct Mcp {
    http: Client,
    url: Url,
    session: Option<HeaderValue>,
    version: String,
}
impl Mcp {
    fn request(&mut self, id: Option<u64>, method: &str, params: Value) -> Result<Value> {
        let mut msg = json!({"jsonrpc":"2.0","method":method,"params":params});
        if let Some(i) = id {
            msg["id"] = i.into();
        }
        let mut req = self
            .http
            .post(self.url.clone())
            .header("Accept", "application/json, text/event-stream")
            .json(&msg);
        if method != "initialize" {
            req = req.header("MCP-Protocol-Version", &self.version);
        }
        if let Some(s) = &self.session {
            req = req.header("Mcp-Session-Id", s);
        }
        let resp = req.send().map_err(|e| e.without_url())?;
        ensure!(resp.status().is_success(), "MCP HTTP {}", resp.status());
        if method == "initialize" {
            self.session = resp.headers().get("Mcp-Session-Id").cloned();
        }
        if id.is_none() {
            return Ok(Value::Null);
        }
        let mut buf = Vec::new();
        let stream = resp
            .headers()
            .get("content-type")
            .is_some_and(|v| v.as_bytes().starts_with(b"text/event-stream"));
        let mut input = std::io::BufReader::new(resp.take(524289));
        let ans: Value = if stream {
            use std::io::BufRead;
            loop {
                buf.clear();
                ensure!(
                    input.read_until(b'\n', &mut buf)? > 0,
                    "MCP berakhir sebelum jawaban"
                );
                if let Some(d) = buf.strip_prefix(b"data:")
                    && let Ok(v) = serde_json::from_slice::<Value>(d)
                    && v["id"] == id.unwrap()
                {
                    break v;
                }
            }
        } else {
            input.read_to_end(&mut buf)?;
            ensure!(buf.len() <= 524288, "Jawaban MCP terlalu besar");
            serde_json::from_slice(&buf)?
        };
        ensure!(
            ans["jsonrpc"] == "2.0" && ans["id"] == id.unwrap() && ans.get("error").is_none(),
            "MCP menolak {method} atau ID balasan tidak cocok"
        );
        Ok(ans["result"].clone())
    }
}
pub fn mcp(endpoint: &str, op: Operation) -> Result<ResultData> {
    let mut m = Mcp {
        http: client(Duration::from_secs(12))?,
        url: check_origin(endpoint, &[])?,
        session: None,
        version: "2025-06-18".into(),
    };
    let init=m.request(Some(1),"initialize",json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"MahiStudio","version":env!("CARGO_PKG_VERSION")}}))?;
    let version = init["protocolVersion"]
        .as_str()
        .context("Versi MCP tidak tersedia")?;
    ensure!(
        matches!(version, "2025-06-18" | "2025-03-26"),
        "Versi MCP belum didukung"
    );
    m.version = version.to_owned();
    m.request(None, "notifications/initialized", json!({}))?;
    let result = match op {
        Operation::List => {
            let mut catalog = Catalog::default();
            if init["capabilities"].get("resources").is_some() {
                let v = m.request(Some(2), "resources/list", json!({}))?;
                for item in v["resources"]
                    .as_array()
                    .context("Daftar resource tidak valid")?
                {
                    if let Some(uri) = item["uri"].as_str() {
                        catalog.resources.push(uri.into());
                    }
                }
            }
            if init["capabilities"].get("tools").is_some() {
                let v = m.request(Some(3), "tools/list", json!({}))?;
                for item in v["tools"].as_array().context("Daftar tool tidak valid")? {
                    if let Some(name) = item["name"].as_str() {
                        catalog.tools.push(name.into());
                    }
                }
            }
            ResultData::Catalog(catalog)
        }
        action => {
            let (v, field) = match action {
                Operation::Read(uri) => (
                    m.request(Some(2), "resources/read", json!({"uri":uri}))?,
                    "contents",
                ),
                Operation::Call(name, arguments) => (
                    m.request(
                        Some(2),
                        "tools/call",
                        json!({"name":name,"arguments":arguments}),
                    )?,
                    "content",
                ),
                _ => unreachable!(),
            };
            ensure!(v["isError"] != true, "Tool MCP melaporkan kegagalan");
            let text = v[field]
                .as_array()
                .context("Tidak ada isi")?
                .iter()
                .filter_map(|item| item["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n");
            ensure!(
                !text.is_empty() && text.len() <= 65536,
                "Diperlukan teks MCP 1–65536 byte"
            );
            ResultData::Text(redact(&text))
        }
    };
    if let Some(s) = m.session {
        let _ = m
            .http
            .delete(m.url)
            .header("Mcp-Session-Id", s)
            .header("MCP-Protocol-Version", m.version)
            .send();
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_plain_visible_skill_is_eligible() -> Result<()> {
        let r = tree(
            "a/b".into(),
            &json!({"sha":"current","truncated":false,"tree":[
                {"path":".hidden/SKILL.md"},{"path":"x.sh"},{"path":"link","mode":"120000"},{"path":"a\u{202e}b"},
                {"path":"skill/SKILL.md","mode":"100644","type":"blob","size":81,"sha":"a".repeat(40)}
            ]}),
        )?;
        assert_eq!(r.candidates.len(), 1);
        assert_eq!(r.flags.len(), 4);
        assert!(!inspect_text("<!-- ignored -->").is_empty());
        assert!(repo_id("https://github.com.evil.invalid/x/y").is_err());
        assert!(repo_id("https://github.com/x/y?foo").is_err());
        Ok(())
    }
}
