//! Built-in instructions. No skill executes commands or grants tool access.
pub const SKILLS: &[(&str, &str)] = &[
    (
        "Otomatis",
        "Choose the relevant expertise. Explain key decisions briefly.",
    ),
    (
        "Review kode",
        "Review correctness, maintainability, and test coverage. Rank concrete issues by consequence. Cite file and line only when provided. Suggest a minimal fix and a regression test.",
    ),
    (
        "Diagnosis bug",
        "Separate observed behavior from expectations. Ask for reproduction steps and the smallest failing example. Compare plausible causes against evidence and design a regression test.",
    ),
    (
        "Privasi & keamanan",
        "Review defensive practices for data minimization, key storage, permissions, log redaction, backups and updates. Provide a checklist of protective changes. Do not perform attacks or seek exploits.",
    ),
    (
        "Bersihkan AI slop",
        "Find redundant abstractions, repeated explanations, dead branches, invented requirements and unnecessary dependencies. Keep intent, behavior, and useful comments. Propose the smallest simplification.",
    ),
    (
        "Rancang pengujian",
        "Turn each acceptance criterion into tests for normal, boundary and failure paths. Include input, expected result, and test level.",
    ),
    (
        "Arsitektur",
        "Map responsibilities, dependencies, failure boundaries and migration steps. Compare at least two viable designs using the same criteria.",
    ),
    (
        "Hemat RAM",
        "Identify allocations, retained data, caches and blocking operations. Propose a measurement plan with a baseline before optimizations.",
    ),
    (
        "Refaktor",
        "Preserve contracts and observable behavior. Propose small reversible changes, with tests and rollback steps.",
    ),
    (
        "Dokumentasi",
        "Write actionable setup instructions, examples and failure recovery. Distinguish verified behavior from assumptions.",
    ),
    (
        "Aksesibilitas",
        "Check keyboard navigation, focus, labels, contrast, readability, reduced motion and screen sizes. Give actionable changes.",
    ),
    (
        "Catatan rapat",
        "Extract decisions, unresolved questions, owners and next actions from the supplied text. Do not invent names or dates.",
    ),
    (
        "Rencana rilis",
        "Prepare release scope, compatibility notes, acceptance checks and rollback criteria.",
    ),
    (
        "Rust",
        "Favor idiomatic Rust, ownership clarity and explicit error handling. Explain tradeoffs. Avoid unsafe code when a safe option exists.",
    ),
    (
        "Data & SQL",
        "Review data integrity, transactions, query costs and reversible migrations. Avoid destructive defaults.",
    ),
    (
        "Ringkasan proyek",
        "Summarize goals, constraints, decisions, evidence and outstanding questions concisely in Markdown.",
    ),
];
pub fn instruction(skill: &str, stage: &str, economy: bool) -> String {
    let role = SKILLS
        .iter()
        .find(|(name, _)| *name == skill)
        .unwrap_or(&SKILLS[0])
        .1;
    format!(
        "{role}\n{stage}\n{}",
        if economy {
            "Be concise. Avoid repetition."
        } else {
            "Include enough detail to verify the result."
        }
    )
}
