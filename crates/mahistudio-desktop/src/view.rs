use super::*;
use crate::i18n::tr;
mod builder;
mod controls;
pub(crate) mod frame;
mod glyph;
mod history;
mod jobs;
pub(crate) mod menu;
pub(crate) mod picker;
mod preferences;
mod talk;
use builder::crew;
use controls::*;
pub(crate) use glyph::set_models;
use glyph::{Mark, icon};
use history::history;
use iced::{
    Alignment::Center,
    Border, Color, Font,
    Length::{Fill, FillPortion},
    font, gradient,
    widget::{button, column, container, image, row, space, text, text_editor, text_input},
};
use mahistudio_harness::clip;
use mahistudio_protocol::Reply;
use menu::{Kind, select};

const INK: Color = iced::color!(0x151619);
const NAV: Color = iced::color!(0x101113);
const PANEL: Color = iced::color!(0x202226);
const STROKE: Color = iced::color!(0x35373e);
const WHITE: Color = iced::color!(0xf5f7ff);
const MUTED: Color = iced::color!(0xa3a6af);
const AQUA: Color = iced::color!(0x83d6b1);
const GOLD: Color = iced::color!(0xeaba77);
const CORAL: Color = iced::color!(0xf49a97);

const BOLD: Font = Font {
    weight: font::Weight::Bold,
    ..Font::DEFAULT
};

