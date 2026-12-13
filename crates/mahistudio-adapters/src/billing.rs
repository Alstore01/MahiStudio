//! Optional, provider-published limits. A missing value is never zero.
use super::*;
use reqwest::header::HeaderMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reading {
    pub label: String,
    pub percent: Option<u8>,
}
impl Reading {
    pub fn router(info: &conversation::SubscriptionInfo) -> Self {
        let percent = info.token_quota.filter(|q| *q > 0).map(|q| {
            (((q as i128 - info.tokens_used as i128) * 100 / q as i128).clamp(0, 100)) as u8
        });
        let detail = match info.token_quota.filter(|q| *q > 0) {
            Some(n) => format!(
                "{} dari {n} token tersisa",
                n.saturating_sub(info.tokens_used).clamp(0, n)
            ),
            None => format!("{} token terpakai", info.tokens_used),
        };
        let until = info
            .expires_at
            .as_ref()
            .map(|v| format!(" · berakhir {}", mahistudio_harness::clip(v, 32)))
            .unwrap_or_default();
        Self {
            label: format!(
                "{} · {detail}{until}",
                mahistudio_harness::clip(&info.tier, 32)
            ),
            percent,
        }
    }
    pub fn openrouter(data: &Value) -> Result<Self> {
        let data = &data["data"];
        let used = data["usage"]
            .as_f64()
            .context("Pemakaian kunci tidak tersedia.")?;
        let mut label = format!("Terpakai {used:.4} kredit");
        let remaining = data["limit_remaining"].as_f64();
        let percent = remaining
            .zip(data["limit"].as_f64())
            .filter(|(_, n)| *n > 0.0)
            .map(|(r, n)| (r / n * 100.).clamp(0., 100.) as u8);
        if let Some(left) = remaining {
            label.push_str(&format!(" · sisa batas kunci {left:.4} kredit"));
        } else {
            label.push_str(" · sisa batas kunci tidak dilaporkan");
        }
        label.push_str(match data["limit_reset"].as_str() {
            Some("daily") => " · reset harian",
            Some("weekly") => " · reset mingguan",
            Some("monthly") => " · reset bulanan",
            _ => "",
        });
        Ok(Self { label, percent })
    }
    fn deepseek(data: &Value) -> Result<Self> {
        let balances: Vec<_> = data["balance_infos"]
            .as_array()
            .context("Saldo belum tersedia.")?
            .iter()
            .filter_map(|b| {
                let currency = b["currency"]
                    .as_str()
                    .filter(|s| matches!(*s, "USD" | "CNY"))?;
                let n = b["total_balance"]
                    .as_str()?
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())?;
                Some(format!("{currency} {n:.4}"))
            })
            .collect();
        ensure!(!balances.is_empty(), "Saldo tidak diberikan.");
        Ok(Self {
            label: format!("Saldo {}", balances.join(" · ")),
            percent: None,
        })
    }
}
pub const KNOWN: [&str; 6] = [
    "https://mahirouter.cv/v1/chat/completions",
    "http://127.0.0.1:20800/v1/chat/completions",
    "https://api.deepseek.com/v1/chat/completions",
    "https://api.deepseek.com/chat/completions",
    "https://openrouter.ai/api/v1/chat/completions",
    "https://api.deepseek.com/beta/chat/completions",
];
pub fn read(v: &Vault, m: &conversation::Model) -> Result<Reading> {
    let ep = m.endpoint.as_str();
    ensure!(KNOWN.contains(&ep), "Penyedia tidak dikenali.");
    let name = conversation::key_name(ep);
    ensure!(
        m.key.as_deref() == Some(name.as_str()),
        "Kunci terikat tidak tersedia."
    );
    let key = v.get_secret(&name)?;
    if ep == KNOWN[0] || ep == KNOWN[1] {
        return Ok(Reading::router(&conversation::subscription(
            ep, &key, true,
        )?));
    }
    let openrouter = ep == KNOWN[4];
    let url = if openrouter {
        "https://openrouter.ai/api/v1/key"
    } else {
        "https://api.deepseek.com/user/balance"
    };
    let data = read_json(
        client(Duration::from_secs(12))?
            .get(url)
            .bearer_auth(key.as_str()),
    )?;
    if openrouter {
        Reading::openrouter(&data)
    } else {
        Reading::deepseek(&data)
    }
}

fn reset_delay(value: &str) -> Option<u32> {
    if value.is_empty() || value.len() > 48 || !value.is_ascii() {
        return None;
    }
    let mut secs = 0.0;
    let mut rest = value;
    while !rest.is_empty() {
        let offset = rest.find(|c: char| !c.is_ascii_digit() && c != '.')?;
        let n = rest[..offset].parse::<f64>().ok()?;
        rest = &rest[offset..];
        let (unit, mul) = [
            ("ms", 0.001),
            ("s", 1.0),
            ("m", 60.),
            ("h", 3600.),
            ("d", 86400.),
        ]
        .into_iter()
        .find(|(u, _)| rest.starts_with(u))?;
        rest = &rest[unit.len()..];
        secs += n * mul;
    }
    (secs <= 31. * 86400.).then_some(secs.ceil() as u32)
}
pub(crate) fn rates(v: &Vault, key: &str, h: &HeaderMap) {
    for (unit, title) in [("tokens", "token"), ("requests", "permintaan")] {
        let get = |k: &str| {
            h.get(format!("x-ratelimit-{k}-{unit}"))
                .and_then(|v| v.to_str().ok())
        };
        if let (Some(r), Some(n)) = (
            get("remaining").and_then(|n| n.parse().ok()),
            get("limit").and_then(|n| n.parse().ok()),
        ) {
            let _ = v.observe_rate(key, title, r, n, get("reset").and_then(reset_delay));
        }
    }
}
#[test]
fn provider_balances_and_windows() -> Result<()> {
    assert_eq!(reset_delay("6m0s"), Some(360));
    assert_eq!(reset_delay("3s400ms"), Some(4));
    assert_eq!(reset_delay("1h2m"), Some(3720));
    assert_eq!(reset_delay("3600"), None);
    let n = Reading::openrouter(&json!({"data":{"usage":2,"limit":8,"limit_remaining":6}}))?;
    assert_eq!(n.percent, Some(75));
    let d =
        Reading::deepseek(&json!({"balance_infos":[{"currency":"USD","total_balance":"1.23"}]}))?;
    assert!(d.label.contains("USD 1.2300"));
    assert!(d.percent.is_none());
    let root = tempfile::tempdir()?;
    let v = Vault::open_with_key(&root.path().join("db"), &[28; 32])?;
    let mut h = HeaderMap::new();
    for (k, t) in [
        ("x-ratelimit-limit-tokens", "1200"),
        ("x-ratelimit-remaining-tokens", "0"),
        ("x-ratelimit-reset-tokens", "1m30s"),
    ] {
        h.insert(k, t.parse()?);
    }
    rates(&v, "demo", &h);
    let state = v.quota_state()?;
    assert_eq!(state.rates.len(), 1);
    assert_eq!(state.rates[0].remaining, 0);
    assert_eq!(state.rates[0].reset, Some(state.rates[0].updated + 90));
    Ok(())
}
