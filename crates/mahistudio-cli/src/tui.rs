//! Read-only War Room. Agent processes never write directly to the terminal.
use std::io::{self, IsTerminal};
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Result, ensure};
use crossterm::event::{self, KeyCode, KeyEventKind, KeyModifiers};
use mahistudio_protocol::{Budget, Reply, SystemFact};
use mahistudio_vault::{Event, Vault};
use ratatui::Frame;
use ratatui::layout::{Constraint::*, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, List, ListItem, ListState, Paragraph, Wrap};

const NAVY: Color = Color::Rgb(12, 14, 31);
const PANEL: Color = Color::Rgb(21, 25, 49);
const BLUE: Color = Color::Rgb(50, 65, 224);
const CYAN: Color = Color::Rgb(96, 240, 255);
const YELLOW: Color = Color::Rgb(255, 222, 62);
const INK: Color = Color::Rgb(234, 237, 255);
const MUTED: Color = Color::Rgb(149, 163, 202);
const RED: Color = Color::Rgb(255, 132, 144);
const GREEN: Color = Color::Rgb(108, 237, 187);
const POLL: Duration = Duration::from_millis(750);

pub fn monitor(project: &Path, task: &str) -> Result<()> {
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "War Room membutuhkan terminal interaktif"
    );
    ensure!(mahistudio_protocol::valid_id(task), "ID tugas tidak valid");
    let vault = Vault::open(project)?;
    let mut room = Room::default();
    room.load(vault.recent(task, 128)?);
    let mut terminal = ratatui::try_init().inspect_err(|_| ratatui::restore())?;
    let result = (|| -> Result<()> {
        let mut refresh = Instant::now() + POLL;
        let mut dirty = true;
        loop {
            if Instant::now() >= refresh {
                let newest = vault.recent(task, 1)?;
                if newest.first().map(|e| e.id) != room.events.first().map(|e| e.id) {
                    room.load(vault.recent(task, 128)?);
                    dirty = true;
                }
                refresh = Instant::now() + POLL;
            }
            if dirty {
                terminal.draw(|frame| room.draw(frame, task))?;
                dirty = false;
            }
            if event::poll(refresh.saturating_duration_since(Instant::now()))? {
                match event::read()? {
                    event::Event::Resize(..) => dirty = true,
                    event::Event::Key(key) if key.kind != KeyEventKind::Release => {
                        if (key.modifiers.contains(KeyModifiers::CONTROL)
                            && key.code == KeyCode::Char('c'))
                            || !room.key(key.code)
                        {
                            return Ok(());
                        }
                        dirty = true;
                    }
                    _ => (),
                }
            }
        }
    })();
    let restored = ratatui::try_restore();
    result?;
    Ok(restored?)
}

#[derive(Default, Clone, Copy)]
enum Filter {
    #[default]
    All,
    Changes,
    Checks,
    Review,
}

impl Filter {
    fn next(self) -> Self {
        match self {
            Self::All => Self::Changes,
            Self::Changes => Self::Checks,
            Self::Checks => Self::Review,
            Self::Review => Self::All,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => "Semua",
            Self::Changes => "Perubahan",
            Self::Checks => "Verifikasi",
            Self::Review => "Ulasan",
        }
    }

    fn accepts(self, kind: &str) -> bool {
        match self {
            Self::All => true,
            Self::Changes => matches!(kind, "patch" | "counter" | "diff"),
            Self::Checks => kind == "fact",
            Self::Review => matches!(kind, "critique" | "ack" | "decision" | "counter"),
        }
    }
}

#[derive(Default)]
struct Room {
    events: Vec<Event>,
    budget: Option<Budget>,
    filter: Filter,
    pinned: Option<i64>,
    scroll: u16,
    agent: usize,
}

impl Room {
    fn load(&mut self, events: Vec<Event>) {
        self.budget = events
            .iter()
            .filter(|e| e.kind == "usage")
            .find_map(|e| serde_json::from_str(&e.body).ok());
        self.events = events;
        if !self.events.iter().any(|e| Some(e.id) == self.pinned) {
            self.follow();
        }
    }

    fn follow(&mut self) {
        self.pinned = None;
        self.scroll = 0;
    }

    fn visible(&self) -> impl Iterator<Item = &Event> {
        self.events.iter().filter(|e| self.filter.accepts(&e.kind))
    }

    fn index(&self) -> usize {
        self.visible()
            .position(|e| Some(e.id) == self.pinned)
            .unwrap_or(0)
    }