pub(super) fn theme(accent: Color) -> Theme {
    Theme::custom(
        "MahiStudio",
        iced::theme::Palette {
            background: INK,
            text: WHITE,
            primary: accent,
            success: AQUA,
            warning: GOLD,
            danger: CORAL,
        },
    )
}
fn panel(bg: Color, r: f32) -> container::Style {
    container::Style::default()
        .background(bg)
        .border(Border::default().rounded(r))
}
fn btn<'a>(
    label: impl Into<String>,
    action: Option<Msg>,
    primary: bool,
) -> button::Button<'a, Msg> {
    button(text(label.into()).size(14).font(BOLD).center().width(Fill))
        .on_press_maybe(action)
        .padding([12, 16])
        .style(move |theme: &Theme, state| {
            let color = match state {
                button::Status::Disabled => PANEL,
                button::Status::Hovered => {
                    if primary {
                        theme.extended_palette().primary.strong.color
                    } else {
                        STROKE
                    }
                }
                _ => {
                    if primary {
                        theme.palette().primary
                    } else {
                        iced::color!(0x2a2c32)
                    }
                }
            };
            button::Style {
                background: Some(color.into()),
                text_color: if state == button::Status::Disabled {
                    MUTED
                } else {
                    WHITE
                },
                border: Border::default().rounded(9),
                ..Default::default()
            }
        })
}
fn field<'a>(label: &str, value: &'a str, id: Field) -> text_input::TextInput<'a, Msg> {
    text_input(label, value)
        .on_input(move |s| Msg::Edit(id, s))
        .size(15)
        .padding(13)
        .style(input_style)
}
fn input_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: PANEL.into(),
        border: Border::default().rounded(9).width(1).color(match status {
            text_input::Status::Focused { .. } => theme.palette().primary,
            _ => STROKE,
        }),
        icon: MUTED,
        placeholder: iced::color!(0x8f929c),
        value: WHITE,
        selection: theme.palette().primary,
    }
}
fn title<'a>(s: impl Into<String>, size: u32) -> iced::widget::Text<'a> {
    text(s.into()).size(size).font(BOLD).color(WHITE)
}
fn muted<'a>(s: impl Into<String>) -> iced::widget::Text<'a> {
    text(s.into()).size(14).color(MUTED)
}
fn label<'a>(s: impl Into<String>) -> iced::widget::Text<'a> {
    text(s.into())
        .size(13)
        .font(BOLD)
        .color(iced::color!(0xd4d6db))
}
fn mono<'a>(s: impl Into<String>) -> iced::widget::Text<'a> {
    text(s.into()).size(12).font(Font::MONOSPACE).color(MUTED)
}
fn dot<'a>(c: Color) -> Element<'a, Msg> {
    container(space())
        .width(8)
        .height(8)
        .style(move |_| panel(c, 4.))
        .into()
}
pub(super) fn render(app: &Studio) -> Element<'_, Msg> {
    glyph::set_accent(app.accent());
    let page = if app.page == Page::Welcome {
        welcome(app)
    } else {
        workbench(app)
    };
    let layers: Element<'_, Msg> = if let Some(bg) = &app.background_image {
        iced::widget::stack![
            image(bg.clone())
                .content_fit(iced::ContentFit::Cover)
                .width(Fill)
                .height(Fill),
            container(space())
                .width(Fill)
                .height(Fill)
                .style(|_| panel(INK.scale_alpha(0.67), 0.)),
            page
        ]
        .into()
    } else {
        page
    };
    menu::layers(
        app,
        frame::draw(
            app,
            container(layers)
                .width(Fill)
                .height(Fill)
                .style(|_| panel(INK, 0.))
                .into(),
        ),
    )
}
fn welcome(app: &Studio) -> Element<'_, Msg> {
    let brand = column![
        space().height(Fill),
        container(image(app.hero.clone()).width(306).height(306)).center_x(Fill),
        space().height(Fill),
        row![
            dot(AQUA),
            mono("LOCAL STUDIO").color(WHITE),
            space().width(Fill),
            mono(format!("v{}", env!("CARGO_PKG_VERSION")))
        ]
        .align_y(Center)
        .spacing(10),
    ]
    .padding(36)
    .height(Fill)
    .width(Fill);
    let art = container(brand).width(FillPortion(46)).style(|_| {
        let g = gradient::Linear::new(2.95)
            .add_stop(0., iced::color!(0x12152E))
            .add_stop(0.52, iced::color!(0x242B68))
            .add_stop(1., iced::color!(0x141837));
        container::Style::default().background(g)
    });
    let form = column![
        row![mono(tr("RUANG KERJA")).color(AQUA),space().width(Fill),container(select(Kind::Language,Some(i18n::name()))).width(196)].align_y(Center),
        title(tr("Pilih ruang"), 34),
        muted(tr("Setiap folder menyimpan daftar chat dan konfigurasi sendiri.")),
        btn(tr("Chat umum · tanpa folder"),Some(Msg::Global),true).width(Fill),
        space().height(12),
        label(tr("Folder proyek")),
        field(tr("Lokasi folder"), &app.location, Field::Project).on_submit(Msg::Open(false)),
        btn(
            if app.location.trim().is_empty() {
                tr("Pilih folder proyek")
            } else {
                tr("Buka proyek")
            },
            Some(if app.location.trim().is_empty() {
                Msg::Browse(false)
            } else {
                Msg::Open(false)
            }),
            true
        )
        .width(Fill),
        row![btn(tr("Buat proyek contoh"), Some(Msg::Browse(true)), false).width(Fill)].spacing(10),
        muted(tr("Folder Git dengan commit membuka War Room. Proyek contoh membuat MahiLab berisi kode Rust."))
            .size(13),

    ]
    .spacing(13)
    .max_width(420);
    let right = column![
        space().height(Fill),
        container(form).center_x(Fill),
        space().height(Fill),
        row![
            mono("RENDERER"),
            space().width(Fill),
            mono(tr(&app.renderer)).color(WHITE)
        ]
        .align_y(Center)
    ]
    .padding(36)
    .width(FillPortion(54))
    .height(Fill);
    row![art, right].into()
}

