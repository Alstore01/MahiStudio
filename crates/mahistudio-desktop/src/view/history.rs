use super::*;
use crate::archive::{Action as A, PAGE};
use iced::widget::column;

fn act(a: A) -> Msg {
    Msg::Archive(a)
}
fn summary(e: &Event) -> String {
    match e.kind.as_str() {
        "candidate" => format!("Patch yang diperiksa  ·  {} baris", e.body.lines().count()),
        "usage" => serde_json::from_str::<Budget>(&e.body)
            .map(|b| format!("{} / {} token", b.spent(), b.limit))
            .unwrap_or_default(),
        "instruction" => tr("Instruksi untuk model").into(),
        "context" => tr("Konteks yang dikirim ke model").into(),
        "response" => tr("Jawaban asli model").into(),
        "manual" => tr("Pemeriksaan kode manual").into(),
        _ => event_text(e).0,
    }
}
pub(super) fn history(app: &Studio) -> Element<'_, Msg> {
    let a = &app.archive;
    let session = a.active();
    let (query, page, more) = if session.is_some() {
        (&a.filter, a.event_page, a.events.len() > PAGE)
    } else {
        (&a.query, a.session_page, a.sessions.len() > PAGE)
    };
    let search = row![
        text_input(
            if session.is_some() {
                tr("Cari pesan, agen, hasil tes, atau kode")
            } else {
                tr("Cari di seluruh riwayat proyek")
            },
            query
        )
        .style(input_style)
        .on_input(|s| act(A::Query(s)))
        .on_submit(act(A::Search(0)))
        .size(15)
        .padding(11),
        btn(tr("Cari"), Some(act(A::Search(0))), true).width(94),
        btn("Reset", Some(act(A::Reset)), false).width(92)
    ]
    .spacing(10)
    .align_y(Center);
    let mut result = column![].spacing(10);
    let mut body = column![].spacing(12);
    if let Some(session) = session {
        body = body
            .push(
                row![
                    btn(tr("Semua sesi"), Some(act(A::Back)), false).width(136),
                    title(&session.task, 17),
                    space().width(Fill),
                    btn(
                        tr("Salin ke tugas baru"),
                        session.target.is_some().then_some(act(A::Reuse)),
                        false
                    )
                    .width(188),
                ]
                .spacing(14)
                .align_y(Center),
            )
            .push(muted(format!(
                "{}   /   {} catatan   /   {}",
                session.time,
                session.count,
                clip(&session.goal, 120)
            )));
        let mut tabs = row![].spacing(8);
        for (key, name) in [
            ("all", tr("Semua")),
            ("patch", "Patch"),
            ("checks", tr("Hasil tes")),
            ("review", "Review"),
            ("messages", tr("Pesan AI")),
        ] {
            tabs = tabs.push(
                btn(
                    name,
                    Some(act(A::Group(key))),
                    a.group.unwrap_or("all") == key,
                )
                .width(Fill)
                .padding([8, 6]),
            );
        }
        body = body.push(tabs);
        for e in a.events.iter().take(PAGE) {
            let open = a.expanded == Some(e.id);
            let color = match e.kind.as_str() {
                "error" | "critique" | "invalid_patch" => CORAL,
                "candidate" | "patch" | "counter" | "decision" => GOLD,
                "ack" | "fact" | "accepted" => AQUA,
                _ => MUTED,
            };
            let head = row![
                mono(format!("#{}", e.id)),
                label(&e.agent),
                mono(&e.kind).color(color),
                space().width(Fill),
                mono(if open {
                    tr("Tutup  −")
                } else {
                    tr("Detail  +")
                })
            ]
            .align_y(Center)
            .spacing(12);
            let mut block =
                column![head, muted(clip(&summary(e).replace('\n', " "), 136))].spacing(7);
            if open {
                if e.kind == "candidate" {
                    block = block.push(diff_view(&e.body));
                }
                if e.kind != "candidate" {
                    let full = if matches!(
                        e.kind.as_str(),
                        "context" | "usage" | "fact" | "manual" | "limits"
                    ) {
                        serde_json::from_str::<serde_json::Value>(&e.body)
                            .and_then(|v| serde_json::to_string_pretty(&v))
                            .unwrap_or_else(|_| e.body.clone())
                    } else {
                        e.body.clone()
                    };
                    block = block.push(mono(full).color(WHITE));
                }
            }
            result = result.push(
                button(block)
                    .on_press(act(A::Toggle(e.id)))
                    .padding(14)
                    .width(Fill)
                    .style(move |_, s| button::Style {
                        background: Some(
                            if open || s == button::Status::Hovered {
                                PANEL
                            } else {
                                NAV
                            }
                            .into(),
                        ),
                        border: Border::default().rounded(9),
                        ..Default::default()
                    }),
            );
        }
    } else {
        for (i, s) in a.sessions.iter().take(PAGE).enumerate() {
            let (status, color) = match s.status.as_str() {
                "accepted" => (tr("Disetujui"), AQUA),
                "awaiting_approval" => (tr("Menunggu persetujuan"), GOLD),
                "needs_user" => (tr("Perlu tinjauan"), GOLD),
                "error" => (tr("Gagal"), CORAL),
                "restored" => (tr("Dipulihkan"), WHITE),
                "manual" => (tr("Periksa kode"), AQUA),
                _ => (tr("Sesi tercatat"), MUTED),
            };
            let card = column![
                row![
                    dot(color),
                    title(&s.task, 17),
                    space().width(Fill),
                    label(status).color(color)
                ]
                .spacing(10)
                .align_y(Center),
                muted(if s.goal.is_empty() {
                    tr("Aktivitas lokal")
                } else {
                    clip(&s.goal, 175)
                }),
                row![
                    mono(&s.time),
                    mono(format!("{} catatan", s.count)),
                    space().width(Fill),
                    mono(format!("SESI  #{}", s.first)).color(AQUA)
                ]
                .spacing(16)
            ]
            .spacing(9);
            result = result.push(
                container(
                    row![
                        card.width(Fill),
                        column![
                            btn(tr("Lihat sesi"), Some(act(A::Select(i))), true).width(Fill),
                            btn("War Room", Some(Msg::Load(s.task.clone())), false).width(Fill)
                        ]
                        .spacing(6)
                        .width(134)
                    ]
                    .spacing(16)
                    .align_y(Center),
                )
                .padding(15)
                .width(Fill)
                .style(|_| panel(NAV, 12.)),
            );
        }
    }
    let empty = if session.is_some() {
        a.events.is_empty()
    } else {
        a.sessions.is_empty()
    };
    if empty {
        result = result.push(muted(tr("Belum ada catatan yang cocok.")));
    }
    let footer = row![
        dot(AQUA),
        muted(tr("Lokal terenkripsi")),
        space().width(Fill),
        btn(
            tr("Sebelumnya"),
            page.checked_sub(1).map(|n| act(A::Search(n))),
            false
        )
        .width(144),
        mono(format!("{}", page + 1)),
        btn(
            tr("Berikutnya"),
            more.then_some(act(A::Search(page + 1))),
            false
        )
        .width(132)
    ]
    .align_y(Center)
    .spacing(12);
    body.push(search)
        .push(scrollable(result.padding([0, 10])).height(Fill))
        .push(footer)
        .height(Fill)
        .into()
}
