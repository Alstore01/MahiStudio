use super::*;
use crate::team::Action as A;
use iced::widget::column;
fn act(a: A) -> Msg {
    Msg::Team(a)
}
fn edit<'a>(value: &'a str, f: fn(String) -> A) -> text_input::TextInput<'a, Msg> {
    text_input("", value)
        .style(input_style)
        .on_input(move |v| act(f(v)))
        .size(14)
        .padding(9)
}
fn small<'a>(name: &str, a: A, selected: bool) -> button::Button<'a, Msg> {
    btn(name, Some(act(a)), selected).padding([9, 9])
}
pub(super) fn crew(app: &Studio) -> Element<'_, Msg> {
    let d = &app.draft;
    let c = &d.config;
    let bar = row![
        small("Duo", A::Preset(0), false).width(72),
        small(tr("Trio paralel"), A::Preset(1), false).width(126),
        small(tr("Hemat token"), A::Preset(2), false).width(130),
        space().width(Fill),
        small(
            if d.raw.is_some() {
                tr("Editor visual")
            } else {
                "Edit TOML"
            },
            A::Advanced,
            false
        )
        .width(138)
    ]
    .spacing(9)
    .align_y(Center);
    let bottom = row![
        dot(if d.dirty { GOLD } else { AQUA }),
        muted(if d.dirty {
            tr("Belum disimpan")
        } else {
            tr("Sesuai tim aktif")
        }),
        space().width(Fill),
        small(tr("Batalkan edit"), A::Reset, false).width(140),
        btn(
            tr("Simpan tim"),
            (!app.busy && app.vault.is_some()).then_some(act(A::Save)),
            true
        )
        .width(146)
    ]
    .spacing(12)
    .align_y(Center);
    let center: Element<'_, Msg> = if let Some(raw) = &d.raw {
        column![
            muted(tr(
                "Atur provider CLI, argumen dan key_ref di sini. Simpan kunci hanya di keyring."
            )),
            text_editor(raw)
                .on_action(|a| act(A::Raw(a)))
                .font(Font::MONOSPACE)
                .height(Fill)
                .size(14)
                .padding(14)
                .style(move |_, _| text_editor::Style {
                    background: NAV.into(),
                    border: Border::default().rounded(8).width(1).color(STROKE),
                    placeholder: MUTED,
                    value: WHITE,
                    selection: app.accent(),
                })
        ]
        .height(Fill)
        .spacing(12)
        .into()
    } else {
        let mut roster = column![
            row![
                title(tr("Anggota"), 17),
                space().width(Fill),
                mono(format!("{} AGEN", c.agents.len())).color(AQUA)
            ]
            .align_y(Center)
        ]
        .spacing(8);
        for role in [Role::Implementer, Role::Reviewer, Role::Arbiter] {
            let (color, bg, desc) = match role {
                Role::Implementer => (AQUA, iced::color!(0x123745), "Implementer"),
                Role::Reviewer => (GOLD, iced::color!(0x393127), "Reviewer"),
                Role::Arbiter => (iced::color!(0xc1adff), iced::color!(0x31294d), "Arbiter"),
            };
            for name in c.members(role) {
                let selected = name == d.selected;
                let item = row![
                    container(icon(glyph::role(role), 21, color))
                        .center(34)
                        .style(move |_| panel(bg, 10.)),
                    column![title(clip(name, 19), 15), muted(desc).size(13)].spacing(3)
                ]
                .spacing(11)
                .align_y(Center);
                roster = roster.push(
                    button(item)
                        .on_press(act(A::Select(name.into())))
                        .padding(9)
                        .width(Fill)
                        .style(move |theme: &Theme, state| button::Style {
                            background: Some(
                                if selected {
                                    theme.palette().primary.scale_alpha(0.18)
                                } else if state == button::Status::Hovered {
                                    STROKE
                                } else {
                                    PANEL
                                }
                                .into(),
                            ),
                            border: Border::default().rounded(10).width(1).color(if selected {
                                theme.palette().primary
                            } else {
                                Color::TRANSPARENT
                            }),
                            ..Default::default()
                        }),
                );
            }
        }
        roster = roster.push(small("+ Reviewer", A::Add(Role::Reviewer), false).width(Fill));
        if c.members(Role::Arbiter).next().is_none() {
            roster = roster.push(small("+ Arbiter", A::Add(Role::Arbiter), false).width(Fill));
        }
        let workers = c.limits.review_workers;
        let mut options = row![].spacing(5);
        for n in 1..=mahistudio_adapters::MAX_WORKERS {
            options = options.push(small(&n.to_string(), A::Workers(n), workers == n).width(Fill));
        }
        roster = roster
            .push(space().height(4))
            .push(label(tr("Reviewer bersamaan")))
            .push(options)
            .push(
                muted(if workers == 1 {
                    tr("Berurutan · hemat RAM")
                } else {
                    tr("Paralel · per kelompok")
                })
                .size(13),
            );
        let agent = &c.agents[&d.selected];
        let count = c
            .agents
            .values()
            .filter(|a| a.provider == agent.provider)
            .count();
        let mut header =
            row![title(format!("{:?}", agent.role), 18), space().width(Fill)].align_y(Center);
        if d.removable() {
            header = header.push(small(tr("Hapus agen"), A::Remove, false).width(118));
        }
        let mut form = column![
            header,
            row![
                column![label(tr("Nama agen")), edit(&d.name, A::Name)]
                    .width(Fill)
                    .spacing(6),
                column![
                    label(format!("Provider · {count} agen")),
                    select(Kind::Provider, Some(&agent.provider))
                ]
                .width(Fill)
                .spacing(6),
                small("+ Provider", A::Separate, false).width(108)
            ]
            .align_y(iced::Alignment::End)
            .spacing(10)
        ]
        .spacing(7);
        if !app.settings.prefs.models.is_empty() {
            form = form.push(select(
                Kind::Assign,
                Some(tr("Gunakan model yang sudah terhubung")),
            ));
        }
        if let Provider::Openai {
            endpoint,
            model,
            line_edit,
            ..
        } = d.provider()
        {
            form = form
                .push(label(tr("Endpoint chat")))
                .push(edit(endpoint, A::Endpoint))
                .push(label(tr("Model")))
                .push(
                    row![
                        edit(model, A::Model).width(Fill),
                        small(tr("Cari model"), A::Discover, false).width(118)
                    ]
                    .spacing(10),
                );
            if !d.models.is_empty() {
                form = form.push(select(Kind::Discovered, Some(model)));
            }
            form = form.push(switch(
                *line_edit,
                tr("Edit satu baris · JSON Schema"),
                |b| act(A::LineEdit(b)),
            ));
        } else {
            form = form.push(muted(tr("Bridge CLI · ubah perintah lewat Edit TOML.")));
        }
        form = form
            .push(label(tr("Instruksi agen")))
            .push(
                text_editor(&d.prompt)
                    .on_action(|a| act(A::Prompt(a)))
                    .height(66)
                    .size(14)
                    .padding(10)
                    .style(move |_, _| text_editor::Style {
                        background: INK.into(),
                        border: Border::default().rounded(8).width(1).color(STROKE),
                        placeholder: MUTED,
                        value: WHITE,
                        selection: app.accent(),
                    }),
            )
            .push(
                row![
                    column![label(tr("Ronde")), edit(&d.rounds, A::Rounds)]
                        .spacing(5)
                        .width(FillPortion(2)),
                    column![label(tr("Token tugas")), edit(&d.tokens, A::Tokens)]
                        .spacing(5)
                        .width(FillPortion(3)),
                    column![label(tr("Token balasan")), edit(&d.output, A::Output)]
                        .spacing(5)
                        .width(FillPortion(3))
                ]
                .spacing(10),
            )
            .push(
                muted(tr(
                    "Gunakan + Provider untuk memberi agen ini model terpisah.",
                ))
                .size(13),
            );
        row![
            container(scrollable(roster.padding([0, 10])).height(Fill))
                .padding(14)
                .width(FillPortion(32))
                .style(|_| panel(NAV, 14.)),
            container(scrollable(form.padding([0, 12])).height(Fill))
                .padding(16)
                .width(FillPortion(68))
                .style(|_| panel(NAV, 14.))
        ]
        .spacing(14)
        .height(Fill)
        .into()
    };
    let mut form = column![bar, center];
    if d.raw.is_none()
        && let Err(e) = c.require_distinct()
    {
        form = form.push(muted(e.to_string()).color(GOLD));
    }
    form.push(bottom).spacing(14).height(Fill).into()
}