fn workbench(app: &Studio) -> Element<'_, Msg> {
    let left: Element<'_, Msg> = if app.collapsed {
        space().width(0).into()
    } else {
        talk::sidebar(app)
    };
    if app.page == Page::Chat {
        return row![left, talk::chat(app)].into();
    }
    let (heading, content) = match app.page {
        Page::Settings => (tr("Setelan"), preferences::settings(app)),
        Page::Room => ("War Room", room(app)),
        Page::Changes => (tr("Perubahan"), changes(app)),
        Page::Crew => (tr("Tim & model"), crew(app)),
        Page::History => (tr("Riwayat tugas"), history(app)),
        Page::Jobs => (tr("Antrean lokal"), jobs::jobs(app)),
        _ => unreachable!(),
    };
    let status = row![
        dot(if app.busy { GOLD } else { AQUA }),
        muted(if app.busy {
            tr("Berjalan")
        } else if app.settings.prefs.internet {
            tr("API HTTPS aktif")
        } else {
            tr("Mode lokal")
        })
    ]
    .align_y(Center)
    .spacing(9);
    let mut top = row![
        icon_btn(Mark::Panel, Msg::ToggleSidebar),
        title(heading, 22),
        space().width(Fill),
        status
    ]
    .align_y(Center)
    .spacing(18);
    if app.page == Page::Room && !app.events.is_empty() {
        top = top.push(
            btn(
                tr("+ Tugas baru"),
                (!app.busy && app.vault.is_some()).then_some(Msg::NewTask),
                false,
            )
            .width(142),
        );
    }
    let body = column![top, content]
        .spacing(18)
        .padding(26)
        .width(Fill)
        .height(Fill);
    row![left, body].into()
}

fn room(app: &Studio) -> Element<'_, Msg> {
    let controls = column![
        row![
            select(Kind::Intent, Some(app.settings.prefs.mode.label())),
            select(Kind::Permission, Some(app.settings.prefs.policy.label()))
        ]
        .spacing(6),
        label(tr("ID tugas")),
        field("tugas-1", &app.task, Field::Task),
        label(tr("Tujuan")),
        field(
            tr("Jelaskan perubahan yang kamu inginkan"),
            &app.goal,
            Field::Goal
        ),
        row![
            column![
                label(tr("Berkas sumber")),
                field("src/lib.rs", &app.file, Field::File)
            ]
            .spacing(9)
            .width(Fill),
            column![label(tr("Baris")), field("1", &app.line, Field::Line)]
                .spacing(9)
                .width(72)
        ]
        .spacing(12),
        space().height(2),
        row![
            btn(
                tr("Jalankan tim"),
                (!app.busy && app.vault.is_some() && !app.pending()).then_some(Msg::Run),
                true
            )
            .width(Fill)
            .padding([12, 5]),
            btn(
                tr("Antrekan"),
                (!app.busy && app.vault.is_some() && !app.pending()).then_some(Msg::Queue),
                false
            )
            .width(Fill)
            .padding([12, 5]),
            btn(tr("Periksa kode"), (!app.busy).then_some(Msg::Check), false)
                .width(Fill)
                .padding([12, 5])
        ]
        .spacing(10),
        space().height(5),
        title(tr("Aktivitas"), 18),
    ]
    .spacing(11);
    let mut events = column![controls].spacing(16);
    if app.pending() {
        events = events
            .push(btn(tr("Tinjau perubahan"), Some(Msg::Page(Page::Changes)), true).width(194));
    }
    if app.events.is_empty() {
        events = events.push(muted(tr(
            "Percakapan agen, hasil tes, dan putusan akan tampil di sini.",
        )));
    }
    for e in app.events.iter().filter(|e| {
        !matches!(
            e.kind.as_str(),
            "usage" | "checkpoint" | "approval" | "memory" | "target"
        )
    }) {
        let (description, color) = event_text(e);
        events = events.push(
            column![
                row![
                    text(&e.agent).size(14).font(BOLD).color(color),
                    mono(&e.kind)
                ]
                .align_y(Center)
                .spacing(10),
                muted(description)
            ]
            .spacing(4),
        );
    }
    let mut agents = column![title(tr("Tim aktif"), 17)].spacing(14);
    if app.draft.dirty {
        agents = agents.push(
            muted(tr(
                "Ada edit yang belum disimpan. Tugas memakai tim aktif di bawah ini.",
            ))
            .color(GOLD),
        );
    }
    let budget = app.budget();
    for (name, a) in &app.crew.agents {
        let source = match &app.crew.providers[&a.provider] {
            Provider::Openai { model, .. } => model,
            Provider::Cli { program, .. } => program,
        };
        let color = match a.role {
            Role::Implementer => AQUA,
            Role::Reviewer => GOLD,
            Role::Arbiter => WHITE,
        };
        let cost = budget
            .as_ref()
            .and_then(|b| b.agents.get(name))
            .map(|u| u.charged)
            .unwrap_or_default();
        agents = agents.push(
            column![
                row![icon(glyph::role(a.role), 19, color), title(name, 15)]
                    .align_y(Center)
                    .spacing(9),
                muted(format!("{:?}", a.role)),
                mono(source),
                mono(format!("{cost} token"))
            ]
            .spacing(5),
        );
    }
    let used = budget.as_ref().map_or(0, Budget::spent);
    let limit = budget.as_ref().map_or(app.crew.limits.tokens, |b| b.limit);
    let agents = agents
        .push(space().height(4))
        .push(label(tr("Anggaran tugas")))
        .push(mono(format!("{used} / {limit} token")))
        .push(
            iced::widget::progress_bar(0.0..=limit as f32, used as f32)
                .girth(5)
                .style(|theme: &Theme| iced::widget::progress_bar::Style {
                    background: STROKE.into(),
                    bar: theme.palette().primary.into(),
                    border: Border::default().rounded(3),
                }),
        )
        .push(muted(format!("Maks. {} ronde", app.crew.limits.rounds)))
        .push(
            btn(
                tr("Atur tim"),
                (!app.busy).then_some(Msg::Page(Page::Crew)),
                false,
            )
            .width(Fill),
        );
    row![
        scrollable(events.padding([0, 12])).width(Fill).height(Fill),
        container(scrollable(agents).height(Fill))
            .width(238)
            .padding(20)
            .style(|_| panel(NAV, 14.))
    ]
    .spacing(20)
    .height(Fill)
    .into()
}

