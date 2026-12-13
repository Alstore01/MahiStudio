use super::*;
use reqwest::blocking::{RequestBuilder, Response};
use std::io::{BufRead, BufReader};
const ROUTER: &str = "https://openrouter.ai/api/v1";
const MAX_BODY: u64 = 16 * 1024 * 1024;
fn send(request: RequestBuilder) -> Result<Response> {
    send_metered(request, None)
}
fn send_metered(request: RequestBuilder, observer: Option<(&Vault, &str)>) -> Result<Response> {
    let r = request
        .send()
        .map_err(|_| anyhow::anyhow!("Gagal menghubungi penyedia. Periksa jaringan."))?;
    if let Some((vault, key)) = observer {
        billing::rates(vault, key, r.headers());
    }
    let code = r.status().as_u16();
    match code {
        200..=299 => Ok(r),
        401 | 403 => anyhow::bail!("Akses ditolak. Periksa izin dan masuk ulang melalui Akun AI."),
        402 | 429 => anyhow::bail!("Batas paket atau kuota tercapai. Cek pemakaian di Akun AI."),
        _ => {
            let mut buf = Vec::new();
            r.take(16384).read_to_end(&mut buf)?;
            if exceeds_context(&buf) {
                return Err(ContextFull.into());
            }
            anyhow::bail!("Penyedia mengembalikan HTTP {code}.")
        }
    }
}
fn json_body(req: RequestBuilder) -> Result<Value> {
    let mut data = Vec::new();
    send(req)?.take(MAX_BODY + 1).read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= MAX_BODY, "Respons melebihi batas.");
    serde_json::from_slice(&data).context("Respons penyedia tidak sesuai.")
}
fn catalog(p: &mut Profile, data: &Value) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    let (items, key) = match p.service {
        Service::ChatGpt => ("models", "slug"),
        Service::OpenRouter => ("data", "id"),
    };
    for entry in data[items]
        .as_array()
        .context("Katalog model tidak dikenali.")?
    {
        if p.service == Service::ChatGpt && entry["visibility"] != "list" {
            continue;
        }
        let Some(id) = entry[key].as_str() else {
            continue;
        };
        if id.is_empty()
            || id.len() > 200
            || id.chars().any(char::is_control)
            || ids.iter().any(|v| v == id)
        {
            continue;
        }
        if let Some(n) = entry["display_name"]
            .as_str()
            .or_else(|| entry["displayName"].as_str())
            .or_else(|| entry["name"].as_str())
            && n != id
            && !n.is_empty()
            && n.len() < 180
            && !n.chars().any(char::is_control)
        {
            p.names.insert(id.into(), n.into());
        }
        ids.push(id.to_owned());
    }
    ensure!(
        !ids.is_empty(),
        "Tidak ada model chat tersedia untuk akun ini."
    );
    Ok(ids)
}
pub(super) fn list(p: &mut Profile, s: &Session) -> Result<Vec<String>> {
    let http = client(Duration::from_secs(30))?;
    let req = match p.service {
        Service::ChatGpt => http.get(format!("{RESOURCE}/models")),
        Service::OpenRouter => http.get(format!("{ROUTER}/models")),
    };
    let data = json_body(req.bearer_auth(&s.access))?;
    p.names.clear();
    catalog(p, &data)
}
fn responses_payload(id: &str, system: &str, messages: &[Value], limit: u32) -> Value {
    json!({"model":id,"instructions":format!("{system}\nKeep the answer within {limit} tokens."),
        "input":messages,"store":false,"stream":true})
}
fn completed(event: &Value) -> Result<String> {
    let mut text = Vec::new();
    if let Some(items) = event["response"]["output"].as_array() {
        for item in items.iter().filter(|x| x["type"] == "message") {
            if let Some(parts) = item["content"].as_array() {
                text.extend(
                    parts
                        .iter()
                        .filter(|p| p["type"] == "output_text")
                        .filter_map(|p| p["text"].as_str()),
                );
            }
        }
    }
    Ok(text.join("\n"))
}
fn stream(input: impl Read) -> Result<(String, Option<u64>)> {
    let mut text = String::new();
    for line in BufReader::new(input.take(MAX_BODY)).lines() {
        let line = line.context("Aliran jawaban terputus.")?;
        let Some(data) = line.strip_prefix("data:").map(str::trim) else {
            continue;
        };
        if data.is_empty() || data == "[DONE]" {
            continue;
        }
        let event: Value =
            serde_json::from_str(data).context("Format aliran model tidak valid.")?;
        match event["type"].as_str() {
            Some("response.output_text.delta") => {
                text.push_str(event["delta"].as_str().unwrap_or_default());
                ensure!(text.len() <= 256 * 1024, "Jawaban terlalu panjang.");
            }
            Some("response.completed") => {
                let final_text = completed(&event)?;
                return Ok((
                    if final_text.is_empty() {
                        text
                    } else {
                        final_text
                    },
                    event["response"]["usage"]["total_tokens"].as_u64(),
                ));
            }
            Some("error" | "response.failed" | "response.incomplete") => {
                if event["code"] == "context_length_exceeded"
                    || event["response"]["error"]["code"] == "context_length_exceeded"
                    || exceeds_context(data.as_bytes())
                {
                    return Err(ContextFull.into());
                }
                anyhow::bail!(
                    "ChatGPT tidak menyelesaikan jawaban. Cek akses paket atau kuota akun."
                );
            }
            _ => {}
        }
    }
    anyhow::bail!("Aliran berakhir sebelum jawaban lengkap.")
}
pub(super) fn ask(
    s: &Session,
    id: &str,
    system: &str,
    messages: &[Value],
    limit: u32,
    observer: (&Vault, &str),
) -> Result<(String, Option<u64>)> {
    let http = client(Duration::from_secs(150))?;
    let (answer, tokens) = match s.service {
        Service::OpenRouter => {
            let mut all = vec![json!({"role":"system","content":system})];
            all.extend_from_slice(messages);
            let data = json_body(
                http.post(format!("{ROUTER}/chat/completions"))
                    .bearer_auth(&s.access)
                    .json(&json!({"model":id,"messages":all,"stream":false,"max_tokens":limit})),
            )?;
            (
                data["choices"][0]["message"]["content"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                data["usage"]["total_tokens"].as_u64(),
            )
        }

        Service::ChatGpt => {
            let req = http
                .post(format!("{RESOURCE}/responses"))
                .bearer_auth(&s.access)
                .header("Accept", "text/event-stream")
                .json(&responses_payload(id, system, messages, limit));
            stream(send_metered(req, Some(observer))?)?
        }
    };
    ensure!(
        !answer.trim().is_empty() && answer.len() <= 256 * 1024,
        "Jawaban kosong atau terlalu panjang."
    );
    Ok((redact(answer.trim()), tokens))
}

pub(super) fn quota(s: &Session) -> Result<billing::Reading> {
    let req = client(Duration::from_secs(14))?
        .get(format!("{ROUTER}/key"))
        .bearer_auth(&s.access);
    billing::Reading::openrouter(&json_body(req)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn response_stream_records_tokens_and_returns_final_once() -> Result<()> {
        let s = concat!(
            "data: {\"type\":\"response.output_text.delta\",\"delta\":\"halo\"}\n\n",
            "data: {\"type\":\"response.completed\",\"response\":{\"usage\":{\"total_tokens\":35},\"output\":[{\"type\":\"message\",\"content\":[{\"type\":\"output_text\",\"text\":\"halo dunia\"}]}]}}\n\n"
        );
        assert_eq!(stream(s.as_bytes())?, ("halo dunia".into(), Some(35)));
        assert!(stream(&s.as_bytes()[..40]).is_err());
        let req = responses_payload(
            "demo",
            "task",
            &[json!({"content":"hai","role":"user"})],
            42,
        );
        assert!(req["input"].is_array() && req["stream"] == true && req["store"] == false);
        assert!(req.get("max_output_tokens").is_none());
        Ok(())
    }
    #[test]
    fn provider_quota_is_distinct_from_measured_tokens() -> Result<()> {
        let msg = billing::Reading::openrouter(
            &json!({"data":{"usage":1.5,"limit_remaining":2.5,"limit_reset":"weekly"}}),
        )?;
        assert!(msg.label.contains("2.5000") && msg.label.contains("mingguan"));
        let missing =
            billing::Reading::openrouter(&json!({"data":{"usage":0.0,"limit_remaining":null}}))?;
        assert!(missing.label.contains("tidak dilaporkan"));
        Ok(())
    }
    #[test]
    fn only_listed_chatgpt_models_are_selectable() -> Result<()> {
        let mut profile = Profile {
            service: Service::ChatGpt,
            id: "12345".into(),
            client_id: "example".into(),
            subject: "user".into(),
            label: "Test".into(),
            connected: true,
            names: BTreeMap::new(),
        };
        let ids = catalog(
            &mut profile,
            &json!({"models":[{"slug":"primary","visibility":"list","display_name":"Primary"},{"slug":"internal","visibility":"hide"}]}),
        )?;
        assert_eq!(ids, ["primary"]);
        assert_eq!(profile.names["primary"], "Primary");
        profile.service = Service::OpenRouter;
        assert_eq!(
            catalog(
                &mut profile,
                &json!({"data":[{"id":"a/b"},{"id":"a/b"},{"id":"c/d"}]})
            )?,
            ["a/b", "c/d"]
        );
        Ok(())
    }
}
