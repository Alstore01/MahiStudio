//! Task intent and execution policy are independent, per-space preferences.
use crate::{i18n::tr, settings::Preferences};
use anyhow::{Context, Result, ensure};
use mahistudio_adapters::conversation::{Model, model_id};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Mode {
    Plan,
    Edit,
    #[default]
    Automatic,
}
impl Mode {
    pub const ALL: [Self; 3] = [Self::Plan, Self::Edit, Self::Automatic];
    pub fn label(self) -> &'static str {
        match self {
            Self::Plan => "Plan",
            Self::Edit => "Edit",
            Self::Automatic => "Otomatis",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Self::Plan => {
                tr("Susun rencana dan tanyakan hal yang belum jelas. Tunggu sebelum mengedit.")
            }
            Self::Edit => tr("Langsung usulkan perubahan konkret dan cara mengujinya."),
            Self::Automatic => {
                tr("Jawab langsung untuk tugas yang jelas. Susun rencana saat perlu klarifikasi.")
            }
        }
    }
    pub fn prompt(self) -> &'static str {
        match self {
            Self::Plan => {
                "Plan mode. Propose a concise plan only. Ask as many focused questions as needed, without a fixed count. Never repeat answered questions. Wait for approval. Do not generate an implementation."
            }
            Self::Edit => {
                "Edit mode. Give the requested implementation directly. For code changes, provide a concrete patch or replacement and how to verify it. Ask only for essential missing information. Never claim to have applied changes."
            }
            Self::Automatic => {
                "Choose the right response. For clear tasks and questions, start with [[EDIT]] and answer directly, including concrete changes when requested. For ambiguous or complex projects, start with [[PLAN]] and propose a plan, ask as many focused questions as necessary, avoid repeating answered questions and wait for approval. Never claim to have applied changes."
            }
        }
    }
    pub fn classify(self, reply: &str) -> (Self, &str) {
        let s = reply.trim();
        let plan = s.strip_prefix("[[PLAN]]");
        let body = plan
            .or_else(|| s.strip_prefix("[[EDIT]]"))
            .unwrap_or(s)
            .trim();
        let mode = match self {
            Self::Automatic if plan.is_some() => Self::Plan,
            Self::Automatic => Self::Edit,
            _ => self,
        };
        (mode, body)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Policy {
    #[default]
    RequestReview,
    Auto,
    Turbo,
}
impl Policy {
    pub const ALL: [Self; 3] = [Self::RequestReview, Self::Auto, Self::Turbo];
    pub fn label(self) -> &'static str {
        match self {
            Self::RequestReview => "Request Review",
            Self::Auto => "Auto",
            Self::Turbo => "Turbo",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Self::RequestReview => {
                tr("Konfirmasi sebelum berbagi ke tim, mengirim ke API, atau memulai tugas Git.")
            }
            Self::Auto => tr("Mulai tanpa konfirmasi awal. Di chat, peninjau bekerja bergiliran."),
            Self::Turbo => tr("Jalankan beberapa peninjau sekaligus sesuai batas paralel."),
        }
    }
}

impl Preferences {
    pub fn team(&self) -> impl Iterator<Item = &Model> {
        self.primary.iter().chain(&self.partners)
    }
    pub fn team_label(&self) -> String {
        if self.partners.is_empty() {
            tr("Tambah anggota").into()
        } else {
            format!("{} · {}", tr("Tim chat"), self.team().count())
        }
    }
    pub fn workers(&self) -> usize {
        if self.policy == Policy::Turbo {
            self.parallelism.clamp(1, mahistudio_adapters::MAX_WORKERS)
        } else {
            1
        }
    }
    pub fn retain_team(&mut self) {
        let mut seen = self
            .primary
            .iter()
            .map(|m| model_id(&m.id))
            .collect::<BTreeSet<_>>();
        let available = self
            .models
            .iter()
            .map(|m| (&m.id, &m.endpoint, &m.key))
            .collect::<BTreeSet<_>>();
        self.partners.retain(|m| {
            available.contains(&(&m.id, &m.endpoint, &m.key)) && seen.insert(model_id(&m.id))
        });
    }
    pub fn toggle(&mut self, model: Model) -> Result<()> {
        let lead = self
            .primary
            .as_ref()
            .context(tr("Pilih model utama dulu."))?;
        let key = model_id(&model.id);
        ensure!(
            model_id(&lead.id) != key,
            tr("Model ini sudah menjadi model utama.")
        );
        ensure!(self.models.contains(&model), tr("Model sudah terputus."));
        if let Some(i) = self.partners.iter().position(|m| model_id(&m.id) == key) {
            if self.partners[i] == model {
                self.partners.remove(i);
            } else {
                self.partners[i] = model;
            }
        } else {
            self.partners.push(model);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn legacy_team_and_modes() -> Result<()> {
        let main = json!({"id":"a","endpoint":"local"});
        let b = json!({"id":"b","endpoint":"local"});
        let v = json!({"primary":main, "models":[main,b], "partner":b, "plan":false});
        let mut p: Preferences = serde_json::from_value(v)?;
        assert_eq!(p.mode, Mode::Edit);
        assert_eq!(p.partners[0].id, "b");
        let mut alias = p.partners[0].clone();
        alias.id = "A:latest".into();
        p.models.push(alias.clone());
        assert!(p.toggle(alias).is_err());
        let new: Preferences = serde_json::from_str(&serde_json::to_string(&p)?)?;
        assert_eq!(new.partners, p.partners);
        p.toggle(p.partners[0].clone())?;
        assert!(p.partners.is_empty());
        Ok(())
    }
    #[test]
    fn intent_and_concurrency_are_independent() {
        assert_eq!(Mode::Automatic.classify("[[PLAN]]\nA"), (Mode::Plan, "A"));
        assert_eq!(Mode::Automatic.classify("B"), (Mode::Edit, "B"));
        assert_eq!(Mode::Plan.classify("[[EDIT]] B"), (Mode::Plan, "B"));
        let mut p = Preferences {
            parallelism: 999,
            ..Default::default()
        };
        assert_eq!(p.workers(), 1);
        p.policy = Policy::Turbo;
        assert_eq!(p.workers(), mahistudio_adapters::MAX_WORKERS);
    }
}
