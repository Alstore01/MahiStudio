//! The dashboard keeps provider readings, local budgets and user-entered
//! estimates separate. We never infer a subscription balance from API calls.
use super::*;
use mahistudio_adapters::{
    billing::{self, Reading},
    conversation::{self, Model},
};
use mahistudio_vault::QuotaState;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Dashboard {
    pub state: QuotaState,
    pub selected: Option<String>,
    pub cap: String,
    pub copilot: Option<String>,
    pub reset: String,
    pub low: bool,
    pub query: String,
    pub errors: BTreeSet<String>,
    pub last_sync: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub reading: Reading,
    pub date: String,
}
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub fn countdown(reset: i64, current: i64) -> String {
    let seconds = reset.saturating_sub(current);
    if seconds <= 0 {
        return "waktu reset lewat · cek ulang".into();
    }
    let minutes = seconds.saturating_add(59) / 60;
    if minutes >= 1440 {
        format!("reset {} hari {} jam", minutes / 1440, minutes % 1440 / 60)
    } else if minutes >= 60 {
        format!("reset {} jam {} mnt", minutes / 60, minutes % 60)
    } else {
        format!("reset {minutes} mnt")
    }
}
pub fn percent(left: i64, total: i64) -> u8 {
    if total <= 0 {
        return 0;
    }
    ((left.clamp(0, total) as i128 * 100) / total as i128) as u8
}

#[derive(Clone)]
pub enum Target {
    Profile(Profile),
    Api(Model),
}
impl Target {
    fn read(&self, v: &Vault) -> Result<Reading> {
        match self {
            Self::Profile(p) => p.quota(v),
            Self::Api(m) => billing::read(v, m),
        }
    }
}
pub fn targets(p: &settings::Preferences) -> BTreeMap<String, Target> {
    let mut rows = BTreeMap::new();
    for a in &p.profiles {
        if a.connected && a.service == Service::OpenRouter {
            rows.insert(a.meter_key(), Target::Profile(a.clone()));
        }
    }
    for m in &p.models {
        if billing::KNOWN.contains(&m.endpoint.as_str()) && m.key.is_some() {
            rows.entry(m.meter_key())
                .or_insert_with(|| Target::Api(m.clone()));
        }
    }
    rows
}
pub fn sync(
    v: &Vault,
    targets: BTreeMap<String, Target>,
) -> Result<Vec<(String, Option<Snapshot>)>> {
    let mut result = Vec::new();
    for (key, target) in targets {
        let reading = target.read(v).ok();
        let date = v.clock_label()?;
        result.push((key, reading.map(|reading| Snapshot { reading, date })));
    }
    Ok(result)
}

