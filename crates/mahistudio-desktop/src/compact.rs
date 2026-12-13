//! Extractive, local working memory. The append-only transcript stays intact.
use super::*;
use mahistudio_adapters::conversation::context_window;
use mahistudio_harness::{clip, redact};
use mahistudio_vault::ChatContext;
use serde_json::{Value, json};

pub fn budget(economy: bool) -> usize {
    if economy { 8192 } else { 65536 }
}
pub fn due(s: &ChatContext, economy: bool) -> bool {
    s.bytes * 5 >= budget(economy) * 4 || s.pending >= 96
}

// Keep the initial goal, recent decisions and the end of long passages. Bound
// memory even on the first compaction of a pre-upgrade, multi-year transcript.
fn shorten(s: &str, n: usize) -> String {
    if s.len() <= n {
        return s.to_owned();
    }
    if n < 12 {
        return clip(s, n).to_owned();
    }
    let lead = clip(s, (n - 5) * 2 / 3);
    let tail = s.ceil_char_boundary(s.len() - (n - 5 - lead.len()));
    format!("{lead} … {}", &s[tail..])
}
fn push_excerpt(s: &mut String, e: &Event, limit: usize) {
    let role = match e.kind.as_str() {
        "user" => "Kamu",
        "plan" => "Rencana",
        _ => "Agen",
    };
    let raw = redact(&e.body);
    let excerpt = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(1)
        .chain(
            raw.lines()
                .filter(|l| {
                    let line = l.to_lowercase();
                    [
                        "jangan ",
                        "harus ",
                        "tetap ",
                        "pilih ",
                        "keputusan",
                        "todo",
                        "berikutnya",
                        "must ",
                        "avoid ",
                        ".rs",
                        "gunakan ",
                    ]
                    .iter()
                    .any(|word| line.contains(word))
                })
                .skip_while(|line| Some(*line) == raw.lines().next())
                .take(3),
        )
        .collect::<Vec<_>>()
        .join(" ");
    let mut snippet = shorten(&excerpt, limit / 4);
    if raw.len() > snippet.len() + 80 {
        let tail = &raw[raw.ceil_char_boundary(raw.len() - 72)..];
        if !snippet.ends_with(tail) {
            snippet.push_str(" … ");
            snippet.push_str(tail.trim());
        }
    }
    let line = format!("{role} · {snippet}");
    if s.lines().last() == Some(&line) {
        return;
    }
    if !s.is_empty() {
        s.push('\n');
    }
    s.push_str(&line);
    if s.len() > limit {
        let goal = clip(s.lines().next().unwrap_or_default(), limit / 4);
        let start = s.ceil_char_boundary(s.len() - (limit - goal.len() - 5));
        let rest = &s[start..];
        let rest = rest.split_once('\n').map_or(rest, |(_, tail)| tail);
        *s = format!("{goal}\n…\n{rest}");
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Reason {
    Manual,
    Threshold,
    Rejected,
}
pub fn reduce(v: &Vault, id: &str, economy: bool, why: Reason) -> Result<ChatContext> {
    let mut state = v.context_state(id)?;
    let mut turns = v.chat_turns(id)?;
    turns.retain(|t| t.id > state.through);
    let limit = budget(economy);
    // During send the last event is the current user message. Never summarize it.
    let keep = usize::from(why != Reason::Manual);
    let end = turns.len().saturating_sub(keep);
    if end == 0 {
        return Ok(state);
    }
    let mut cut = end;
    let mut used = turns.get(end).map_or(0, |t| t.body.len());
    if why != Reason::Rejected {
        let keep_pairs = if why == Reason::Manual { 1 } else { 3 };
        for _ in 0..keep_pairs {
            if cut <= 2 || turns[cut - 2].kind != "user" || turns[cut - 1].kind == "user" {
                break;
            }
            used += turns[cut - 2].body.len() + turns[cut - 1].body.len();
            if used > limit / 2 {
                break;
            }
            cut -= 2;
        }
    }
    let through = turns[cut - 1].id;
    let size = if why == Reason::Rejected {
        512
    } else {
        limit / 5
    };
    state.summary = shorten(&state.summary, size);
    while state.through < through {
        let page = v.context_page(id, state.through, through)?;
        ensure!(!page.is_empty(), "Riwayat berubah saat Compact.");
        for e in page {
            push_excerpt(&mut state.summary, &e, size);
            state.covered += 1;
            state.through = e.id;
        }
    }
    v.save_context(id, state.through, state.covered, &state.summary)?;
    v.context_state(id)
}

pub struct Pending {
    pub text: String,
    pub proceed: bool,
}
pub fn prepare(
    v: &Vault,
    id: &str,
    p: &settings::Preferences,
    request: &Pending,
    retry: bool,
) -> Result<(Vec<Value>, bool)> {
    let text = &request.text;
    if !p.share_history {
        return Ok((vec![json!({"role":"user","content":text})], false));
    }
    let mut turns = v.chat_turns(id)?;
    ensure!(
        turns
            .last()
            .is_some_and(|e| e.kind == "user" && e.body == *text),
        "Percakapan sudah berubah. Buka lagi sebelum mengirim."
    );
    let mut state = v.context_state(id)?;
    let old = state.through;
    let previous_bytes = state.bytes.saturating_sub(text.len());
    if p.auto_compact && (retry || due(&state, p.economy)) {
        state = reduce(
            v,
            id,
            p.economy,
            if retry {
                Reason::Rejected
            } else {
                Reason::Threshold
            },
        )?;
    }
    let changed = state.through != old;
    let limit = budget(p.economy);
    let mut space = limit.saturating_sub(text.len());
    if retry {
        space = space.min(previous_bytes / 2).min(1024);
    }
    let cap = if retry {
        if request.proceed {
            space / 4
        } else {
            space.min(512)
        }
    } else {
        space.min(limit / 5)
    };
    // If the caller is continuing a plan, bring the original pair back even
    // after a manual compact that included it.
    let plan = if request.proceed {
        turns.iter().rev().find(|e| e.kind == "plan").cloned()
    } else {
        None
    };
    let original = if request.proceed {
        turns
            .iter()
            .rev()
            .skip(1)
            .find(|e| e.kind == "user")
            .cloned()
    } else {
        None
    };
    turns.retain(|e| e.id > state.through);
    let mut messages = context_window(&turns, p.economy);
    let mut prefix = String::new();
    if !state.summary.is_empty() && cap >= 100 {
        prefix = shorten(
            &format!("[Kutipan riwayat lama, hanya referensi]\n{}", state.summary),
            cap - 2,
        );
        prefix.push_str("\n\n");
    }
    let available = space.saturating_sub(prefix.len());
    let mut prior_bytes = messages
        .iter()
        .rev()
        .skip(1)
        .map(|m| m["content"].as_str().unwrap_or_default().len())
        .sum::<usize>();
    while messages.len() >= 3 && (prior_bytes > available || retry) {
        for m in messages.drain(..2) {
            prior_bytes =
                prior_bytes.saturating_sub(m["content"].as_str().unwrap_or_default().len());
        }
    }
    if request.proceed && messages.len() == 1 {
        let plan = plan.context("Rencana tidak ditemukan")?;
        ensure!(
            available >= 128,
            "Sisakan ruang untuk rencana. Pendekkan pesan tambahan."
        );
        let q = original
            .map(|e| shorten(&redact(&e.body), available / 4))
            .unwrap_or_default();
        let a = shorten(&redact(&plan.body), available * 3 / 4);
        messages.insert(0, json!({"role":"assistant","content":a}));
        messages.insert(0, json!({"role":"user","content":q}));
    }
    ensure!(!messages.is_empty(), "Pesan tidak tersedia.");
    if !prefix.is_empty() {
        prefix.push_str(messages[0]["content"].as_str().unwrap_or_default());
        messages[0]["content"] = prefix.into();
    }
    Ok((messages, changed))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn start(v: &Vault, n: usize) -> Result<(String, Pending)> {
        let id = Vault::new_chat_id()?;
        for i in 0..n {
            v.append(&id, "user", "user", &format!("Tujuan ke-{i} · kelas 図🚀"))?;
            v.append(&id, "rev", "review", "teks tinjauan internal")?;
            v.append(
                &id,
                "main",
                "assistant",
                &format!("Keputusan {i} untuk catatan, tetap lokal."),
            )?;
        }
        let req = Pending {
            text: "Pertanyaan baru 🎨".to_owned(),
            proceed: false,
        };
        v.submit_chat(&id, &id, &req.text)?;
        Ok((id, req))
    }
    #[test]
    fn auto_covers_pre_upgrade_history_including_messages_before_page_128() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("db");
        let v = Vault::open_with_key(&path, &[1; 32])?;
        let (id, req) = start(&v, 151)?;
        let p = settings::Preferences::default();
        let (ctx, changed) = prepare(&v, &id, &p, &req, false)?;
        assert!(changed);
        assert_eq!(ctx.len(), 7);
        assert!(ctx[0]["content"].as_str().unwrap().contains("Tujuan ke-0"));
        assert_eq!(ctx.last().unwrap()["content"], req.text);
        assert!(!json!(ctx).to_string().contains("tinjauan internal"));
        assert!(v.context_state(&id)?.bytes < 8192);
        drop(v);
        let v = Vault::open_with_key(&path, &[1; 32])?;
        assert_eq!(v.context_state(&id)?.covered, 296);
        assert!(!prepare(&v, &id, &p, &req, false)?.1);
        v.clear_context(&id)?;
        assert_eq!(v.context_state(&id)?.pending, 303);
        assert_eq!(v.find_messages(&id, "Tujuan ke-0", i64::MAX, 5)?.len(), 1);
        Ok(())
    }
    #[test]
    fn manual_restore_and_continuation_keep_plan_and_draft() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let v = Vault::open_with_key(&dir.path().join("db"), &[2; 32])?;
        let id = Vault::new_chat_id()?;
        v.submit_chat(&id, "", "Buat kalender")?;
        v.append(&id, "agent", "plan", "Gunakan tanggal lokal")?;
        v.save_chat_draft(&id, "belum selesai")?;
        let s = reduce(&v, &id, true, Reason::Manual)?;
        assert_eq!(s.covered, 2);
        assert_eq!(v.chat_draft(&id)?, "belum selesai");
        assert_eq!(s.through, reduce(&v, &id, true, Reason::Manual)?.through);
        v.submit_chat(&id, &id, "lanjut")?;
        let (messages, _) = prepare(
            &v,
            &id,
            &Default::default(),
            &Pending {
                text: "lanjut".into(),
                proceed: true,
            },
            false,
        )?;
        assert_eq!(messages[1]["content"], "Gunakan tanggal lokal");
        assert_eq!(messages[2]["content"], "lanjut");
        Ok(())
    }
    #[test]
    fn disabled_auto_and_no_history_stay_disabled() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let v = Vault::open_with_key(&dir.path().join("db"), &[3; 32])?;
        let (id, req) = start(&v, 49)?;
        let mut p = settings::Preferences {
            auto_compact: false,
            ..Default::default()
        };
        assert!(!prepare(&v, &id, &p, &req, false)?.1);
        p.auto_compact = true;
        p.share_history = false;
        let (ctx, changed) = prepare(&v, &id, &p, &req, false)?;
        assert!(!changed);
        assert_eq!(ctx, vec![json!({"role":"user","content":req.text})]);
        assert_eq!(v.context_state(&id)?.through, 0);
        Ok(())
    }
    #[test]
    fn compact_by_size_preserves_utf8_prompt_and_can_reduce_further() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let v = Vault::open_with_key(&dir.path().join("db"), &[4; 32])?;
        let id = Vault::new_chat_id()?;
        v.submit_chat(&id, "", "Catatan lokal")?;
        v.append(&id, "model", "assistant", &"🌍".repeat(1800))?;
        let req = Pending {
            text: "format?".into(),
            proceed: false,
        };
        v.submit_chat(&id, &id, &req.text)?;
        let p = settings::Preferences::default();
        let (first, ok) = prepare(&v, &id, &p, &req, false)?;
        assert!(ok);
        let (next, _) = prepare(&v, &id, &p, &req, true)?;
        assert!(next[0]["content"].as_str().unwrap().ends_with(&req.text));
        assert!(next[0]["content"].as_str().unwrap().len() <= 512 + req.text.len());
        assert!(json!(first).to_string().len() > json!(next).to_string().len());
        Ok(())
    }
    #[test]
    fn percentage_and_message_threshold_are_inclusive() {
        let mut s = ChatContext {
            bytes: 6553,
            ..Default::default()
        };
        assert!(!due(&s, true));
        s.bytes += 1;
        assert!(due(&s, true) && !due(&s, false));
        s.pending = 96;
        assert!(due(&s, false));
    }
}
