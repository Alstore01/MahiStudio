use serde::{Deserialize, Serialize};

/// A fixed catalogue of first-party ACP hosts. Capabilities are confirmed by
/// the native agent on startup. Credentials never pass through this catalogue.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Agent {
    Antigravity,
    CodeBuddy,
    Copilot,
    Cursor,
    Gemini,
    Qoder,
    Augment,
    CodeBuddyCn,
}
impl Agent {
    pub const ALL: [Self; 8] = [
        Self::Antigravity,
        Self::CodeBuddy,
        Self::Copilot,
        Self::Cursor,
        Self::Gemini,
        Self::Qoder,
        Self::Augment,
        Self::CodeBuddyCn,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Antigravity => "Antigravity",
            Self::CodeBuddy => "CodeBuddy",
            Self::CodeBuddyCn => "CodeBuddy CN",
            Self::Copilot => "GitHub Copilot",
            Self::Cursor => "Cursor",
            Self::Gemini => "Gemini",
            Self::Qoder => "Qoder",
            Self::Augment => "Augment",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Antigravity => "Akun Google · Agen resmi",
            Self::CodeBuddy => "Tencent · Google atau GitHub",
            Self::CodeBuddyCn => "Tencent · WeChat",
            Self::Copilot => "GitHub · Copilot",
            Self::Cursor => "Akun Cursor",
            Self::Gemini => "Google · Gemini CLI",
            Self::Qoder => "Akun Qoder",
            Self::Augment => "Augment Code · Auggie",
        }
    }
    pub fn package(self) -> &'static str {
        match self {
            Self::Antigravity => "antigravity",
            Self::CodeBuddy | Self::CodeBuddyCn => "codebuddy-code",
            Self::Copilot => "copilot",
            Self::Cursor => "cursor",
            Self::Gemini => "gemini",
            Self::Qoder => "qoder",
            Self::Augment => "auggie",
        }
    }
    pub fn download(self) -> &'static str {
        match self {
            Self::Antigravity => "117 MB",
            Self::CodeBuddy | Self::CodeBuddyCn => "85 MB + Node 59 MB",
            Self::Copilot => "181 MB",
            Self::Cursor => "171 MB",
            Self::Gemini => "21 MB + Node 59 MB",
            Self::Qoder => "39 MB + Node 59 MB",
            Self::Augment => "5 MB + Node 59 MB",
        }
    }
    pub fn node(self) -> bool {
        matches!(
            self,
            Self::CodeBuddy | Self::CodeBuddyCn | Self::Gemini | Self::Qoder | Self::Augment
        )
    }
    pub fn acp(self) -> &'static [&'static str] {
        match self {
            Self::Antigravity => &["acp", "--sandbox", "--disable-telemetry"],
            Self::Cursor => &["acp"],
            _ => &["--acp"],
        }
    }
    pub fn browser_command(self) -> Option<&'static [&'static str]> {
        match self {
            Self::Copilot => Some(&["login", "--web-flow"]),
            Self::Cursor | Self::Qoder => Some(&["login"]),
            Self::Augment => Some(&["login", "--headless"]),
            _ => None,
        }
    }
    pub fn oauth(self) -> Option<&'static str> {
        match self {
            Self::Antigravity | Self::Gemini => Some("oauth-personal"),
            Self::CodeBuddy => Some("external"),
            Self::CodeBuddyCn => Some("internal"),
            _ => None,
        }
    }
}