fn event_text(e: &Event) -> (String, Color) {
    if e.kind == "manual"
        && let Ok(facts) = serde_json::from_str::<Vec<SystemFact>>(&e.body)
    {
        let passed = facts.iter().all(|f| f.ok);
        return (
            facts
                .iter()
                .map(|f| format!("{} {}", f.check, if f.ok { "lulus" } else { "gagal" }))
                .collect::<Vec<_>>()
                .join("   /   "),
            if passed { AQUA } else { CORAL },
        );
    }
    if e.kind == "manual" {
        return (e.body.clone(), CORAL);
    }
    if e.kind == "decision" {
        return if e.body == "awaiting_approval" {
            (tr("Menunggu persetujuanmu").into(), GOLD)
        } else {
            (tr("Perlu tinjauan manual").into(), GOLD)
        };
    }
    if e.kind == "fact"
        && let Ok(f) = serde_json::from_str::<SystemFact>(&e.body)
    {
        return (
            format!(
                "{} · {}  {}",
                f.check,
                if f.ok { "lulus" } else { "gagal" },
                f.detail
            ),
            if f.ok { AQUA } else { CORAL },
        );
    }
    if let Ok(reply) = serde_json::from_str::<Reply>(&e.body) {
        return match reply {
            Reply::Patch { claim, .. } | Reply::Counter { claim, .. } => (claim, WHITE),
            Reply::Critique {
                file,
                line,
                issue,
                evidence,
            } => (format!("{file}:{line}  {issue}  {evidence}"), GOLD),
            Reply::Ack { evidence } => (evidence, AQUA),
        };
    }
    (
        clip(&e.body, 1024).to_owned(),
        if e.kind == "error" { CORAL } else { WHITE },
    )
}

