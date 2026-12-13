use super::*;
use crate::{
    chat::Action as A,
    settings::{Action as S, Tab},
};
use iced::widget::column;

fn msg(a: A) -> Msg {
    Msg::Chat(a)
}
fn nav<'a>(name: &str, mark: Mark, message: Msg, on: bool) -> button::Button<'a, Msg> {
    link(mark, name, message)
        .width(Fill)
        .style(move |theme: &Theme, state| {
            let mut style = quiet(state, false);
            if on {
                style.background = Some(theme.palette().primary.scale_alpha(0.14).into());
            } else if state == button::Status::Active {
                style.text_color = iced::color!(0xc5c7ce);
            }
            style
        })
}
fn key<'a>(s: &str) -> Element<'a, Msg> {
    container(
        text(s.to_owned())
            .size(11)
            .font(Font::MONOSPACE)
            .color(MUTED),
    )
    .padding([3, 5])
    .style(|_| panel(PANEL, 5.).border(Border::default().width(1).rounded(5).color(STROKE)))
    .into()
}
pub(super) fn sidebar(app: &Studio) -> Element<'_, Msg> {
    let c = &app.chat;
    let folder = std::path::Path::new(&app.project)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let room = if app.project.is_empty() {
        tr("Chat umum").into()
    } else {
        short(&folder, 21)
    };
    let mut bar = column![
        button(
            row![
                icon(
                    if app.git {
                        Mark::Project
                    } else if app.project.is_empty() {
                        Mark::Chat
                    } else {
                        Mark::Folder
                    },
                    18,
                    MUTED
                ),
                text(room).size(14).width(Fill),
                icon(Mark::Swap, 14, MUTED)
            ]
            .align_y(Center)
            .spacing(10)
        )
        .width(Fill)
        .padding([10, 11])
        .on_press(Msg::Page(Page::Welcome))
        .style(|_, s| quiet(s, true)),
        space().height(3),
        button(
            row![
                icon(Mark::Compose, 17, WHITE),
                text(tr("Chat baru")).width(Fill).size(14),
                mono("Ctrl N").size(11)
            ]
            .align_y(Center)
            .spacing(10)
        )
        .on_press(msg(A::New))
        .padding([9, 11])
        .width(Fill)
        .style(|_, s| quiet(s, false)),
    ]
    .spacing(5);
    if app.page != Page::Chat {
        bar = bar.push(nav(
            tr("Kembali ke chat"),
            Mark::Chat,
            Msg::Page(Page::Chat),
            false,
        ));
    }
    if app.git {
        for (page, name, mark) in [
            (Page::Room, "War Room", Mark::Branch),
            (Page::Changes, tr("Perubahan"), Mark::Code),
            (Page::History, tr("Arsip tugas"), Mark::Archive),
            (Page::Jobs, tr("Antrean"), Mark::Queue),
        ] {
            bar = bar.push(nav(name, mark, Msg::Page(page), page == app.page));
        }
    }
    if !app.project.is_empty() {
        bar = bar.push(nav(
            tr("Tim & model"),
            Mark::Pair,
            Msg::Page(Page::Crew),
            app.page == Page::Crew,
        ));
    }
    bar = bar
        .push(
            container(
                row![
                    icon(Mark::Search, 16, MUTED),
                    text_input(tr("Cari chat"), &c.query)
                        .id("history-filter")
                        .style(clear_input)
                        .on_input(|s| msg(A::Search(s)))
                        .on_submit(msg(A::Find(0)))
                        .size(14)
                        .padding([5, 0])
                        .width(Fill),
                    mono("Ctrl K").size(11)
                ]
                .align_y(Center)
                .spacing(10),
            )
            .padding([4, 11]),
        )
        .push(space().height(4))
        .push(divider())
        .push(
            row![
                space().width(10),
                muted(if c.archived {
                    tr("Arsip chat")
                } else {
                    tr("Riwayat chat")
                })
                .size(12),
                space().width(Fill),
                link(
                    if c.archived {
                        Mark::Chat
                    } else {
                        Mark::Archive
                    },
                    if c.archived { tr("Aktif") } else { tr("Arsip") },
                    msg(A::ShowArchive(!c.archived))
                )
            ]
            .align_y(Center),
        );
    let mut history = column![].spacing(2);
    if c.heads.is_empty() {
        history = history.push(
            container(
                muted(if c.query.is_empty() {
                    tr("Belum ada percakapan")
                } else {
                    tr("Tidak ada hasil")
                })
                .size(13),
            )
            .padding([4, 10]),
        );
    }
    for h in c.heads.iter().take(30) {
        let active = h.id == c.id && app.page == Page::Chat;
        let name = short(
            &h.title.split_whitespace().collect::<Vec<_>>().join(" "),
            21 - 3 * usize::from(h.pinned) - 3 * usize::from(h.has_draft),
        );
        let mut line = row![].align_y(Center).spacing(6);
        if h.pinned {
            line = line.push(icon(Mark::Pin, 13, MUTED));
        }
        if h.has_draft {
            line = line.push(icon(Mark::Draft, 13, AQUA));
        }
        line = line
            .push(text(name).size(13).width(Fill))
            .push(muted(&h.date).size(11));
        history = history.push(
            button(line)
                .padding([9, 10])
                .on_press(msg(A::Open(h.id.clone())))
                .width(Fill)
                .style(move |theme: &Theme, state| {
                    let mut style = quiet(state, false);
                    if active {
                        style.background = Some(theme.palette().primary.scale_alpha(0.16).into());
                    } else if state == button::Status::Active {
                        style.text_color = iced::color!(0xced0d8);
                    }
                    style
                }),
        );
    }
    if c.offset > 0 {
        history = history.push(link(
            Mark::Arrow,
            tr("Lebih baru"),
            msg(A::Find(c.offset.saturating_sub(30))),
        ));
    }
    if c.heads.len() > 30 {
        history = history.push(link(
            Mark::Arrow,
            tr("Lebih lama"),
            msg(A::Find(c.offset + 30)),
        ));
    }
    bar = bar.push(scrollable(history).height(Fill)).push(divider());
    if app.updater.available.is_some() {
        bar = bar.push(nav(
            tr("Pembaruan tersedia"),
            Mark::Refresh,
            Msg::Settings(S::Tab(Tab::Updates)),
            true,
        ));
    }
    bar = bar
        .push(nav(
            tr("Akun AI"),
            Mark::Account,
            Msg::Settings(S::Tab(Tab::Accounts)),
            app.page == Page::Settings && app.settings.tab == Tab::Accounts,
        ))
        .push(nav(
            tr("API Key"),
            Mark::Access,
            Msg::Settings(S::Tab(Tab::Keys)),
            app.page == Page::Settings && app.settings.tab == Tab::Keys,
        ))
        .push(nav(
            tr("Kuota & pemakaian"),
            Mark::Meter,
            Msg::Settings(S::Tab(Tab::Quota)),
            app.page == Page::Settings && app.settings.tab == Tab::Quota,
        ))
        .push(nav(
            tr("Setelan"),
            Mark::Cog,
            Msg::Settings(S::Tab(Tab::Models)),
            app.page == Page::Settings
                && !matches!(app.settings.tab, Tab::Quota | Tab::Accounts | Tab::Keys),
        ))
        .push(
            container(
                row![
                    dot(if app.vault.is_some() { AQUA } else { CORAL }),
                    muted(if app.vault.is_some() {
                        tr("Riwayat lokal")
                    } else {
                        tr("Vault terkunci")
                    })
                    .size(12),
                    space().width(Fill),
                    mono(format!("v{}", updates::VERSION)).size(11)
                ]
                .align_y(Center)
                .spacing(8),
            )
            .padding([4, 10]),
        );
    container(bar.height(Fill))
        .width(242)
        .padding(14)
        .height(Fill)
        .style(|_| panel(NAV, 0.))
        .into()
}
fn models(app: &Studio) -> Element<'_, Msg> {
    let p = &app.settings.prefs;
    if let Some(model) = &app.settings.agent_model {
        return row![
            container(select(Kind::Primary, Some(&model.name))).width(Fill),
            link(
                glyph::agent(model.source),
                model.source.label(),
                Msg::Settings(S::Tab(Tab::Accounts))
            )
        ]
        .spacing(8)
        .align_y(Center)
        .into();
    }
    if p.models.is_empty() && app.settings.agents.is_empty() {
        return link(
            Mark::Agent,
            tr("Hubungkan model"),
            Msg::Settings(S::Tab(Tab::Models)),
        )
        .style(|_, state| quiet(state, true))
        .into();
    }
    let bar = row![
        container(select(
            Kind::Primary,
            p.primary.as_ref().map(|m| m.id.as_str())
        ))
        .width(Fill),
        container(select(Kind::Partner, Some(&p.team_label()))).width(188)
    ]
    .spacing(4)
    .align_y(Center);
    container(bar).max_width(548).width(Fill).into()
}
fn small<'a>(s: &str, m: Msg) -> button::Button<'a, Msg> {
    btn(s, Some(m), false).padding([8, 9])
}
pub(super) fn chat(app: &Studio) -> Element<'_, Msg> {
    let c = &app.chat;
    let prefs = &app.settings.prefs;
    let agent = app.settings.agent_model.as_ref().map(|m| m.source);
    let external_agent = agent.is_some();
    let mut controls = row![icon_btn(Mark::Panel, Msg::ToggleSidebar)]
        .spacing(8)
        .align_y(Center);
    if let Some(s) = &c.rename {
        controls = controls
            .push(
                text_input(tr("Judul chat"), s)
                    .on_input(|s| msg(A::Rename(Some(s))))
                    .on_submit(msg(A::SaveName))
                    .padding(7)
                    .style(input_style),
            )
            .push(small(tr("Simpan"), msg(A::SaveName)))
            .push(small(tr("Batal"), msg(A::Rename(None))));
    } else if let Some(h) = &c.current {
        controls = controls
            .push(
                text(short(
                    &h.title.replace('\n', " "),
                    if app.git { 23 } else { 29 },
                ))
                .size(15)
                .color(WHITE)
                .width(Fill),
            )
            .push(icon_btn(Mark::Edit, msg(A::Rename(Some(h.title.clone())))))
            .push(if h.pinned {
                link(Mark::Unpin, tr("Lepas"), msg(A::Pin(false)))
            } else {
                link(Mark::Pin, tr("Sematkan"), msg(A::Pin(true)))
            })
            .push(if h.archived {
                link(Mark::Restore, tr("Pulihkan"), msg(A::Archive(false)))
            } else {
                link(Mark::Archive, tr("Arsipkan"), msg(A::Archive(true)))
            });
        if app.git {
            controls = controls.push(link(Mark::Branch, "War Room", msg(A::ToRoom)));
        }
    } else {
        controls = controls.push(container(models(app)).width(Fill));
    }
    controls = controls.push(link(
        Mark::Notebook,
        tr("Catatan"),
        Msg::Settings(S::Tab(Tab::Notes)),
    ));
    let mut main = column![container(controls).padding([11, 18]).width(Fill), divider()]
        .width(Fill)
        .height(Fill);
    let empty = c.messages.is_empty();
    if !empty {
        let mut tools = row![container(models(app)).width(Fill)].align_y(Center);
        if c.find.is_none()
            && c.messages
                .iter()
                .any(|e| matches!(e.kind.as_str(), "draft" | "review"))
        {
            tools = tools.push(link(
                Mark::Summary,
                if c.compact {
                    tr("Semua pesan")
                } else {
                    tr("Hasil saja")
                },
                msg(A::Compact),
            ));
        }
        if let Some(query) = &c.find {
            tools = row![
                icon(Mark::Search, 16, MUTED),
                text_input(tr("Cari di semua pesan chat ini"), query)
                    .id("find-message")
                    .on_input(|q| msg(A::Filter(Some(q))))
                    .style(clear_input)
                    .size(14)
                    .width(Fill),
                muted(if c.pending_find {
                    tr("Mencari…").to_owned()
                } else if c.filtering() {
                    format!(
                        "{}{} hasil",
                        c.matches.len(),
                        if c.more_matches { "+" } else { "" }
                    )
                } else {
                    "Ctrl F".into()
                })
                .size(12),
                icon_btn(Mark::Close, msg(A::Filter(None)))
            ]
            .spacing(10)
            .align_y(Center);
        } else {
            tools = tools.push(icon_btn(Mark::Search, msg(A::Locate)));
        }
        main = main.push(container(tools).padding([5, 20]));

        if c.details {
            let budget = compact::budget(prefs.economy);
            let mut info=column![
                row![label(tr("Konteks chat")),space().width(Fill),muted(format!("{:.1} / {} KiB · {} pesan diringkas",c.context.bytes as f64/1024.,budget/1024,c.context.covered)).size(12),icon_btn(Mark::Close,msg(A::Memory))].align_y(Center).spacing(8),
                muted(if !prefs.share_history{tr("Hanya pesan baru yang dikirim. Ringkasan tetap lokal.")}else{tr("Compact menyimpan kutipan penting dan pesan terbaru. Riwayat asli tetap lengkap.")}).size(13)
            ].spacing(6);
            if c.context.covered > 0 {
                info = info
                    .push(scrollable(text(&c.context.summary).size(13).color(WHITE)).height(66));
            }
            let mut actions = row![
                switch(prefs.auto_compact, tr("Otomatis"), |b| Msg::Settings(
                    S::AutoCompact(b)
                )),
                space().width(Fill)
            ]
            .align_y(Center)
            .spacing(6);
            if c.context.covered > 0 {
                actions = actions.push(link(Mark::Restore, "Reset", msg(A::ResetMemory)));
            }
            actions = actions.push(link(Mark::Summary, tr("Compact sekarang"), msg(A::Reduce)));
            main = main.push(
                container(info.push(actions))
                    .padding([6, 20])
                    .width(Fill)
                    .style(|_| panel(PANEL, 0.)),
            );
        }
        let mut items = column![].spacing(16);
        if c.current.as_ref().is_some_and(|h| h.archived) {
            items = items.push(
                muted(tr(
                    "Diarsipkan · Mengirim pesan akan mengaktifkan chat ini lagi.",
                ))
                .size(13),
            );
        }
        if if c.filtering() {
            c.more_matches
        } else {
            c.more
        } {
            items = items.push(small(tr("Muat pesan sebelumnya"), msg(A::Older)).width(220));
        }
        if c.filtering() && c.matches.is_empty() && !c.pending_find {
            items = items.push(muted(tr("Tidak ada pesan yang cocok.")));
        }
        for e in if c.filtering() {
            &c.matches
        } else {
            &c.messages
        } {
            if !c.filtering() && c.compact && matches!(e.kind.as_str(), "draft" | "review") {
                continue;
            }
            let user = e.kind == "user";
            let caption = match e.kind.as_str() {
                "user" => tr("Kamu").into(),
                "error" => tr("Pesan sistem").into(),
                "draft" => format!("Draf  /  {}", e.agent),
                "review" => format!("Tinjauan  /  {}", e.agent),
                "plan" => format!("Rencana  /  {}", e.agent),
                _ => {
                    if e.agent == "MahiStudio Agent" {
                        e.agent.clone()
                    } else {
                        format!("MahiStudio Agent  /  {}", e.agent)
                    }
                }
            };
            let mut top = row![].align_y(Center).spacing(9);
            if !user {
                top = match e.kind.as_str() {
                    "draft" => top.push(icon(Mark::Draft, 21, MUTED)),
                    "review" => top.push(icon(glyph::model(&e.agent), 21, MUTED)),
                    "plan" => top.push(icon(Mark::Plan, 21, MUTED)),
                    "error" => top.push(icon(Mark::Alert, 21, CORAL)),
                    _ => top.push(image(app.mark.clone()).width(24)),
                };
            }
            top = top
                .push(label(caption).color(if user {
                    WHITE
                } else if e.kind == "error" {
                    CORAL
                } else {
                    WHITE
                }))
                .push(space().width(Fill))
                .push(link(Mark::Fork, tr("Cabang"), msg(A::Branch(e.id))))
                .push(link(Mark::Copy, tr("Salin"), msg(A::Copy(e.body.clone()))));
            let bubble = column![top, text(&e.body).size(15).color(WHITE).width(Fill)].spacing(7);
            items = items.push(container(bubble).width(Fill).padding([12, 16]).style(
                move |t: &Theme| {
                    panel(
                        if user {
                            t.palette().primary.scale_alpha(0.12)
                        } else {
                            NAV.scale_alpha(0.64)
                        },
                        14.,
                    )
                },
            ));
        }
        if !external_agent
            && !c.filtering()
            && c.messages.last().is_some_and(|e| e.kind == "plan")
            && !app.busy
        {
            items = if prefs.share_history {
                items.push(small(tr("Lanjut ke Edit"), msg(A::Proceed)).width(218))
            } else {
                items.push(muted(tr(
                    "Aktifkan konteks riwayat untuk melanjutkan rencana.",
                )))
            };
        }

        main = main.push(
            scrollable(
                container(items.padding([5, 19]))
                    .max_width(878)
                    .center_x(Fill),
            )
            .id("transcript")
            .height(Fill),
        );
    }
    let input = text_editor(&c.input)
        .on_action(|a| msg(A::Input(a)))
        .placeholder(tr("Tulis pesan atau tempel kode…"))
        .key_binding(|k| {
            let shift = k.modifiers.shift();
            match text_editor::Binding::from_key_press(k) {
                Some(text_editor::Binding::Enter) if !shift => {
                    Some(text_editor::Binding::Custom(msg(A::Send)))
                }
                other => other,
            }
        })
        .height(if empty { 78 } else { 58 })
        .padding(8)
        .size(15)
        .style(|t: &Theme, _| text_editor::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            value: WHITE,
            placeholder: MUTED,
            selection: t.palette().primary,
        });
    let mut composer = column![].spacing(7);
    if !c.attachment.is_empty() {
        composer = composer.push(small(tr("Lepas lampiran"), msg(A::ClearAttachment)).width(170));
    }
    let cloud = prefs
        .team()
        .any(|m| check_origin(&m.endpoint, &[]).is_err());
    let selectors: Element<Msg> = if let Some(source) = agent {
        row![
            icon(glyph::agent(source), 19, AQUA),
            muted(source.label()).size(13),
            space().width(Fill),
            link(
                Mark::Meter,
                tr("Pemakaian"),
                Msg::Settings(S::Tab(Tab::Quota))
            )
        ]
        .align_y(Center)
        .spacing(7)
        .into()
    } else {
        row![
            container(select(Kind::Intent, Some(prefs.mode.label()))).width(141),
            container(select(Kind::Permission, Some(prefs.policy.label()))).width(180),
            container(select(
                Kind::Skill,
                Some(if prefs.skill == "Otomatis" {
                    tr("Skill")
                } else {
                    &prefs.skill
                })
            ))
            .width(Fill),
        ]
        .spacing(3)
        .align_y(Center)
        .into()
    };
    let tools = row![
        container(selectors).width(Fill),
        space().width(8),
        icon(
            if cloud || external_agent {
                Mark::Cloud
            } else {
                Mark::Local
            },
            15,
            if cloud || external_agent { GOLD } else { MUTED }
        ),
        muted(if external_agent {
            tr("Agen")
        } else if prefs.team().any(|m| prefs
            .account(m)
            .is_some_and(|a| a.service == Service::ChatGpt))
        {
            "ChatGPT"
        } else if prefs.team().any(|m| prefs.account(m).is_some()) {
            tr("Akun")
        } else if cloud {
            "API"
        } else {
            tr("Lokal")
        })
        .size(12),
        space().width(2),
        button(icon(
            if c.progress.is_some() {
                Mark::Stop
            } else {
                Mark::Send
            },
            20,
            WHITE
        ))
        .padding(9)
        .on_press_maybe(if c.progress.is_some() {
            Some(msg(A::Stop))
        } else {
            (!app.busy && app.vault.is_some()).then_some(msg(A::Send))
        })
        .style(|t: &Theme, s| button::Style {
            background: Some(
                match s {
                    button::Status::Disabled => STROKE,
                    button::Status::Hovered => t.extended_palette().primary.strong.color,
                    _ => t.palette().primary,
                }
                .into()
            ),
            border: Border::default().rounded(12),
            ..Default::default()
        })
    ]
    .align_y(Center)
    .spacing(3);
    let memory: Element<Msg> = if empty || external_agent {
        space().width(0).into()
    } else {
        let percent = c.context.bytes.saturating_mul(100) / compact::budget(prefs.economy);
        link(
            Mark::Summary,
            &format!("Compact · {percent}%"),
            msg(A::Memory),
        )
        .into()
    };
    let status = row![
        icon(Mark::Draft, 14, if c.save_failed { CORAL } else { MUTED }),
        muted(if c.save_failed {
            tr("Draf belum tersimpan")
        } else if c.dirty {
            tr("Menyimpan draf…")
        } else if c.saved {
            tr("Draf lokal tersimpan")
        } else {
            tr("Draf otomatis")
        })
        .size(12),
        space().width(Fill),
        memory,
        link(
            if prefs.share_history {
                Mark::Memory
            } else {
                Mark::Privacy
            },
            if external_agent && prefs.share_history {
                tr("Sesi agen")
            } else if prefs.share_history {
                tr("Dengan riwayat")
            } else {
                tr("Hanya pesan ini")
            },
            Msg::Settings(S::ShareHistory(!prefs.share_history))
        )
    ]
    .spacing(6)
    .align_y(Center);
    let composer = container(composer.push(status).push(input).push(tools))
        .width(Fill)
        .padding(13)
        .style(|_| {
            panel(PANEL, 19.).border(
                Border::default()
                    .rounded(19)
                    .width(1)
                    .color(iced::color!(0x41444c)),
            )
        });
    if empty {
        let hero = column![
            image(app.hero.clone()).width(118).height(118),
            title(agent.map_or("MahiStudio Agent", Agent::label), 25),
            space().height(13),
            composer,
            space().height(7),
            row![
                key("Ctrl K"),
                muted(tr("Cari chat")).size(12),
                space().width(12),
                key("Ctrl N"),
                muted(tr("Chat baru")).size(12),
                space().width(12),
                key("Ctrl ,"),
                muted(tr("Setelan")).size(12)
            ]
            .align_y(Center)
            .spacing(7)
        ]
        .align_x(Center)
        .spacing(12);
        main = main.push(
            container(container(hero).max_width(724).width(Fill))
                .center(Fill)
                .padding(iced::Padding::new(30.).bottom(78.)),
        );
    } else {
        main = main.push(
            container(container(composer).max_width(878).width(Fill))
                .center_x(Fill)
                .padding([18, 28]),
        );
    }
    main.into()
}
