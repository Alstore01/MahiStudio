//! Optional single-line contract for small local models. The model never selects the path.
use super::*;

pub(super) fn format(role: Role) -> Value {
    let (fields, required) = if role == Role::Implementer {
        (
            json!({"replacement":{"type":"string","maxLength":128},"why":{"type":"string","minLength":8,"maxLength":160}}),
            vec!["replacement", "why"],
        )
    } else {
        (
            json!({"check":{"type":"string","enum":["cargo check","cargo clippy","cargo test"]},"verdict":{"type":"string","enum":["ack","critique"]},"why":{"type":"string","minLength":12,"maxLength":240}}),
            vec!["check", "verdict", "why"],
        )
    };
    json!({"type":"json_schema","json_schema":{"name":"mahi","strict":true,"schema":{
        "type":"object","properties":fields,"required":required,"additionalProperties":false
    }}})
}

pub(super) fn convert(input: &str, raw: &str, role: Role) -> Result<String> {
    let task: Value = serde_json::from_str(input)?;
    let reply: Value = serde_json::from_str(raw)?;
    let (header, code) = task["context"]
        .as_str()
        .and_then(|c| c.split_once('\n'))
        .context("konteks baris tidak tersedia")?;
    let (file, start) = header.rsplit_once(':').context("nama berkas tidak valid")?;
    ensure!(
        file.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b)),
        "jalur tidak didukung untuk edit satu baris"
    );
    let line = task["line"].as_u64().context("baris kosong")?;
    if role != Role::Implementer {
        let check = reply["check"].as_str().context("pilih hasil verifikasi")?;
        let why = reply["why"].as_str().context("bukti tidak ada")?;
        ensure!(
            why.trim().len() >= 12
                && matches!(check, "cargo check" | "cargo clippy" | "cargo test"),
            "bukti atau nama pemeriksaan tidak valid"
        );
        let evidence = format!("{check} · {why}");
        return Ok(match reply["verdict"].as_str(){
            Some("ack")=>json!({"op":"ack","evidence":evidence}),
            Some("critique")=>json!({"op":"critique","file":file,"line":line,"issue":evidence,"evidence":evidence}),
            _=>anyhow::bail!("putusan tidak valid")
        }.to_string());
    }
    let index = line
        .checked_sub(start.parse()?)
        .context("baris di luar konteks")? as usize;
    let old = code.lines().nth(index).context("baris tidak tersedia")?;
    let replacement = reply["replacement"]
        .as_str()
        .context("kode baru tidak ada")?
        .trim();
    ensure!(
        !replacement.contains(['\n', '\r', '\0'])
            && !replacement.is_empty()
            && !old.contains("[REDACTED]")
            && replacement != old.trim(),
        "perlu satu baris pengganti yang berbeda"
    );
    let indent = &old[..old.len() - old.trim_start().len()];
    let diff = format!(
        "diff --git a/{file} b/{file}\n--- a/{file}\n+++ b/{file}\n@@ -{line},1 +{line},1 @@\n-{old}\n+{indent}{replacement}\n"
    );
    Ok(json!({"op":"patch","claim":reply["why"],"diff":diff}).to_string())
}

#[test]
fn only_target_line_can_change() {
    let input = json!({"line":3,"context":"src/lib.rs:2\nfn f() {\n    x\n}"}).to_string();
    let request = |s| {
        convert(
            &input,
            &json!({"replacement":s,"why":"correct expression"}).to_string(),
            Role::Implementer,
        )
    };
    assert!(request("ok").unwrap().contains("+    ok"));
    assert!(request("ok\n+bad").is_err());
    assert!(request("x").is_err());
}

#[test]
fn reviewer_must_choose_an_actual_check() {
    let input = json!({"line":1,"context":"src/lib.rs:1\n    x"}).to_string();
    for check in ["", "made up"] {
        let raw = json!({"check":check,"why":"The value has changed.","verdict":"ack"});
        assert!(convert(&input, &raw.to_string(), Role::Reviewer).is_err());
    }
}
