//! Restricted wire format. Only the harness can create verification records.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VERSION: u8 = 1;
pub const MAX_PATCH: usize = 48 * 1024;
pub const MAX_CONTEXT: usize = 4096;

pub fn valid_id(name: &str) -> bool {
    (1..=48).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Implementer,
    Reviewer,
    Arbiter,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemFact {
    pub check: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub detail: String,
}

/// A turn carries a slice, the current delta and the last decision. History lives in the vault.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    pub v: u8,
    pub round: u16,
    pub role: Role,
    pub goal: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub context: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub diff: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<SystemFact>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub feedback: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub enum Reply {
    Patch {
        claim: String,
        diff: String,
    },
    Counter {
        claim: String,
        diff: String,
    },
    Critique {
        file: String,
        line: u32,
        issue: String,
        evidence: String,
    },
    Ack {
        evidence: String,
    },
}

fn meaningful(s: &str) -> bool {
    (8..=1024).contains(&s.trim().len()) && s.len() <= 1024
}

impl Reply {
    pub fn parse(role: Role, raw: &str) -> Result<Self> {
        ensure!(raw.len() <= MAX_PATCH * 2, "respons terlalu panjang");
        let msg: Self = serde_json::from_str(raw)?;
        match (&msg, role) {
            (Self::Patch { claim, diff }, Role::Implementer)
            | (Self::Counter { claim, diff }, Role::Reviewer) => {
                ensure!(
                    meaningful(claim)
                        && diff.len() <= MAX_PATCH
                        && diff.contains("\n@@ ")
                        && diff.contains("\n+++ "),
                    "butuh klaim dan unified diff"
                );
            }
            (
                Self::Critique {
                    file,
                    line,
                    issue,
                    evidence,
                },
                Role::Reviewer | Role::Arbiter,
            ) => {
                ensure!(
                    !file.is_empty()
                        && file.len() <= 256
                        && *line > 0
                        && meaningful(issue)
                        && meaningful(evidence),
                    "kritik butuh lokasi, isu, dan bukti"
                );
            }
            (Self::Ack { evidence }, Role::Reviewer | Role::Arbiter) => {
                ensure!(meaningful(evidence), "ACK tanpa bukti");
            }
            _ => anyhow::bail!("operasi tidak diizinkan untuk peran ini"),
        }
        Ok(msg)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Usage {
    pub calls: u32,
    pub charged: u64,
    pub reported: Option<u64>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Budget {
    pub limit: u64,
    pub agents: BTreeMap<String, Usage>,
}

impl Budget {
    pub fn new(limit: u64) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }
    pub fn spent(&self) -> u64 {
        self.agents.values().map(|v| v.charged).sum()
    }
    /// Reserve conservatively before dispatch. Providers without a meter retain the full reservation.
    pub fn reserve(&mut self, agent: &str, bytes: usize, max_output: u32) -> Result<u64> {
        let n = (bytes as u64).saturating_add(128 + u64::from(max_output));
        ensure!(
            self.limit.saturating_sub(self.spent()) >= n,
            "anggaran token tidak cukup sebelum memanggil {agent}"
        );
        let u = self.agents.entry(agent.to_owned()).or_default();
        u.calls += 1;
        u.charged += n;
        Ok(n)
    }
    pub fn settle(&mut self, agent: &str, reservation: u64, reported: Option<u64>) -> Result<()> {
        let Some(total) = reported else { return Ok(()) };
        let entry = self
            .agents
            .get_mut(agent)
            .ok_or_else(|| anyhow::anyhow!("reservasi tidak ditemukan"))?;
        ensure!(
            total > 0 && reservation <= entry.charged,
            "meter token tidak valid"
        );
        entry.reported = Some(entry.reported.unwrap_or_default().saturating_add(total));
        entry.charged = (entry.charged - reservation).saturating_add(total);
        ensure!(
            self.spent() <= self.limit,
            "penggunaan aktual melewati anggaran"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_forged_facts_and_empty_ack() {
        for raw in [
            r#"{"op":"fact","ok":true}"#,
            r#"{"op":"ack","evidence":"yes"}"#,
            r#"{"op":"ack","evidence":"tests passed","ok":true}"#,
        ] {
            assert!(Reply::parse(Role::Reviewer, raw).is_err());
        }
        assert!(
            Reply::parse(Role::Implementer, r#"{"op":"ack","evidence":"cargo test"}"#).is_err()
        );
    }
    #[test]
    fn budget_is_per_task_and_metered_per_agent() {
        let mut b = Budget::new(600);
        let r = b.reserve("a", 200, 200).unwrap();
        assert!(b.reserve("b", 100, 10).is_err());
        b.settle("a", r, Some(33)).unwrap();
        b.reserve("b", 100, 10).unwrap();
        assert_eq!(b.spent(), 271);
        assert_eq!(b.agents.len(), 2);
    }
}