    fn key(&mut self, key: KeyCode) -> bool {
        use KeyCode::*;
        match key {
            Char('q') | Esc => return false,
            Tab => {
                self.filter = self.filter.next();
                self.follow();
            }
            Home => self.follow(),
            Down | Up | Char('j' | 'k') => {
                let index = self.index();
                let next = if matches!(key, Down | Char('j')) {
                    (index + 1).min(self.visible().count().saturating_sub(1))
                } else {
                    index.saturating_sub(1)
                };
                let id = self.visible().nth(next).map(|e| e.id);
                self.pinned = if next == 0 { None } else { id };
                self.scroll = 0;
            }
            PageDown | PageUp => {
                let id = self.visible().nth(self.index()).map(|e| e.id);
                self.pinned = id;
                self.scroll = if key == PageDown {
                    self.scroll.saturating_add(5)
                } else {
                    self.scroll.saturating_sub(5)
                };
            }
            Right | Left => {
                let count = self.budget.as_ref().map_or(1, |b| b.agents.len().max(1));
                self.agent = (self.agent + if key == Right { 1 } else { count - 1 }) % count;
            }
            _ => (),
        }
        true
    }

    fn draw(&mut self, frame: &mut Frame, task: &str) {
        let area = frame.area();
        frame.render_widget(Block::new().bg(NAVY).fg(INK), area);
        let [top, stats, body, help] =
            Layout::vertical([Length(1), Length(2), Min(1), Length(1)]).areas(area);
        let status = if self.pinned.is_some() {
            "DISEMATKAN"
        } else {
            "LANGSUNG"
        };
        let header = Line::from(vec![
            " ◆ MahiStudio ".bg(BLUE).white().bold(),
            "  War Room  ".fg(CYAN).bold(),
            format!("{task}   ").fg(INK),
            status.fg(YELLOW),
        ]);
        frame.render_widget(header.bg(PANEL), top);
        frame.render_widget(Paragraph::new(self.stats()), stats);
        let [log, detail] = if area.width >= 84 {
            Layout::horizontal([Length(32), Min(1)]).areas(body)
        } else {
            Layout::vertical([Length((body.height / 3).clamp(3, 7)), Min(1)]).areas(body)
        };

        let index = self.index();
        let events: Vec<_> = self.visible().collect();
        let entries = events.iter().map(|e| {
            let color = match e.kind.as_str() {
                "patch" | "counter" => CYAN,
                "ack" | "decision" => GREEN,
                "critique" => RED,
                "usage" | "checkpoint" => MUTED,
                _ => INK,
            };
            ListItem::new(Line::from(vec![
                format!("{:<10} ", safe(&e.kind)).fg(color),
                safe(&e.agent).fg(INK),
            ]))
        });
        let list = List::new(entries)
            .block(panel(format!("{} · {}", self.filter.label(), events.len())))
            .highlight_symbol("▸ ")
            .highlight_style(Style::new().bg(BLUE).bold());
        let mut state = ListState::default().with_selected(Some(index));
        frame.render_stateful_widget(list, log, &mut state);
        let (title, text) = match events.get(index) {
            Some(e) => (
                format!("{} · {} #{}", safe(&e.agent), safe(&e.kind), e.id),
                describe(e),
            ),
            None if self.events.is_empty() => {
                ("Aktivitas".into(), "Menunggu aktivitas tugas ini…".into())
            }
            None => (
                "Aktivitas".into(),
                "Belum ada aktivitas pada filter ini.".into(),
            ),
        };
        self.scroll = render_detail(frame, detail, title, &text, self.scroll);
        let keys = if area.width >= 84 {
            " ↑↓ Pilih   Tab Filter   PgUp/PgDn Gulir   ←→ Agen   Home Ikuti   q/Esc Keluar"
        } else {
            " ↑↓ Pilih  Tab Filter  PgUp/Dn Gulir  q Keluar"
        };
        frame.render_widget(Line::raw(keys).fg(MUTED).bg(PANEL), help);
    }

    fn stats(&self) -> Vec<Line<'static>> {
        let Some(budget) = &self.budget else {
            return vec![Line::raw(" Menunggu catatan penggunaan token…").fg(MUTED)];
        };
        let spent = budget.spent();
        let accent = if spent >= budget.limit { RED } else { YELLOW };
        let mut lines = vec![Line::from(vec![
            " Token  ".fg(MUTED),
            format!("{spent} / {}  ", budget.limit).fg(accent).bold(),
            format!("Sisa {}", budget.limit.saturating_sub(spent)).fg(MUTED),
        ])];
        if let Some((name, usage)) = budget
            .agents
            .iter()
            .nth(self.agent % budget.agents.len().max(1))
        {
            let actual = usage.reported.map_or("—".to_owned(), |n| n.to_string());
            lines.push(Line::from(vec![
                format!(" ← {} →  ", safe(name)).fg(CYAN),
                format!(
                    "{} panggilan   {} dibebankan   {actual} dilaporkan",
                    usage.calls, usage.charged
                )
                .fg(INK),
            ]));
        }
        lines
    }
}

fn panel(title: String) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(Color::Rgb(60, 73, 119)))
        .title(format!(" {title} ").fg(CYAN).bold())
}