pub struct Line {
    pub key: String,
    pub name: String,
    pub status: &'static str,
    pub calls: i64,
    pub tokens: Option<i64>,
    pub used_today: i64,
    pub cap: u32,
    pub low: bool,
    pub agent: Option<Agent>,
    pub service: Option<Service>,
}
impl settings::Settings {
    pub fn reload_usage(&mut self, v: &Vault) -> Result<()> {
        self.dashboard.state = v.quota_state()?;
        self.days = self.days.max(1);
        self.usage = if self.days == 1 {
            self.dashboard.state.today.clone()
        } else {
            v.meter(self.days)?
        };
        self.usage_date = v.clock_label()?;
        Ok(())
    }
    pub fn lines(&self) -> Vec<Line> {
        let p = &self.prefs;
        let state = &self.dashboard.state;
        let mut keys = BTreeSet::new();
        for a in &p.linked_agents {
            keys.insert(a.label().to_owned());
        }
        for a in &p.profiles {
            keys.insert(a.meter_key());
        }
        let mut api = BTreeSet::new();
        for model in &p.models {
            if !model.endpoint.starts_with("account://") {
                api.insert(model.meter_key());
            }
        }
        keys.extend(api.iter().cloned());
        keys.extend(self.usage.iter().map(|u| u.provider.clone()));
        keys.extend(p.reports.keys().cloned());
        keys.extend(state.caps.keys().cloned());
        keys.extend(p.notes_quota.iter().map(|n| n.provider.clone()));
        keys.extend(state.rates.iter().map(|n| n.provider.clone()));
        let mut rows = Vec::new();
        for key in keys {
            let agent = Agent::ALL.into_iter().find(|a| a.label() == key);
            let profile = p.profiles.iter().find(|a| a.meter_key() == key);
            let status = if let Some(source) = agent {
                if let Some(a) = self.agents.get(&source) {
                    if a.sleeping() { "Tidur" } else { "Aktif" }
                } else if p.linked_agents.contains(&source) {
                    "Hubungkan ulang"
                } else {
                    "Riwayat"
                }
            } else if let Some(a) = profile {
                if a.connected { "Tersimpan" } else { "Keluar" }
            } else if api.contains(&key) {
                if key.starts_with("127.") || key.starts_with("[::1]") {
                    "Lokal"
                } else {
                    "API"
                }
            } else {
                "Riwayat"
            };
            let name = if let Some(a) = profile {
                let brand = if a.service == Service::ChatGpt {
                    "Codex"
                } else {
                    a.service.label()
                };
                format!(
                    "{brand} · {} · {}",
                    a.label,
                    a.id.chars().take(5).collect::<String>()
                )
            } else {
                settings::catalog::by_host(&key)
                    .map_or_else(|| key.clone(), |p| format!("{} API", p.name))
            };
            let (mut calls, mut tokens, mut reported) = (0, 0, 0);
            for m in self.usage.iter().filter(|m| m.provider == key) {
                calls += m.calls;
                tokens += m.tokens;
                reported += m.measured;
            }
            let used_today = state
                .today
                .iter()
                .filter(|m| m.provider == key)
                .map(|m| m.calls)
                .sum::<i64>();
            let cap = state.caps.get(&key).copied().unwrap_or(0);
            let low = (cap > 0 && percent(i64::from(cap) - used_today, i64::from(cap)) <= 20)
                || p.reports
                    .get(&key)
                    .and_then(|b| b.reading.percent)
                    .is_some_and(|n| n <= 20)
                || p.notes_quota.iter().any(|n| {
                    n.provider == key && n.percent <= 20 && n.reset.is_none_or(|r| r > state.now)
                })
                || state.rates.iter().any(|r| {
                    r.provider == key
                        && r.reset.is_none_or(|t| t > state.now)
                        && percent(r.remaining, r.total) <= 20
                });
            rows.push(Line {
                key,
                name,
                agent,
                status,
                calls,
                tokens: (reported > 0).then_some(tokens),
                used_today,
                cap,
                low,
                service: profile.map(|a| a.service),
            });
        }
        rows.sort_by_key(|row| (!row.low, std::cmp::Reverse(row.calls)));
        rows
    }
}
pub fn record_router(
    p: &mut settings::Preferences,
    base: &str,
    status: &conversation::SubscriptionInfo,
    v: &Vault,
) -> Result<()> {
    let key = if base.trim_end_matches('/') == conversation::MAHI_LOCAL {
        "127.0.0.1:20800"
    } else {
        "mahirouter.cv"
    };
    p.reports.insert(
        key.into(),
        Snapshot {
            reading: Reading::router(status),
            date: v.clock_label()?,
        },
    );
    Ok(())
}
pub fn meter(p: &settings::Preferences, m: &Model) -> String {
    p.account(m)
        .map_or_else(|| m.meter_key(), Profile::meter_key)
}
pub fn preflight(v: &Vault, p: &settings::Preferences) -> Result<()> {
    let mut work = BTreeMap::new();
    for (i, m) in p.team().enumerate() {
        *work.entry(meter(p, m)).or_insert(0usize) += 1 + if i == 0 {
            p.partners.len().div_ceil(chat::GROUP)
        } else {
            0
        };
    }
    for (key, required) in work {
        v.check_account(&key, required)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_provider_cap_counts_every_reviewer_and_synthesis() -> Result<()> {
        let d = tempfile::tempdir()?;
        let v = Vault::open_with_key(&d.path().join("caps.db"), &[4; 32])?;
        let model = |i: usize| Model {
            id: format!("m{i}"),
            endpoint: "https://api.groq.com/openai/v1/chat/completions".into(),
            key: None,
        };
        let p = settings::Preferences {
            primary: Some(model(0)),
            partners: (1..=9).map(model).collect(),
            ..Default::default()
        };
        v.set_account_cap("api.groq.com", 11)?;
        assert!(preflight(&v, &p).is_err());
        v.set_account_cap("api.groq.com", 12)?;
        preflight(&v, &p)?;
        Ok(())
    }
    #[test]
    fn no_implicit_refill_or_estimated_credits() {
        assert_eq!(percent(-2, 10), 0);
        assert_eq!(percent(42, 100), 42);
        assert!(countdown(125, 100).contains("1 mnt"));
        assert!(countdown(100, 120).contains("cek ulang"));
        let mut s = settings::Settings::default();
        s.prefs.linked_agents = vec![Agent::CodeBuddy, Agent::Copilot];
        s.dashboard.state.now = 100;
        s.prefs.notes_quota.push(settings::QuotaNote {
            provider: "CodeBuddy".into(),
            group: "5 jam".into(),
            percent: 10,
            date: "".into(),
            reset: Some(150),
        });
        let rows = s.lines();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].low && !rows[1].low);
        assert!(rows[0].tokens.is_none());
        s.dashboard.state.now = 160;
        assert!(s.lines().iter().all(|r| !r.low));
    }
}