fn changes(app: &Studio) -> Element<'_, Msg> {
    let mut list = column![
        row![
            mono(format!("{}  /  {}", app.task, app.coder())),
            space().width(Fill),
            btn(tr("Muat ulang"), (!app.busy).then_some(Msg::Reload), false).width(130)
        ]
        .align_y(Center)
    ]
    .spacing(15);
    if app.diff.is_empty() {
        list = list.push(muted(tr("Belum ada perubahan di worktree agen ini.")));
    } else {
        list = list.push(diff_view(&app.diff));
        for e in app
            .events
            .iter()
            .take_while(|e| !matches!(e.kind.as_str(), "start" | "patch" | "candidate"))
            .filter(|e| matches!(e.kind.as_str(), "ack" | "critique"))
        {
            list = list.push(
                container(
                    column![
                        text(format!("Tinjauan · {}", e.agent))
                            .size(14)
                            .color(AQUA)
                            .font(BOLD),
                        muted(event_text(e).0)
                    ]
                    .spacing(8),
                )
                .padding(16)
                .width(Fill)
                .style(|_| panel(NAV, 10.)),
            );
        }
        if app.pending() {
            list = list.push(
                btn(
                    tr("Setujui commit di branch agen"),
                    (!app.busy).then_some(Msg::Approve),
                    true,
                )
                .width(285),
            );
        }
    }
    list = list.push(title("Checkpoint", 18));
    {
        for e in app.events.iter().filter(|e| e.kind == "checkpoint") {
            list = list.push(
                row![
                    label(&e.agent),
                    mono(clip(&e.body, 12)),
                    space().width(Fill),
                    btn(
                        tr("Pulihkan"),
                        (!app.busy).then_some(Msg::Restore(e.agent.clone(), e.body.clone())),
                        false
                    )
                    .width(118)
                ]
                .spacing(16)
                .align_y(Center),
            );
        }
    }
    scrollable(list.padding([0, 10])).height(Fill).into()
}

fn diff_view(diff: &str) -> Element<'_, Msg> {
    let mut list = column![
        row![
            label(tr("Sebelum")).width(Fill),
            label(tr("Sesudah")).width(Fill)
        ]
        .spacing(10)
    ]
    .spacing(10);
    let mut lines = column![].spacing(1);
    for (old, new, kind) in split_diff(diff) {
        if kind == '@' {
            lines = lines.push(mono(old).color(AQUA));
            continue;
        }
        let cell = |s: String, sign: char| {
            let (fg, bg) = if kind == ' ' || s.is_empty() {
                (WHITE, NAV)
            } else if sign == '-' {
                (CORAL, iced::color!(0x392331))
            } else {
                (AQUA, iced::color!(0x123338))
            };
            container(mono(s).color(fg))
                .width(Fill)
                .padding(5)
                .style(move |_| panel(bg, 2.))
        };
        lines = lines.push(row![cell(old, '-'), cell(new, '+')].spacing(8));
    }
    list = list.push(lines);
    list.into()
}

fn split_diff(diff: &str) -> Vec<(String, String, char)> {
    let mut lines = Vec::new();
    let mut iter = diff.lines().peekable();
    let mut in_hunk = false;
    while let Some(l) = iter.next() {
        if l.starts_with("diff --git ") {
            in_hunk = false;
            lines.push((l.to_owned(), String::new(), '@'));
            continue;
        }
        if l.starts_with("@@ ") {
            in_hunk = true;
            lines.push((l.to_owned(), String::new(), '@'));
            continue;
        }
        if !in_hunk {
            continue;
        }
        if l.starts_with('-') || l.starts_with('+') {
            let mut old = vec![];
            let mut new = vec![];
            if l.starts_with('-') {
                old.push(l)
            } else {
                new.push(l)
            }
            if new.is_empty() {
                while let Some(s) = iter.next_if(|s| s.starts_with('-')) {
                    old.push(s);
                }
            }
            while let Some(s) = iter.next_if(|s| s.starts_with('+')) {
                new.push(s);
            }
            for i in 0..old.len().max(new.len()) {
                lines.push((
                    old.get(i).unwrap_or(&"").to_string(),
                    new.get(i).unwrap_or(&"").to_string(),
                    '+',
                ))
            }
        } else {
            lines.push((l.to_string(), l.to_string(), ' '));
        }
    }
    lines
}
#[test]
fn diff_preserves_insertions_and_pairs_changes() {
    let result = split_diff("@@ -1 +1,2 @@\n-1\n+2\n+3\n");
    assert_eq!(result[1].0, "-1");
    assert_eq!(result[1].1, "+2");
    assert_eq!(result[2].1, "+3");
}
