use super::*;
use crate::{
    chat::Action as Chat,
    settings::{Action as Pref, Tab},
    team::Action as Team,
};
use iced::widget::column;
use iced::{
    Rectangle, Vector,
    advanced::widget::{
        self, Id, Operation,
        operation::{Outcome, Scrollable},
    },
    widget::{mouse_area, opaque, pin, stack},
};
use mahistudio_adapters::conversation::{Model, model_id};
use mahistudio_harness::skills::SKILLS;
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Language,
    Intent,
    Permission,
    Primary,
    Partner,
    Skill,
    Provider,
    Assign,
    Discovered,
    Tool,
    Candidate,
}
use Kind::*;
impl Kind {
    fn id(self) -> &'static str {
        match self {
            Language => tr("Bahasa"),
            Primary => tr("Model utama"),
            Partner => tr("Anggota tim"),
            Intent => tr("Mode kerja"),
            Permission => tr("Izin agen"),
            Skill => tr("Skill"),
            Provider => tr("Provider"),
            Assign => tr("Model terhubung"),
            Discovered => tr("Model dari server"),
            Tool => tr("Tool MCP"),
            Candidate => tr("Pratinjau SKILL.md"),
        }
    }
    fn mark(self, label: Option<&str>) -> Mark {
        let name = label.unwrap_or_default();
        match self {
            Primary | Assign | Discovered if !name.is_empty() => glyph::model(name),
            Primary | Assign | Discovered => Mark::Agent,
            Language => Mark::Language,
            Partner => Mark::Pair,
            Intent => match name {
                "Plan" => Mark::Plan,
                "Edit" => Mark::Patch,
                "Otomatis" => Mark::Adaptive,
                _ => Mark::Route,
            },
            Permission => match name {
                "Request Review" => Mark::Request,
                "Auto" => Mark::Auto,
                "Turbo" => Mark::Turbo,
                _ => Mark::Permission,
            },
            Skill => glyph::skill(name),
            Candidate => Mark::Extension,
            Provider => Mark::Provider,
            Tool => Mark::Plug,
        }
    }
}
#[derive(Debug, Clone)]
pub enum Action {
    Open(Kind),
    Show(Kind, Rectangle),
    Filter(String),
    Move(bool),
    Accept,
    Choose(usize),
    Dismiss,
    Confirm,
    HideNote,
}
pub struct Dropdown {
    kind: Kind,
    anchor: Rectangle,
    query: String,
    rows: Vec<Entry>,
    cursor: usize,
}
pub struct Dialog {
    pub heading: String,
    pub body: String,
    pub label: &'static str,
    pub accept: Msg,
}
struct Entry {
    name: String,
    detail: String,
    active: bool,
    action: Msg,
}
fn list(app: &Studio, k: Kind) -> Vec<Entry> {
    let s = &app.settings;
    let p = &s.prefs;
    let d = &app.draft;
    let mut out = Vec::new();
    let mut add = |name: &str, detail: &str, active, action| {
        out.push(Entry {
            name: name.into(),
            detail: detail.into(),
            active,
            action,
        })
    };
    match k {
        Language => {
            for (i, &(code, name)) in i18n::LANGUAGES.iter().enumerate() {
                add(name, code, i == i18n::current(), Msg::Language(i));
            }
        }
        Intent => {
            for m in Mode::ALL {
                add(
                    m.label(),
                    match m {
                        Mode::Plan => tr("Susun rencana"),
                        Mode::Edit => tr("Usulkan kode"),
                        Mode::Automatic => tr("Sesuai tugas"),
                    },
                    p.mode == m,
                    Msg::Chat(Chat::Mode(m)),
                );
            }
        }
        Permission => {
            for m in Policy::ALL {
                add(
                    m.label(),
                    match m {
                        Policy::RequestReview => tr("Konfirmasi"),
                        Policy::Auto => tr("Bergiliran"),
                        Policy::Turbo => tr("Paralel"),
                    },
                    p.policy == m,
                    Msg::Chat(Chat::Policy(m)),
                );
            }
        }
        Partner | Primary | Assign => {
            if k == Partner {
                add(
                    tr("Hanya model utama"),
                    tr("Lepas semua"),
                    p.partners.is_empty(),
                    Msg::Chat(Chat::Partner(None)),
                );
            }
            if k == Primary {
                for (source, a) in &s.agents {
                    for (i, m) in a.models.iter().enumerate() {
                        add(
                            &m.name,
                            source.label(),
                            s.agent_model
                                .as_ref()
                                .is_some_and(|v| v.source == *source && v.id == m.id),
                            Msg::Settings(Pref::UseAgent(*source, i)),
                        );
                    }
                }
            }
            for model in &p.models {
                if k == Assign && p.account(model).is_some() {
                    continue;
                }
                let is = |selected: &Option<Model>| selected.as_ref() == Some(model);
                if k == Partner
                    && p.primary
                        .as_ref()
                        .is_some_and(|a| model_id(&a.id) == model_id(&model.id))
                {
                    continue;
                }
                let (on, msg) = match k {
                    Partner => (
                        p.partners.contains(model),
                        Msg::Chat(Chat::Partner(Some(model.clone()))),
                    ),
                    Primary => (
                        s.agent_model.is_none() && is(&p.primary),
                        Msg::Chat(Chat::Primary(model.clone())),
                    ),
                    _ => (false, Msg::Team(Team::Assign(model.clone()))),
                };
                let domain = model.endpoint.split('/').nth(2).unwrap_or_default();
                if let Some(a) = p.account(model) {
                    let name = a.names.get(&model.id).unwrap_or(&model.id);
                    add(
                        name,
                        &format!(
                            "{} · {}",
                            if a.service == Service::ChatGpt && model.id.contains("codex") {
                                "Codex"
                            } else {
                                a.service.label()
                            },
                            a.id.chars().take(5).collect::<String>()
                        ),
                        on,
                        msg,
                    );
                } else {
                    add(&model.id, domain, on, msg);
                }
            }
        }
        Skill => {
            for (name, _) in SKILLS {
                add(
                    tr(name),
                    "",
                    *name == p.skill,
                    Msg::Chat(Chat::Skill(name.to_string())),
                );
            }
            for skill in &p.custom {
                add(
                    &skill.name,
                    "GitHub",
                    skill.name == p.skill,
                    Msg::Chat(Chat::Skill(skill.name.clone())),
                );
            }
        }
        Provider => {
            for name in d.config.providers.keys() {
                add(
                    name,
                    "",
                    *name == d.config.agents[&d.selected].provider,
                    Msg::Team(Team::Provider(name.clone())),
                );
            }
        }
        Discovered => {
            for name in &d.models {
                add(
                    name,
                    "",
                    matches!(d.provider(),mahistudio_adapters::Provider::Openai{model,..}if model==name),
                    Msg::Team(Team::Model(name.clone())),
                );
            }
        }
        Tool => {
            if let Some(c) = &s.catalog {
                for name in &c.tools {
                    add(
                        name,
                        "",
                        s.tool.as_ref() == Some(name),
                        Msg::Settings(Pref::Tool(name.clone())),
                    );
                }
            }
        }
        Candidate => {
            if let Some(r) = &s.report {
                for name in &r.candidates {
                    add(
                        name.split("  ·  ").next().unwrap_or(name),
                        "",
                        false,
                        Msg::Settings(Pref::Preview(name.clone())),
                    );
                }
            }
        }
    }
    out
}
impl Dropdown {
    fn results(&self) -> impl Iterator<Item = (usize, &Entry)> {
        let query = self.query.trim().to_lowercase();
        let language = (self.kind == Language)
            .then(|| {
                i18n::LANGUAGES.iter().find(|(code, _)| {
                    code.eq_ignore_ascii_case(&query)
                        || code.split('-').next() == Some(query.as_str())
                })
            })
            .flatten();
        self.rows.iter().enumerate().filter(move |(_, r)| {
            if let Some((code, _)) = language {
                return r.detail == *code;
            }
            r.name.to_lowercase().contains(&query)
                || r.detail.to_lowercase().contains(&query)
                || (matches!(self.kind, Intent | Permission)
                    && tr(&r.name).to_lowercase().contains(&query))
        })
    }
}
#[test]
fn language_codes_take_priority_over_partial_names() {
    let mut menu = Dropdown {
        kind: Language,
        anchor: Rectangle::default(),
        query: String::new(),
        cursor: 0,
        rows: i18n::LANGUAGES
            .iter()
            .enumerate()
            .map(|(i, &(code, name))| Entry {
                name: name.into(),
                detail: code.into(),
                active: false,
                action: Msg::Language(i),
            })
            .collect(),
    };
    for (index, (code, _)) in i18n::LANGUAGES.iter().enumerate() {
        menu.query = format!(" {} ", code.to_uppercase());
        assert_eq!(menu.results().map(|(i, _)| i).collect::<Vec<_>>(), [index]);
    }
}
// Locate the trigger after layout, including nested scrolling translations.
struct Locate {
    id: Id,
    found: Option<Rectangle>,
    offset: Vector,
    next: Vector,
}
impl Operation<Rectangle> for Locate {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation<Rectangle>)) {
        let prev = self.offset;
        self.offset += std::mem::take(&mut self.next);
        if self.found.is_none() {
            visit(self);
        }
        self.offset = prev;
    }
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.id) {
            self.found = Some(bounds - self.offset);
        }
    }
    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: Rectangle,
        _: Rectangle,
        translation: Vector,
        _: &mut dyn Scrollable,
    ) {
        self.next = translation;
    }
    fn finish(&self) -> Outcome<Rectangle> {
        self.found.map(Outcome::Some).unwrap_or(Outcome::None)
    }
}
pub fn select<'a>(kind: Kind, value: Option<&str>) -> Element<'a, Msg> {
    let text = short(
        if matches!(kind, Intent | Permission) {
            tr(value.unwrap_or(kind.id()))
        } else {
            value.unwrap_or(kind.id())
        },
        match kind {
            Skill => 19,
            Primary | Partner => 21,
            Provider => 15,
            _ => 33,
        },
    );
    container(
        button(
            row![
                icon(kind.mark(value), 18, MUTED),
                container(
                    iced::widget::text(text)
                        .shaping(iced::widget::text::Shaping::Advanced)
                        .size(13)
                        .width(Fill)
                        .wrapping(iced::widget::text::Wrapping::None)
                )
                .clip(true)
                .width(Fill),
                icon(Mark::Down, 15, MUTED)
            ]
            .align_y(Center)
            .spacing(8),
        )
        .padding([if kind == Language { 6 } else { 9 }, 11])
        .width(Fill)
        .on_press(Msg::Menu(Action::Open(kind)))
        .style(move |_, s| {
            quiet(
                s,
                !matches!(kind, Skill | Primary | Partner | Intent | Permission),
            )
        }),
    )
    .id(kind.id())
    .width(Fill)
    .into()
}
impl Studio {
    pub fn dialog(
        &mut self,
        heading: impl Into<String>,
        body: impl Into<String>,
        label: &'static str,
        accept: Msg,
    ) {
        self.dialog = Some(Dialog {
            heading: heading.into(),
            body: body.into(),
            label,
            accept,
        });
    }
    pub fn menu_action(&mut self, action: Action) -> Result<Task<Msg>> {
        match action {
            Action::Open(k) => {
                return Ok(widget::operate(Locate {
                    id: k.id().into(),
                    found: None,
                    offset: Vector::ZERO,
                    next: Vector::ZERO,
                })
                .map(move |r| Msg::Menu(Action::Show(k, r))));
            }
            Action::Show(kind, anchor) => {
                self.menu = Some(Dropdown {
                    kind,
                    anchor,
                    query: String::new(),
                    rows: list(self, kind),
                    cursor: 0,
                });
                return Ok(iced::widget::operation::focus("filter"));
            }
            Action::Dismiss => {
                if self.menu.is_none()
                    && self.dialog.is_none()
                    && self.picker.is_none()
                    && self.page == Page::Chat
                    && self.chat.find.is_some()
                {
                    return self.chat_action(crate::chat::Action::Filter(None));
                }
                self.menu = None;
                self.dialog = None;
                self.picker = None;
                self.notify("", false);
            }
            Action::Confirm => {
                if let Some(dialog) = self.dialog.take() {
                    return self.handle(dialog.accept);
                }
            }
            Action::HideNote => self.notify("", false),
            other => {
                if let Some(m) = &mut self.menu {
                    match other {
                        Action::Filter(s) => {
                            m.query = s;
                            m.cursor = 0;
                        }
                        Action::Move(down) => {
                            let count = m.results().count();
                            m.cursor = if down {
                                (m.cursor + 1).min(count.saturating_sub(1))
                            } else {
                                m.cursor.saturating_sub(1)
                            };
                        }
                        Action::Choose(_) | Action::Accept => {
                            let index = if let Action::Choose(i) = other {
                                Some(i)
                            } else {
                                m.results().nth(m.cursor).map(|(i, _)| i)
                            };
                            if let Some(i) = index
                                && let Some(e) = m.rows.get(i)
                            {
                                let action = e.action.clone();
                                let multi = m.kind == Partner;
                                let mut menu = self.menu.take();
                                let task = self.handle(action)?;
                                if multi && let Some(m) = &mut menu {
                                    m.rows = list(self, Partner);
                                    self.menu = menu;
                                }
                                return Ok(task);
                            }
                            return Ok(Task::none());
                        }
                        _ => {}
                    }
                    return Ok(iced::widget::operation::scroll_to(
                        "options",
                        iced::widget::operation::AbsoluteOffset {
                            x: Some(0.),
                            y: Some(40. * m.cursor.saturating_sub(3) as f32),
                        },
                    ));
                }
            }
        }
        Ok(Task::none())
    }
}
fn sheet<'a>(content: impl Into<Element<'a, Msg>>, width: f32) -> container::Container<'a, Msg> {
    container(content).width(width).style(|_| {
        panel(iced::color!(0x202227), 14.).border(
            Border::default()
                .color(iced::color!(0x41444d))
                .width(1)
                .rounded(14),
        )
    })
}
fn backdrop<'a>(alpha: f32) -> Element<'a, Msg> {
    mouse_area(
        container(space())
            .width(Fill)
            .height(Fill)
            .style(move |_| panel(Color::BLACK.scale_alpha(alpha), 0.)),
    )
    .on_press(Msg::Menu(Action::Dismiss))
    .into()
}
fn popup<'a>(m: &'a Dropdown, size: iced::Size) -> Element<'a, Msg> {
    let model = matches!(m.kind, Primary | Partner | Assign);
    let w = m.anchor.width.clamp(if model { 397. } else { 318. }, 428.);
    let x = m.anchor.x.clamp(10., (size.width - w - 10.).max(10.));
    let below = size.height - m.anchor.y - m.anchor.height - 18.;
    let above = m.anchor.y - 18.;
    let mut rows = column![];
    let mut n = 0;
    for (pos, (i, e)) in m.results().enumerate() {
        let highlight = m.cursor == pos;
        let mut content = row![
            icon(
                if let Msg::Settings(Pref::UseAgent(a, _)) = e.action {
                    glyph::agent(a)
                } else if model && e.detail.starts_with("OpenRouter ·") {
                    Mark::OpenRouter
                } else if model && e.detail.starts_with("Codex ·") {
                    Mark::Codex
                } else if m.kind == Partner {
                    if i == 0 {
                        Mark::Agent
                    } else {
                        glyph::model(&e.name)
                    }
                } else {
                    m.kind.mark(Some(&e.name))
                },
                19,
                if e.active { WHITE } else { MUTED }
            ),
            container(
                text(short(
                    if matches!(m.kind, Intent | Permission) {
                        tr(&e.name)
                    } else {
                        &e.name
                    },
                    if model { 23 } else { 36 }
                ))
                .shaping(iced::widget::text::Shaping::Advanced)
                .size(13)
                .width(Fill)
                .wrapping(text::Wrapping::None)
            )
            .clip(true)
            .width(Fill)
        ]
        .align_y(Center)
        .spacing(9);
        if !e.detail.is_empty() {
            content = content.push(muted(short(&e.detail, 16)).size(11));
        }
        if e.active {
            content = content.push(icon(Mark::Tick, 16, AQUA));
        }
        rows = rows.push(
            button(content)
                .height(40)
                .width(Fill)
                .padding([11, 10])
                .on_press(Msg::Menu(Action::Choose(i)))
                .style(move |theme: &Theme, s| {
                    let mut style = quiet(s, false);
                    if highlight && s == button::Status::Active {
                        style.background = Some(theme.palette().primary.scale_alpha(0.22).into());
                    }
                    style
                }),
        );
        n += 1;
    }
    if n == 0 {
        rows = rows.push(container(muted(tr("Tidak ada pilihan yang cocok."))).padding(10));
    }
    let extra = if model { 47. } else { 0. };
    let list_h = ((n.max(1) * 40) as f32)
        .min(240.)
        .min((above.max(below) - extra - 78.).max(72.));
    let height = 76. + list_h + extra;
    let y = if below >= height || below >= above {
        m.anchor.y + m.anchor.height + 5.
    } else {
        (m.anchor.y - height - 5.).max(6.)
    };
    let mut content = column![
        row![
            icon(Mark::Search, 16, MUTED),
            text_input(m.kind.id(), &m.query)
                .id("filter")
                .size(14)
                .padding(8)
                .style(clear_input)
                .on_input(|s| Msg::Menu(Action::Filter(s)))
                .on_submit(Msg::Menu(Action::Accept)),
            mono(n.to_string())
        ]
        .align_y(Center)
        .spacing(4)
        .padding([0, 9]),
        divider(),
        scrollable(rows.padding([0, 5]))
            .id("options")
            .height(list_h)
    ]
    .spacing(7);
    if m.kind == Partner {
        let n = m.rows.iter().skip(1).filter(|e| e.active).count() + 1;
        content = content.push(divider()).push(
            row![
                link(
                    Mark::Connect,
                    tr("Hubungkan model"),
                    Msg::Settings(Pref::Tab(Tab::Models))
                ),
                space().width(Fill),
                muted(format!("{n} model")).size(12),
                link(Mark::Tick, tr("Selesai"), Msg::Menu(Action::Dismiss))
            ]
            .spacing(4)
            .align_y(Center),
        );
    } else if model {
        content = content.push(divider()).push(
            link(
                Mark::Connect,
                tr("Hubungkan model"),
                Msg::Settings(Pref::Tab(Tab::Models)),
            )
            .width(Fill),
        );
    }
    stack![
        backdrop(0.11),
        pin(opaque(sheet(content, w).padding(8))).x(x).y(y)
    ]
    .into()
}
pub fn layers<'a>(app: &'a Studio, body: Element<'a, Msg>) -> Element<'a, Msg> {
    let mut out = stack![body].width(Fill).height(Fill);
    if let Some(p) = &app.picker {
        out = out
            .push(backdrop(0.62))
            .push(container(opaque(sheet(picker::panel_body(p), 624.).padding(20))).center(Fill));
    } else if let Some(d) = &app.dialog {
        let content = column![
            row![
                icon(
                    match &d.accept {
                        Msg::Settings(Pref::LoginAgent(a) | Pref::DetachAgent(a)) =>
                            glyph::agent(*a),
                        Msg::Settings(Pref::Antigravity) => Mark::Antigravity,
                        Msg::Settings(Pref::SignIn(service, _)) => glyph::service(*service),
                        Msg::Chat(Chat::Dispatch(_)) => Mark::Request,
                        Msg::Team(Team::FromChat) => Mark::Pair,
                        Msg::Update(_) => Mark::Download,
                        Msg::Approve => Mark::Confirm,
                        Msg::UndoConfirm => Mark::Restore,
                        _ => Mark::Alert,
                    },
                    24,
                    GOLD
                ),
                title(&d.heading, 19).width(Fill),
                icon_btn(Mark::Close, Msg::Menu(Action::Dismiss))
            ]
            .align_y(Center)
            .spacing(10),
            container(scrollable(muted(&d.body).line_height(1.4).width(Fill))).max_height(328),
            row![
                space().width(Fill),
                btn(tr("Batal"), Some(Msg::Menu(Action::Dismiss)), false)
                    .width(96)
                    .padding([10, 12]),
                btn(tr(d.label), Some(Msg::Menu(Action::Confirm)), true)
                    .width(222)
                    .padding([10, 12])
            ]
            .spacing(9)
        ]
        .spacing(18);
        out = out
            .push(backdrop(0.62))
            .push(container(opaque(sheet(content, 518.).padding(22))).center(Fill));
    } else if let Some(m) = &app.menu {
        out = out.push(popup(m, app.size));
    } else if !app.note.is_empty() {
        let (mark, tint, heading) = if app.problem {
            (Mark::Alert, CORAL, tr("Perlu perhatian"))
        } else if app.busy {
            (Mark::Clock, GOLD, tr("Sedang berjalan"))
        } else {
            (Mark::Success, AQUA, "MahiStudio")
        };
        let mut r = row![
            icon(mark, 19, tint),
            column![
                label(heading).color(tint),
                scrollable(text(clip(&app.note, 1536)).size(13).color(WHITE)).height(
                    if app.note.len() < 50 {
                        22
                    } else if app.note.len() < 130 {
                        53
                    } else {
                        96
                    }
                )
            ]
            .spacing(5)
            .width(Fill)
        ]
        .spacing(10);
        if app.chat.progress.is_some() {
            r = r.push(link(Mark::Stop, tr("Hentikan"), Msg::Chat(Chat::Stop)));
        } else if !app.busy {
            r = r.push(icon_btn(Mark::Close, Msg::Menu(Action::HideNote)));
        }
        out = out.push(
            container(opaque(sheet(r, 382.).padding(14)))
                .align_right(Fill)
                .align_top(Fill)
                .padding(18),
        );
    }
    out.into()
}
