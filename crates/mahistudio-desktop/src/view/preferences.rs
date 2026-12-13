mod keys;
mod usage;
use super::*;
use crate::settings::{Action as A, Hidden, Pick, Tab};
use iced::widget::column;
use mahistudio_harness::skills::SKILLS;
use zeroize::Zeroizing;
fn action(a: A) -> Msg {
    Msg::Settings(a)
}
fn choose<'a>(name: &str, a: A, primary: bool) -> button::Button<'a, Msg> {
    btn(name, Some(action(a)), primary).padding([10, 9])
}
fn input<'a>(hint: &str, value: &'a str, f: fn(String) -> A) -> text_input::TextInput<'a, Msg> {
    text_input(hint, value)
        .style(input_style)
        .size(14)
        .padding(11)
        .on_input(move |s| action(f(s)))
}
fn option<'a>(name: &'a str, on: bool, f: fn(bool) -> A) -> Element<'a, Msg> {
    switch(on, name, move |b| action(f(b)))
}
pub(super) fn settings(app: &Studio) -> Element<'_, Msg> {
    let s = &app.settings;
    let p = &s.prefs;
    let mut tabs = row![].spacing(2);
    for (tab, name, mark) in [
        (Tab::Models, tr("Model"), Mark::Agent),
        (Tab::Workflow, tr("Agen"), Mark::Route),
        (Tab::Look, tr("Tampilan"), Mark::Palette),
        (Tab::Skills, tr("Skill"), Mark::Skill),
        (Tab::Notes, tr("Catatan"), Mark::Notebook),
        (Tab::Mcp, "MCP", Mark::Plug),
        (Tab::Updates, tr("Pembaruan"), Mark::Download),
    ] {
        let active = s.tab == tab
            || (matches!(s.tab, Tab::Accounts | Tab::Keys | Tab::Quota) && tab == Tab::Models);
        tabs = tabs.push(
            button(
                row![
                    icon(mark, 15, if active { WHITE } else { MUTED }),
                    text(name).size(13)
                ]
                .spacing(6)
                .align_y(Center),
            )
            .on_press(action(A::Tab(tab)))
            .padding([10, 6])
            .style(move |t: &Theme, state| {
                let mut style = quiet(state, false);
                if active {
                    style.background = Some(t.palette().primary.scale_alpha(0.18).into());
                } else {
                    style.text_color = MUTED;
                }
                style
            }),
        );
    }
    let mut panel_body = column![].spacing(12);
    match s.tab {
        Tab::Keys => panel_body = panel_body.push(keys::panel_keys(s)),
        Tab::Quota => {
            panel_body = panel_body.push(usage::dashboard(s));
        }
        Tab::Accounts => {
            panel_body = panel_body.push(
                row![
                    title(tr("Akun AI"), 19),
                    space().width(Fill),
                    link(Mark::Access, tr("API Key"), action(A::Tab(Tab::Keys))),
                    link(Mark::Meter, tr("Kuota"), action(A::Tab(Tab::Quota)))
                ]
                .align_y(Center),
            );
            if s.login_cancel.is_some() {
                let (logo, name) = match s.pending_service {
                    None => {
                        let source = s.pending_agent.unwrap_or(Agent::Antigravity);
                        (glyph::agent(source), source.label())
                    }
                    Some(Service::ChatGpt) => (Mark::Codex, "Codex"),
                    Some(Service::OpenRouter) => (Mark::OpenRouter, "OpenRouter"),
                };
                panel_body = panel_body.push(
                    row![
                        icon(logo, 30, WHITE),
                        column![
                            title(format!("Login {name}"), 16),
                            muted(tr("Lanjutkan di browser jika diminta.")).size(13)
                        ]
                        .spacing(5)
                        .width(Fill),
                        choose(tr("Batalkan login"), A::CancelLogin, false).width(196)
                    ]
                    .spacing(12)
                    .align_y(Center),
                );
            } else {
                panel_body=panel_body.push(option(tr("Izinkan koneksi eksternal sampai berganti ruang atau keluar"),p.internet,A::Internet))
                    .push(muted(tr("Pilih penyedia, setujui peringatan, lalu login di browser. Model akan muncul di menu chat.")).size(13));
                for source in &p.linked_agents {
                    let account = s.agents.get(source);
                    let detail = account
                        .map(|a| {
                            format!(
                                "{} · {} model",
                                if a.sleeping() {
                                    tr("Tidur · aktif saat dipakai")
                                } else {
                                    a.tier.as_str()
                                },
                                a.models.len()
                            )
                        })
                        .unwrap_or_else(|| tr("Sesi belum aktif di ruang ini").into());
                    panel_body = panel_body.push(
                        container(
                            row![
                                icon(glyph::agent(*source), 24, WHITE),
                                column![title(source.label(), 15), muted(detail).size(12)]
                                    .spacing(4)
                                    .width(Fill),
                                if account.is_none() {
                                    link(
                                        Mark::Connect,
                                        tr("Hubungkan"),
                                        Msg::Ask(Box::new(action(A::LoginAgent(*source)))),
                                    )
                                } else {
                                    link(
                                        Mark::Chat,
                                        if s.agent_model
                                            .as_ref()
                                            .is_some_and(|m| m.source == *source)
                                        {
                                            tr("Aktif")
                                        } else {
                                            tr("Pakai")
                                        },
                                        action(A::UseAgent(*source, 0)),
                                    )
                                },
                                link(
                                    Mark::Detach,
                                    tr("Lepas"),
                                    Msg::Ask(Box::new(action(A::DetachAgent(*source))))
                                )
                            ]
                            .align_y(Center)
                            .spacing(9),
                        )
                        .padding(12)
                        .width(Fill)
                        .style(|_| panel(PANEL, 10.)),
                    );
                }
                if !p.profiles.is_empty() {
                    panel_body = panel_body.push(title(tr("Akun di ruang ini"), 16));
                    for a in &p.profiles {
                        let ep = a.endpoint();
                        let selected = s.agent_model.is_none()
                            && p.primary.as_ref().is_some_and(|m| m.endpoint == ep);
                        let mut block = column![
                            row![
                                icon(
                                    glyph::service(a.service),
                                    21,
                                    if selected { AQUA } else { MUTED }
                                ),
                                label(if a.service == Service::ChatGpt {
                                    format!("Codex · {}", a.title())
                                } else {
                                    a.title()
                                })
                                .width(Fill),
                                muted(if selected {
                                    tr("Utama")
                                } else if a.connected {
                                    tr("Terhubung")
                                } else {
                                    tr("Keluar")
                                })
                                .size(12)
                            ]
                            .align_y(Center)
                            .spacing(9)
                        ]
                        .spacing(6);
                        let mut controls = row![].align_y(Center).spacing(4);
                        if a.connected {
                            let n = p.models.iter().filter(|m| m.endpoint == ep).count();
                            controls = controls
                                .push(muted(format!("{n} model")).size(13))
                                .push(space().width(Fill))
                                .push(link(
                                    Mark::Refresh,
                                    tr("Sinkronkan"),
                                    action(A::RefreshAccount(a.id.clone(), false)),
                                ))
                                .push(link(
                                    Mark::Chat,
                                    tr("Pakai solo"),
                                    action(A::RefreshAccount(a.id.clone(), true)),
                                ))
                                .push(link(
                                    Mark::Detach,
                                    tr("Keluar"),
                                    Msg::Ask(Box::new(action(A::Disconnect(a.id.clone())))),
                                ));
                        }
                        if a.service == Service::ChatGpt {
                            controls = controls.push(link(
                                Mark::Connect,
                                tr("Masuk lagi"),
                                Msg::Ask(Box::new(action(A::SignIn(
                                    a.service,
                                    Some(a.id.clone()),
                                )))),
                            ));
                        }
                        block = block.push(controls);
                        panel_body = panel_body.push(
                            container(block)
                                .width(Fill)
                                .padding(13)
                                .style(|_| panel(PANEL, 10.)),
                        );
                    }
                    panel_body=panel_body.push(muted(tr("Pakai solo memilih satu model. Pilih model lain atau tambah peninjau dari menu chat. Agen eksternal bekerja sendiri.")).size(12));
                }
                let mut options = vec![
                    (
                        Mark::Codex,
                        "Codex",
                        tr("ChatGPT · Sesuai paket"),
                        A::SignIn(Service::ChatGpt, None),
                    ),
                    (
                        Mark::OpenRouter,
                        "OpenRouter",
                        tr("Batas kredit di browser"),
                        A::SignIn(Service::OpenRouter, None),
                    ),
                ];
                for source in Agent::ALL {
                    if p.linked_agents.contains(&source) {
                        continue;
                    }
                    let item = (
                        glyph::agent(source),
                        source.label(),
                        source.hint(),
                        A::LoginAgent(source),
                    );
                    if source == Agent::Antigravity {
                        options.insert(0, item)
                    } else {
                        options.push(item)
                    }
                }
                panel_body = panel_body.push(
                    row![
                        title(tr("Tambah akun"), 16),
                        space().width(Fill),
                        muted(format!("{} pilihan login", options.len())).size(12)
                    ]
                    .align_y(Center),
                );
                for pair in options.chunks(2) {
                    let mut cards = row![].spacing(10);
                    for (mark, name, note, login) in pair {
                        let contents = row![
                            icon(*mark, 27, WHITE),
                            column![title(*name, 15), muted(*note).size(12)]
                                .spacing(4)
                                .width(Fill),
                            text(tr("Login")).size(13).color(AQUA),
                            icon(Mark::Arrow, 15, AQUA)
                        ]
                        .spacing(8)
                        .align_y(Center);
                        cards = cards.push(
                            button(contents)
                                .width(Fill)
                                .padding(10)
                                .style(|theme: &Theme, status| {
                                    let mut st = quiet(status, false);
                                    if status == button::Status::Active {
                                        st.background = Some(PANEL.into())
                                    } else {
                                        st.background =
                                            Some(theme.palette().primary.scale_alpha(0.14).into())
                                    }
                                    st.border = Border::default().rounded(11);
                                    st
                                })
                                .on_press(Msg::Ask(Box::new(action(login.clone())))),
                        );
                    }
                    if pair.len() == 1 {
                        cards = cards.push(space().width(Fill));
                    }
                    panel_body = panel_body.push(cards);
                }
                panel_body = panel_body.push(
                    row![
                        link(
                            Mark::Meter,
                            tr("Kuota & pemakaian"),
                            action(A::Tab(Tab::Quota))
                        ),
                        link(Mark::Access, tr("API Key"), action(A::Tab(Tab::Keys))),
                        link(Mark::MahiRouter, "MahiRouter", action(A::RouterStatus))
                    ]
                    .spacing(6),
                );
                panel_body=panel_body.push(option(tr("Hemat RAM · tidurkan agen setelah 5 menit tanpa aktivitas"),p.idle_suspend,A::IdleSuspend))
                .push(muted(tr("Otomatis aktif saat dipakai. Agen dengan percakapan yang tidak bisa dilanjutkan tetap berjalan.")).size(12));
            }
        }
        Tab::Models => {
            let mut sources = row![].spacing(6);
            for (name, source, on) in [
                (
                    tr("Lokal / kustom"),
                    A::Base("http://127.0.0.1:11434/v1".into()),
                    !s.router,
                ),
                (
                    tr("MahiRouter lokal"),
                    A::Router(false),
                    s.router && s.base.starts_with("http:"),
                ),
                (
                    tr("Langganan MahiRouter"),
                    A::Router(true),
                    s.router && s.base.starts_with("https:"),
                ),
            ] {
                sources = sources.push(
                    button(
                        row![
                            icon(
                                match source {
                                    A::Router(_) => Mark::MahiRouter,
                                    _ => Mark::Local,
                                },
                                18,
                                if on { WHITE } else { MUTED }
                            ),
                            text(name).size(13).center().width(Fill)
                        ]
                        .align_y(Center)
                        .spacing(3),
                    )
                    .on_press(action(source))
                    .padding([11, 6])
                    .width(Fill)
                    .style(move |t: &Theme, state| {
                        let mut st = quiet(state, true);
                        if on {
                            st.border.color = t.palette().primary;
                            st.background = Some(t.palette().primary.scale_alpha(0.1).into());
                        } else {
                            st.text_color = MUTED;
                        }
                        st
                    }),
                );
            }
            panel_body=panel_body.push(row![title(tr("Koneksi model"),18),space().width(Fill),link(Mark::Access,tr("API Key"),action(A::Tab(Tab::Keys))),link(Mark::Meter,tr("Kuota"),action(A::Tab(Tab::Quota))),link(Mark::Account,tr("Akun AI"),action(A::Tab(Tab::Accounts)))].align_y(Center))
                .push(sources)
                .push(option(tr("Izinkan API HTTPS sampai berganti ruang atau keluar"),p.internet,A::Internet))
                .push(muted(tr("Model menerima konteks chat atau kode saat digunakan. Server lokal juga bisa meneruskan permintaan.")).size(13))
                .push(row![icon(Mark::Router,17,MUTED),label("Base URL")].spacing(7).align_y(Center));
            if s.router {
                panel_body = panel_body.push(
                    row![
                        mono(&s.base).color(AQUA).width(Fill),
                        choose(tr("Dokumentasi"), A::RouterWebsite(false), false).width(142),
                        choose(tr("Paket di Telegram"), A::RouterWebsite(true), false).width(181)
                    ]
                    .spacing(6)
                    .align_y(Center),
                );
            } else {
                panel_body = panel_body.push(input("http://127.0.0.1:11434/v1", &s.base, A::Base));
            }
            panel_body = panel_body
                .push(label(if s.router {
                    tr("Kunci langganan MahiRouter")
                } else {
                    tr("API key · opsional untuk model lokal")
                }))
                .push(
                    input(
                        tr("Disimpan di keyring OS setelah terhubung"),
                        &s.key,
                        |v| A::Key(Hidden(Zeroizing::new(v))),
                    )
                    .secure(true),
                );
            if !s.router {
                panel_body = panel_body.push(input(
                    tr("ID model opsional · kosongkan untuk impor otomatis"),
                    &s.manual,
                    A::Manual,
                ));
            }
            panel_body = panel_body.push(
                row![
                    choose(
                        if s.router {
                            tr("Cek paket & impor model")
                        } else {
                            tr("Hubungkan & impor model")
                        },
                        A::Connect,
                        true
                    )
                    .width(255),
                    if s.router {
                        Element::from(
                            choose(tr("Cek paket saja"), A::RefreshPackage, false).width(157),
                        )
                    } else {
                        Element::from(space().width(0))
                    },
                    space().width(Fill),
                    mono(format!("{} MODEL", p.models.len())).color(AQUA)
                ]
                .spacing(8)
                .align_y(Center),
            );
            if let Some(info) = &s.status {
                let expiry = info
                    .expires_at
                    .as_deref()
                    .filter(|v| !v.is_empty())
                    .unwrap_or(tr("Tidak dicantumkan"));
                panel_body = panel_body.push(
                    container(
                        column![
                            row![
                                title(format!("MahiRouter  /  {}", info.tier), 17),
                                space().width(Fill),
                                label(&info.status).color(AQUA)
                            ],
                            muted(format!(
                                "{} token terpakai   ·   {} permintaan",
                                info.tokens_used, info.total_requests
                            )),
                            mono(match info.token_quota {
                                Some(quota) if quota > 0 => format!(
                                    "Sisa {} dari {} token",
                                    quota.saturating_sub(info.tokens_used).max(0),
                                    quota
                                ),
                                _ => tr("Batas token tidak dicantumkan").into(),
                            }),
                            mono(router_usage(info)),
                            mono(format!("Masa berlaku   {expiry}"))
                        ]
                        .spacing(8),
                    )
                    .width(Fill)
                    .padding(15)
                    .style(|_| panel(PANEL, 10.)),
                );
            }
            let mut seen = std::collections::BTreeSet::new();
            for model in &p.models {
                if p.account(model).is_some() {
                    continue;
                }
                if seen.insert(&model.endpoint) {
                    panel_body = panel_body.push(
                        row![
                            mono(&model.endpoint).width(Fill),
                            link(
                                Mark::Detach,
                                tr("Lupakan koneksi"),
                                Msg::Ask(Box::new(action(A::Forget(model.endpoint.clone()))))
                            )
                            .width(164)
                        ]
                        .align_y(Center)
                        .spacing(9),
                    );
                }
            }
            panel_body=panel_body.push(divider()).push(option(tr("Hemat token chat"),p.economy,A::Economy))
                .push(muted(tr("Aktif memakai konteks 8 KiB dan maks. 768 token per jawaban. Nonaktif memakai 64 KiB dan 2.048 token. Arsip tetap lengkap.")).size(13))
                ;
        }
        Tab::Workflow => {
            let mut limits = row![].spacing(5).align_y(Center);
            for n in 1..=mahistudio_adapters::MAX_WORKERS {
                limits = limits
                    .push(choose(&n.to_string(), A::Parallel(n), n == p.parallelism).width(42));
            }
            panel_body=panel_body
                .push(row![
                    column![label(tr("Mode kerja")),select(Kind::Intent,Some(p.mode.label())),muted(p.mode.detail()).size(13)].spacing(8).width(Fill),
                    column![label(tr("Izin agen")),select(Kind::Permission,Some(p.policy.label())),muted(p.policy.detail()).size(13)].spacing(8).width(Fill)
                ].spacing(24))
                .push(divider())
                .push(row![column![label(tr("Peninjau paralel di Turbo")),muted(tr("Anggota lain menunggu giliran.")).size(13)].spacing(4).width(Fill),limits].align_y(Center))
                .push(option(tr("Compact otomatis"),p.auto_compact,A::AutoCompact))
                .push(muted(tr("Saat konteks mencapai 80% atau 96 pesan, ringkas lokal sebelum mengirim. Jika model utama menolak karena konteks penuh, coba sekali lagi dengan riwayat lebih pendek.")).size(13))
                .push(option(tr("Sertakan riwayat saat mengirim chat"),p.share_history,A::ShareHistory))
                .push(muted(tr("Matikan agar model hanya menerima pesan dan lampiran saat ini, instruksi agen, serta diskusi tim pada giliran ini. Riwayat lokal tetap ada.")).size(13))
                .push(option(tr("Lanjutkan chat jika ada peninjau gagal"),p.continue_on_error,A::KeepGoing))
                .push(muted(tr("Commit dan pemulihan checkpoint selalu perlu konfirmasi. Setelan berlaku di ruang ini.")).size(13))
                .push(divider())
                .push(row![title(tr("Tim chat"),17),space().width(Fill),link(Mark::Plus,tr("Hubungkan model"),action(A::Tab(Tab::Models)))].align_y(Center));
            if let Some(lead) = &p.primary {
                let calls = 1 + p.partners.len() + p.partners.len().div_ceil(crate::chat::GROUP);
                panel_body = panel_body
                    .push(
                        row![
                            select(Kind::Primary, Some(&lead.id)),
                            select(Kind::Partner, Some(&p.team_label()))
                        ]
                        .spacing(14),
                    )
                    .push(
                        muted(format!(
                            "Hingga {calls} panggilan per pesan, termasuk revisi model utama."
                        ))
                        .size(13),
                    );
                for m in &p.partners {
                    panel_body = panel_body.push(
                        row![
                            icon(glyph::model(&m.id), 19, MUTED),
                            mono(p.description(m)).width(Fill),
                            link(
                                Mark::Close,
                                tr("Lepas"),
                                Msg::Chat(crate::chat::Action::Partner(Some(m.clone())))
                            )
                        ]
                        .align_y(Center)
                        .spacing(8),
                    );
                }
                if app.git && !p.partners.is_empty() {
                    panel_body = panel_body.push(link(
                        Mark::Branch,
                        tr("Buat draf tim War Room"),
                        Msg::Ask(Box::new(Msg::Team(crate::team::Action::FromChat))),
                    ));
                }
            } else {
                panel_body = panel_body.push(muted(tr(
                    "Hubungkan model lokal atau API untuk memilih anggota.",
                )));
            }
        }
        Tab::Updates => {
            use crate::updates::{self, Action as U};
            let u = &app.updater;
            let saved = u.input.trim() == u.config.source;
            let ready = saved && !u.input.is_empty() && !u.checking && !app.busy;
            panel_body = panel_body
                .push(
                    row![
                        image(app.mark.clone()).width(42),
                        column![
                            title("MahiStudio", 19),
                            muted(format!(
                                "Versi {}  ·  {}  ·  {}",
                                updates::VERSION,
                                std::env::consts::OS,
                                std::env::consts::ARCH
                            ))
                            .size(13)
                        ]
                        .spacing(4),
                        space().width(Fill),
                        btn(
                            tr("Periksa pembaruan"),
                            ready.then_some(Msg::Update(U::Check(false))),
                            false
                        )
                        .width(186)
                    ]
                    .spacing(14)
                    .align_y(Center),
                )
                .push(divider());
            if !u.status.is_empty() {
                panel_body = panel_body.push(muted(&u.status).color(WHITE));
            }
            if let Some(r) = &u.available {
                panel_body = panel_body.push(muted(r.notes())).push(
                    btn(
                        format!("Pasang {} dan buka ulang", r.version()),
                        (ready && updates::supported() && app.worker.is_none())
                            .then_some(Msg::Ask(Box::new(Msg::Update(U::Install)))),
                        true,
                    )
                    .width(294),
                );
            }
            panel_body=panel_body.push(switch(u.config.auto,tr("Perbarui otomatis saat aplikasi dibuka"),|on|Msg::Update(U::Auto(on))))
            .push(muted(tr("Berlaku untuk semua ruang. Pemasangan menunggu jika kamu sudah mulai bekerja. Riwayat dan pengaturan tetap di perangkat.")))
            .push(divider())
            .push(label(tr("Alamat rilis resmi")))
            .push(row![text_input(updates::OFFICIAL,&u.input).on_input(|s|Msg::Update(U::Source(s))).style(input_style).size(14).padding(11),
                btn(tr("Simpan"),(!saved&&!u.checking).then_some(Msg::Update(U::Save)),false).width(106)].align_y(Center).spacing(9))
            .push(muted(tr("Hanya rilis bertanda tangan MahiStudio yang bisa dipasang. Alamat ini terpisah dari server model dan tidak menerima kunci API.")).size(13));
            if !updates::supported() {
                let hint = if cfg!(target_os = "linux") {
                    tr(
                        "Untuk memasang pembaruan, jalankan bin/mahistudio dari paket Linux yang telah diekstrak.",
                    )
                } else {
                    tr("Salin aplikasi lengkap ke folder yang bisa ditulis, lalu buka kembali.")
                };
                panel_body = panel_body.push(muted(hint).color(GOLD));
            }
        }
        Tab::Look => {
            panel_body = panel_body
                .push(
                    row![
                        title(tr("Bahasa"), 18),
                        space().width(Fill),
                        container(select(Kind::Language, Some(i18n::name()))).width(238)
                    ]
                    .align_y(Center),
                )
                .push(divider());
            let mut swatches = row![].spacing(9);
            for (i, (name, color, _)) in look::COLORS.iter().copied().enumerate() {
                let current = p.color == i;
                swatches = swatches.push(
                    button(
                        column![
                            container(space())
                                .width(Fill)
                                .height(43)
                                .style(move |_| panel(color, 8.)),
                            label(tr(name)).size(12)
                        ]
                        .align_x(Center)
                        .spacing(8),
                    )
                    .padding(7)
                    .width(Fill)
                    .on_press(action(A::Color(i)))
                    .style(move |_, _| button::Style {
                        background: Some(PANEL.into()),
                        border: Border::default().rounded(12).width(1).color(if current {
                            WHITE
                        } else {
                            STROKE
                        }),
                        ..Default::default()
                    }),
                );
            }
            panel_body=panel_body.push(row![image(app.hero.clone()).width(115).height(115),
                column![title(tr("Warna studio"),21),muted(tr("Palet mengubah warna ikon, tombol, dan maskot."))].spacing(8)
            ].spacing(22).align_y(Center)).push(swatches).push(divider())
            .push(title(tr("Latar ruang"),18))
            .push(row![choose(tr("Pilih gambar atau video"),A::Picker(Pick::Wallpaper),true).width(222),choose(tr("Hapus latar"),A::ClearBg,false).width(132)].spacing(9))
            .push(mono(p.wallpaper.as_ref().map(|x|x.display().to_string()).unwrap_or_else(||"PNG  /  JPG  /  WebP  /  MP4  /  WebM  /  MKV  /  MOV".into())))
            .push(row![icon(Mark::Bolt,17,if p.saver{AQUA}else{MUTED}),option(tr("Hemat baterai · gunakan bingkai diam"),p.saver,A::Saver)].spacing(9).align_y(Center))
            .push(muted(tr("Video memakai FFmpeg tanpa suara, hingga 12 fps. Pemutaran berhenti saat jendela kehilangan fokus.")));
            #[cfg(target_os = "linux")]
            {
                panel_body=panel_body.push(divider()).push(row![option(tr("Hemat RAM · render antarmuka di CPU"),app.light_renderer,A::LightRenderer),space().width(Fill),mono(tr(&app.renderer)).size(12)].align_y(Center))
                .push(muted(tr("Berlaku setelah aplikasi dibuka kembali. Matikan untuk memilih GPU otomatis. Inferensi model tetap mengikuti pengaturan server.")).size(13));
            }
        }
        Tab::Notes => {
            panel_body=panel_body.push(title("Obsidian & Logseq",19))
            .push(muted(tr("Pilih vault Obsidian atau folder pages Logseq. Ekspor membuat berkas Markdown baru tanpa menimpa catatan lama.")))
            .push(choose(tr("Hubungkan folder catatan"),A::Picker(Pick::Notes),false).width(245))
            .push(mono(p.notes.as_ref().map(|d|d.display().to_string()).unwrap_or_else(||tr("Belum terhubung").into())))
            .push(row![choose(tr("Baca catatan"),A::Picker(Pick::Read),false).width(Fill),btn(tr("Ekspor chat ke Markdown"),(!app.chat.id.is_empty()&&p.notes.is_some()).then_some(Msg::Ask(Box::new(action(A::Export)))),true).width(Fill)].spacing(10))
            .push(muted(tr("Ekspor menyimpan salinan chat tanpa enkripsi di folder pilihanmu. Aplikasi catatan dapat menyinkronkannya ke perangkat lain.")).color(GOLD));
        }
        Tab::Mcp => {
            panel_body=panel_body.push(title(tr("MCP lokal"),19)).push(muted(tr("Streamable HTTP · sambungkan server yang kamu percaya. Aplikasi meminta daftar resource dan tool.")))
                .push(row![input("http://127.0.0.1:8000/mcp",&s.mcp_url,A::Mcp),choose(tr("Hubungkan"),A::List,true).width(144)].spacing(10));
            if let Some(c) = &s.catalog {
                panel_body = panel_body.push(label(format!(
                    "{} resource   /   {} tool",
                    c.resources.len(),
                    c.tools.len()
                )));
                for uri in &c.resources {
                    panel_body = panel_body.push(
                        choose(&format!("Baca   {uri}"), A::Read(uri.clone()), false).width(Fill),
                    );
                }
                if !c.tools.is_empty() {
                    panel_body = panel_body
                        .push(select(Kind::Tool, s.tool.as_deref()))
                        .push(input(tr("Argumen JSON"), &s.arguments, A::Args))
                        .push(option(
                            tr("Saya sudah memeriksa tool dan argumen. Tool bisa mengubah data."),
                            s.confirm,
                            A::Confirm,
                        ))
                        .push(
                            btn(
                                tr("Jalankan sekali"),
                                (s.confirm && s.tool.is_some()).then_some(action(A::Call)),
                                true,
                            )
                            .width(168),
                        );
                }
            }
        }
        Tab::Skills => {
            panel_body=panel_body.push(title(tr("Skill untuk MahiStudio Agent"),19))
            .push(muted(tr("Pilih keahlian di kolom chat. Skill tambahan hanya berupa instruksi teks.")))
            .push(row![input("https://github.com/pemilik/repo",&s.repo,A::Repo),choose(tr("Pindai GitHub"),A::Scan,true).width(148)].spacing(9))
            .push(muted(tr("Pindai mengakses GitHub. Pemeriksaan nama, tipe berkas dan pola teks dapat melewatkan ancaman. Baca sebelum impor.")).size(13).color(GOLD));
            if let Some(r) = &s.report {
                panel_body = panel_body
                    .push(label(format!(
                        "{} entri   /   {} kandidat   /   {} peringatan",
                        r.entries,
                        r.candidates.len(),
                        r.flags.len()
                    )))
                    .push(mono(format!("Revisi {}", r.revision)));
                for flag in r.flags.iter().take(20) {
                    panel_body = panel_body.push(mono(flag).color(CORAL));
                }
                if r.flags.len() > 20 {
                    panel_body =
                        panel_body.push(muted(tr("Hanya 20 peringatan pertama ditampilkan.")));
                }
                if !r.candidates.is_empty() {
                    panel_body = panel_body.push(select(Kind::Candidate, None));
                }
            }
            if let Some((skill, flags)) = &s.preview {
                panel_body = panel_body
                    .push(mono(&skill.source))
                    .push(mono(mahistudio_harness::redact(&skill.text)));
                for flag in flags {
                    panel_body = panel_body.push(label(flag).color(CORAL));
                }
                panel_body = panel_body.push(
                    btn(
                        tr("Impor teks yang sudah dibaca"),
                        flags.is_empty().then_some(action(A::Import)),
                        true,
                    )
                    .width(286),
                );
            }
            for skill in &p.custom {
                panel_body = panel_body.push(row![
                    label(&skill.name).width(Fill),
                    link(
                        Mark::Close,
                        tr("Lepas"),
                        Msg::Ask(Box::new(action(A::Remove(skill.name.clone()))))
                    )
                    .width(85)
                ]);
            }
            panel_body = panel_body
                .push(divider())
                .push(title(format!("{} skill bawaan", SKILLS.len()), 18));
            for pair in SKILLS.chunks(2) {
                let mut line = row![].spacing(10);
                for (name, _) in pair {
                    let active = p.skill == *name;
                    let mut item = row![
                        icon(glyph::skill(name), 21, if active { WHITE } else { MUTED }),
                        text(*name).size(14).width(Fill)
                    ]
                    .spacing(12)
                    .align_y(Center);
                    if active {
                        item = item.push(icon(Mark::Tick, 17, AQUA));
                    }
                    line = line.push(
                        button(item)
                            .width(Fill)
                            .padding([10, 13])
                            .on_press(Msg::Chat(crate::chat::Action::Skill(name.to_string())))
                            .style(move |t: &Theme, state| {
                                let mut st = quiet(state, true);
                                if active {
                                    st.background =
                                        Some(t.palette().primary.scale_alpha(0.14).into());
                                    st.border.color = t.palette().primary;
                                }
                                st
                            }),
                    );
                }
                panel_body = panel_body.push(line);
            }
        }
    }
    if !s.preview_note.is_empty() && matches!(s.tab, Tab::Mcp | Tab::Notes) {
        panel_body = panel_body
            .push(title(tr("Pratinjau"), 17))
            .push(mono(&s.preview_note))
            .push(choose(tr("Lampirkan ke chat"), A::Attach, true).width(190));
    }
    column![
        tabs.wrap(),
        container(
            scrollable(panel_body.padding([2, 14]))
                .id("settings-content")
                .height(Fill)
        )
        .padding(16)
        .height(Fill)
        .style(|_| panel(NAV.scale_alpha(0.62), 12.))
    ]
    .spacing(12)
    .height(Fill)
    .into()
}

fn router_usage(info: &mahistudio_adapters::conversation::SubscriptionInfo) -> String {
    let mut fields = Vec::new();
    if let Some(rpm) = info.rpm {
        fields.push(format!("{rpm} RPM"));
    }
    if let Some(limits) = &info.limits {
        for (label, current, max) in [
            (
                "sesi",
                limits.active_sessions,
                limits.max_concurrent_requests,
            ),
            (
                "perangkat 24 jam",
                limits.active_devices_24h,
                limits.max_devices_24h,
            ),
        ] {
            if let Some(n) = current {
                fields.push(match max {
                    Some(cap) => format!("{n}/{cap} {label}"),
                    None => format!("{n} {label}"),
                });
            }
        }
    }
    if fields.is_empty() {
        tr("Batas sesi belum tersedia").into()
    } else {
        fields.join("   ·   ")
    }
}

fn metric<'a>(name: &'static str, value: String) -> Element<'a, Msg> {
    container(column![muted(name).size(12), title(&value, 20)].spacing(4))
        .padding(14)
        .width(Fill)
        .style(|_| panel(PANEL, 10.))
        .into()
}