// Do not pass terminal control sequences from model output or build logs through to stdout.
fn safe(line: &str) -> String {
    line.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn describe(event: &Event) -> String {
    if event.kind == "fact"
        && let Ok(fact) = serde_json::from_str::<SystemFact>(&event.body)
    {
        let status = if fact.ok { "LULUS" } else { "GAGAL" };
        return format!("{status}  {}\n\n{}", fact.check, fact.detail);
    }
    if event.kind == "usage"
        && let Ok(budget) = serde_json::from_str::<Budget>(&event.body)
    {
        return budget
            .agents
            .into_iter()
            .map(|(name, u)| format!("{name}   {} token   {} panggilan", u.charged, u.calls))
            .collect::<Vec<_>>()
            .join("\n");
    }
    match serde_json::from_str::<Reply>(&event.body) {
        Ok(Reply::Patch { claim, diff } | Reply::Counter { claim, diff }) => {
            format!("{claim}\n\n{diff}")
        }
        Ok(Reply::Critique {
            file,
            line,
            issue,
            evidence,
        }) => format!("{file} · baris {line}\n\n{issue}\n\nBukti\n{evidence}"),
        Ok(Reply::Ack { evidence }) => format!("Bukti persetujuan\n\n{evidence}"),
        Err(_) => event.body.clone(),
    }
}

fn render_detail(frame: &mut Frame, area: Rect, title: String, text: &str, scroll: u16) -> u16 {
    let lines: Vec<_> = text
        .lines()
        .map(|raw| {
            let color = if raw.starts_with("@@") || raw.starts_with("diff --git") {
                CYAN
            } else if raw.starts_with('-') || raw.starts_with("GAGAL") {
                RED
            } else if raw.starts_with('+') || raw.starts_with("LULUS") {
                GREEN
            } else {
                INK
            };
            Line::from(Span::styled(safe(raw), Style::new().fg(color)))
        })
        .collect();
    let width = usize::from(area.width.saturating_sub(2).max(1));
    let rows: usize = lines
        .iter()
        .map(|line| line.width().div_ceil(width).max(1))
        .sum();
    let last = rows.saturating_sub(usize::from(area.height.saturating_sub(2)));
    let scroll = scroll.min(last.min(u16::MAX as usize) as u16);
    frame.render_widget(
        Paragraph::new(lines)
            .block(panel(title))
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        area,
    );
    scroll
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn event(id: i64, kind: &str, body: &str) -> Event {
        Event {
            id,
            task: "test".into(),
            agent: "coder".into(),
            kind: kind.into(),
            body: body.into(),
            created_at: 0,
        }
    }

    fn rendered(room: &mut Room, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| room.draw(frame, "test")).unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    #[test]
    fn renders_actual_protocol_and_filters_changes() {
        let mut room = Room::default();
        room.load(vec![
            event(3, "usage", r#"{"limit":400,"agents":{"coder":{"charged":90,"calls":2,"reported":80},"tester":{"charged":40,"calls":1,"reported":null}}}"#),
            event(2, "fact", r#"{"check":"cargo test","ok":false,"detail":"assertion failed"}"#),
            event(1, "patch", r#"{"op":"patch","claim":"perbaiki penjumlahan","diff":"--- a/lib.rs\n+++ b/lib.rs\n@@ -1 +1 @@\n-a - b\n+a + b"}"#),
        ]);
        let usage = rendered(&mut room, 100, 24);
        assert!(usage.contains("130 / 400"));
        assert!(usage.contains("80 dilaporkan"));
        room.key(KeyCode::Right);
        assert!(rendered(&mut room, 100, 24).contains("40 dibebankan"));
        room.key(KeyCode::Tab);
        let patch = rendered(&mut room, 72, 24);
        assert!(patch.contains("Perubahan"));
        assert!(patch.contains("+a + b"));
        assert!(!patch.contains("assertion failed"));
        room.key(KeyCode::Tab);
        assert!(rendered(&mut room, 100, 24).contains("GAGAL  cargo test"));
    }

    #[test]
    fn history_stays_pinned_across_refresh_until_home() {
        let mut room = Room::default();
        assert!(rendered(&mut room, 92, 20).contains("Menunggu aktivitas"));
        rendered(&mut room, 3, 2);
        room.load(vec![
            event(2, "decision", "second"),
            event(1, "memory", "first"),
        ]);
        room.key(KeyCode::Down);
        room.load(vec![
            event(3, "decision", "third"),
            event(2, "decision", "second"),
            event(1, "memory", "first"),
        ]);
        assert!(rendered(&mut room, 92, 20).contains("first"));
        room.key(KeyCode::Home);
        assert!(rendered(&mut room, 92, 20).contains("third"));
        assert!(!room.key(KeyCode::Esc));
        assert!(!room.key(KeyCode::Char('q')));
        assert_eq!(safe("A\x1b[0m\x07"), "A [0m ");
    }
}
