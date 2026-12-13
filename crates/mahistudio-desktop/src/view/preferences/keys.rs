use super::*;
use crate::settings::{
    Settings,
    catalog::{self, Preset},
};
use iced::widget::column;
fn logo(provider: Preset) -> Mark {
    glyph::brand(provider.name).unwrap_or(Mark::Provider)
}
pub(super) fn panel_keys(s: &Settings) -> Element<'_, Msg> {
    let p = &s.prefs;
    if let Some(provider) = s.api.selected {
        let count = provider.count(p);
        let router = provider.base == mahistudio_adapters::conversation::MAHI_CLOUD;
        let pinned = p.pins.contains(provider.base);
        let builtin = s.api.builtin && count == 0 && !router;
        let mut body = column![
            row![
                link(Mark::Swap, tr("Ganti penyedia"), action(A::PickKey(None))),
                space().width(Fill),
                link(
                    if pinned { Mark::Unpin } else { Mark::Pin },
                    if pinned {
                        tr("Lepas pin")
                    } else {
                        tr("Sematkan")
                    },
                    action(A::PinApi(provider))
                ),
                link(Mark::Meter, tr("Kuota"), action(A::Tab(Tab::Quota)))
            ]
            .align_y(Center),
            row![
                icon(logo(provider), 34, WHITE),
                column![
                    title(provider.name, 19),
                    mono(provider.base).color(AQUA).size(13)
                ]
                .spacing(5)
                .width(Fill),
                link(
                    Mark::Arrow,
                    if router {
                        tr("Dokumentasi")
                    } else {
                        tr("Portal API")
                    },
                    action(A::ProviderSite(provider))
                )
            ]
            .spacing(12)
            .align_y(Center),
            divider(),
            label(if count > 0 {
                tr("Ganti API key")
            } else if router {
                tr("Kunci langganan MahiRouter")
            } else {
                "API key"
            }),
            input(
                if count > 0 {
                    tr("Kosongkan untuk memakai kunci yang tersimpan")
                } else {
                    tr("Tempel API key di sini")
                },
                &s.key,
                |v| A::Key(Hidden(Zeroizing::new(v)))
            )
            .secure(true)
            .on_submit(action(A::Connect)),
            muted(tr(
                "Kunci tersimpan di keyring perangkat. Biaya dan akses model mengikuti penyedia."
            ))
            .size(13),
            muted(if p.internet {
                tr("Koneksi eksternal aktif di ruang ini.")
            } else {
                tr("Tindakan ini mengizinkan koneksi eksternal sampai berganti ruang atau keluar.")
            })
            .size(13),
            row![
                choose(
                    if builtin {
                        if p.internet {
                            tr("Simpan tanpa uji")
                        } else {
                            tr("Izinkan & simpan tanpa uji")
                        }
                    } else if !p.internet {
                        tr("Izinkan & impor model")
                    } else if count > 0 && s.key.is_empty() {
                        tr("Sinkronkan model")
                    } else {
                        tr("Hubungkan & impor model")
                    },
                    A::Connect,
                    true
                )
                .width(245),
                space().width(Fill),
                if router {
                    link(
                        Mark::Arrow,
                        tr("Paket di Telegram"),
                        action(A::RouterWebsite(true)),
                    )
                } else {
                    link(
                        Mark::Edit,
                        tr("Isi ID model manual"),
                        action(A::CustomBase(Some(provider))),
                    )
                }
            ]
            .align_y(Center)
        ]
        .spacing(15);
        if count == 0 && !router {
            body = body.push(divider()).push(option(
                tr("Gunakan daftar bawaan jika impor gagal"),
                builtin,
                A::Builtin,
            ));
            if builtin {
                body=body.push(muted(tr("Lewati impor dan simpan kunci tanpa verifikasi. ID model berikut bisa berubah atau tidak tersedia di paketmu.")).size(13).color(GOLD)).push(mono(provider.ids().join("  ·  ")).size(12));
            } else {
                body=body.push(muted(tr("Impor otomatis membaca katalog penyedia. Beberapa katalog bisa diakses publik. Kunci baru teruji saat chat berhasil.")).size(12));
            }
        }
        if count > 0 {
            body = body
                .push(divider())
                .push(
                    row![
                        icon(Mark::Tick, 18, AQUA),
                        label(format!("{count} model tersimpan"))
                            .color(AQUA)
                            .width(Fill),
                        link(
                            Mark::Detach,
                            tr("Lupakan koneksi"),
                            Msg::Ask(Box::new(action(A::Forget(provider.endpoint()))))
                        )
                    ]
                    .spacing(8)
                    .align_y(Center),
                )
                .push(
                    muted(tr(
                        "Pilih model di menu chat untuk dipakai sendiri atau bersama model lain.",
                    ))
                    .size(13),
                );
        }
        return body.into();
    }
    let mut connected = std::collections::BTreeSet::new();
    for m in &p.models {
        if m.key.is_some() {
            connected.insert(m.endpoint.as_str());
        }
    }
    let mut items: Vec<_> = catalog::ALL
        .iter()
        .copied()
        .filter(|a| a.matches(&s.api.query))
        .map(|a| (a, connected.contains(a.endpoint().as_str())))
        .filter(|(_, on)| !s.api.saved_only || *on)
        .collect();
    items.sort_by_key(|(a, on)| (!p.pins.contains(a.base), !*on));
    const PER_PAGE: usize = 21;
    let pages = items.len().div_ceil(PER_PAGE);
    let page = s.api.page.min(pages.saturating_sub(1));
    let mut pager = row![].spacing(4);
    for n in 0..pages {
        pager = pager.push(choose(&(n + 1).to_string(), A::KeyPage(n), page == n).width(34));
    }
    let mut body = column![
        row![
            title(tr("API Key"), 19),
            space().width(Fill),
            link(Mark::Account, tr("Akun AI"), action(A::Tab(Tab::Accounts))),
            link(Mark::Meter, tr("Kuota"), action(A::Tab(Tab::Quota))),
            link(Mark::Plus, tr("URL kustom"), action(A::CustomBase(None)))
        ]
        .align_y(Center),
        muted(format!(
            "{} preset dengan Base URL bawaan. Pilih penyedia, lalu masukkan API key.",
            catalog::ALL.len()
        ))
        .size(13),
        row![
            input(
                tr("Cari penyedia, model, atau domain"),
                &s.api.query,
                A::FilterKeys
            ),
            choose(tr("Semua"), A::SavedKeys(false), !s.api.saved_only).width(80),
            choose(tr("Tersimpan"), A::SavedKeys(true), s.api.saved_only).width(103),
            pager
        ]
        .spacing(7)
        .align_y(Center)
    ]
    .spacing(10);
    if items.is_empty() {
        body = body.push(muted(if s.api.saved_only {
            tr("Belum ada kunci tersimpan yang cocok.")
        } else {
            tr("Tidak ada hasil. Gunakan URL kustom untuk API yang kompatibel.")
        }));
    }
    for group in items.chunks(PER_PAGE).nth(page).unwrap_or(&[]).chunks(3) {
        let mut line = row![].spacing(9);
        for &(item, saved) in group {
            let pinned = p.pins.contains(item.base);
            line = line.push(
                button(
                    row![
                        icon(logo(item), 23, WHITE),
                        title(item.name, 14).width(Fill),
                        icon(
                            if pinned {
                                Mark::Pin
                            } else if saved {
                                Mark::Tick
                            } else {
                                Mark::Plus
                            },
                            14,
                            if pinned {
                                GOLD
                            } else if saved {
                                AQUA
                            } else {
                                MUTED
                            }
                        )
                    ]
                    .spacing(9)
                    .align_y(Center),
                )
                .on_press(action(A::PickKey(Some(item))))
                .width(Fill)
                .padding([10, 12])
                .style(move |theme: &Theme, status| {
                    let mut st = quiet(status, false);
                    let hover = status != button::Status::Active;
                    st.background = Some(
                        if hover {
                            theme.palette().primary.scale_alpha(0.18)
                        } else {
                            PANEL
                        }
                        .into(),
                    );
                    st.border = Border::default().rounded(9.).width(1.).color(if hover {
                        theme.palette().primary
                    } else if saved {
                        AQUA.scale_alpha(0.5)
                    } else {
                        PANEL
                    });
                    st
                }),
            );
        }
        for _ in group.len()..3 {
            line = line.push(space().width(Fill));
        }
        body = body.push(line);
    }
    body.into()
}
#[cfg(test)]
#[test]
fn every_preset_has_a_brand() {
    for p in catalog::ALL {
        assert_ne!(logo(*p), Mark::Provider, "{}", p.name);
    }
}
