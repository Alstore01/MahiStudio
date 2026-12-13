use super::*;
use crate::quotas::{Line, countdown, percent};
use crate::settings::Settings;
use iced::widget::{column, progress_bar};

fn color(n: u8) -> Color {
    if n <= 10 {
        CORAL
    } else if n <= 20 {
        GOLD
    } else {
        AQUA
    }
}
fn bar<'a>(value: u8) -> Element<'a, Msg> {
    progress_bar(0.0..=100., value as f32)
        .girth(5)
        .style(move |_| progress_bar::Style {
            background: STROKE.into(),
            bar: color(value).into(),
            border: Border::default().rounded(4.),
        })
        .into()
}
fn gauge<'a>(
    name: impl Into<String>,
    remaining: u8,
    detail: impl Into<String>,
) -> Element<'a, Msg> {
    column![
        row![
            muted(name).size(13).width(Fill),
            mono(format!("{remaining}% sisa"))
                .color(color(remaining))
                .size(13)
        ]
        .align_y(Center),
        bar(remaining),
        muted(detail).size(12)
    ]
    .spacing(5)
    .into()
}
fn card(s: &Settings, line: &Line, can_sync: bool) -> Element<'static, Msg> {
    let p = &s.prefs;
    let d = &s.dashboard;
    let key = &line.key;
    let expanded = d.selected.as_ref() == Some(key);
    let logo = if let Some(a) = line.agent {
        glyph::agent(a)
    } else if let Some(a) = line.service {
        glyph::service(a)
    } else if line.status == "Lokal" {
        Mark::Local
    } else {
        glyph::brand(&line.name).unwrap_or(Mark::Cloud)
    };
    let totals = format!(
        "{} panggilan  ·  {}",
        line.calls,
        line.tokens
            .map_or_else(|| "token tidak dilaporkan".into(), |n| format!("{n} token"))
    );
    let credits = s
        .usage
        .iter()
        .filter(|m| m.provider == *key)
        .filter_map(|m| m.credits)
        .reduce(|a, b| a + b);
    let totals = credits.map_or_else(
        || totals.clone(),
        |n| format!("{totals}  ·  {n:.3} kredit terpakai"),
    );
    let mut header = row![
        icon(logo, 26, WHITE),
        column![
            row![
                title(short(&line.name, 32), 15),
                muted(line.status)
                    .size(12)
                    .color(if line.status == "Aktif" { AQUA } else { MUTED })
            ]
            .spacing(10)
            .align_y(Center),
            muted(totals).size(12)
        ]
        .spacing(4)
        .width(Fill)
    ]
    .spacing(9)
    .align_y(Center);
    if line.low {
        header = header.push(muted(tr("Menipis")).size(12).color(GOLD));
    }
    if can_sync {
        header = header.push(icon_btn(
            Mark::Refresh,
            action(A::RefreshQuota(Some(key.clone()))),
        ));
    }
    header = header.push(link(
        if expanded { Mark::Up } else { Mark::Cog },
        if expanded { tr("Tutup") } else { tr("Kelola") },
        action(A::SelectQuota(key.clone())),
    ));
    let mut body = column![header].spacing(10);
    if let Some(snap) = p.reports.get(key) {
        let detail = format!("Penyedia  ·  {}", snap.date);
        body = if let Some(per) = snap.reading.percent {
            body.push(gauge(&snap.reading.label, per, detail))
        } else {
            body.push(label(&snap.reading.label).size(14))
                .push(muted(detail).size(12))
        };
    }
    if d.errors.contains(key) {
        body = body.push(
            muted(tr(
                "Sinkronisasi gagal. Periksa koneksi atau izin akun. Data lama tetap ditampilkan.",
            ))
            .color(GOLD)
            .size(12),
        );
    }
    let mut measured = p.reports.contains_key(key);
    for r in d.state.rates.iter().filter(|r| r.provider == *key) {
        measured = true;
        let expired = r.reset.is_some_and(|t| t <= d.state.now);
        let info = format!(
            "Batas API · {} dari {} {} tersisa",
            r.remaining, r.total, r.unit
        );
        let detail = r
            .reset
            .map(|t| countdown(t, d.state.now))
            .unwrap_or_else(|| {
                format!(
                    "Terakhir terukur {} mnt lalu · waktu reset tidak dilaporkan",
                    (d.state.now - r.updated).max(0) / 60
                )
            });
        body = if expired {
            body.push(muted(format!("Batas {} API · {detail}", r.unit)).size(12))
        } else {
            body.push(gauge(info, percent(r.remaining, r.total), detail))
        };
    }
    for n in p.notes_quota.iter().filter(|n| n.provider == *key) {
        measured = true;
        let reset = n
            .reset
            .map(|t| format!(" · {}", countdown(t, d.state.now)))
            .unwrap_or_default();
        let detail = format!("Manual · {}{reset}", n.date);
        if n.reset.is_some_and(|t| t <= d.state.now) {
            body = body.push(muted(format!("{} · {detail}", n.group)).size(12));
        } else {
            body = body.push(gauge(&n.group, n.percent, detail));
        }
    }
    if !measured {
        let status = if can_sync {
            tr("Saldo belum disinkronkan")
        } else if line.status == "Lokal" {
            tr("Kuota server lokal tidak dilaporkan")
        } else {
            tr("Sisa paket tidak dilaporkan penyedia")
        };
        body = body.push(muted(status).size(12));
    }
    if line.cap > 0 {
        let cap = i64::from(line.cap);
        body = body.push(gauge(
            format!(
                "Batas lokal · {} dari {cap} panggilan hari ini",
                line.used_today
            ),
            percent(cap - line.used_today, cap),
            countdown(d.state.midnight, d.state.now),
        ));
    }
    if expanded {
        for m in s.usage.iter().filter(|m| m.provider == *key) {
            let tokens = if m.measured > 0 {
                format!("{} token", m.tokens)
            } else {
                "—".into()
            };
            body = body.push(
                row![
                    icon(glyph::model(&m.model), 17, MUTED),
                    label(short(&m.model, 31)).size(13).width(Fill),
                    muted(format!("{} / {} berhasil", m.answered, m.calls)).size(12),
                    mono(tokens).size(12)
                ]
                .spacing(12)
                .align_y(Center),
            );
        }
    }
    container(body)
        .padding(15)
        .width(Fill)
        .style(|_| panel(PANEL, 12.))
        .into()
}

fn controls<'a>(s: &'a Settings, key: &str) -> Element<'a, Msg> {
    let mut group = column![
        row![
            label(tr("Batas harian lokal akun")).width(Fill),
            container(input("0 = bebas", &s.dashboard.cap, A::Cap)).width(126),
            choose(tr("Simpan"), A::StoreCap, false).width(95)
        ]
        .align_y(Center)
        .spacing(7),
        divider(),
        label(tr("Catat sisa kuota")),
        muted(tr(
            "Isi nama kelompok yang sama untuk memperbarui. Waktu reset opsional dalam menit."
        ))
        .size(12)
    ]
    .spacing(9);
    for n in s.prefs.notes_quota.iter().filter(|n| n.provider == key) {
        group = group.push(
            row![
                label(&n.group).size(13).width(Fill),
                mono(format!("{}%", n.percent)).size(12),
                icon_btn(Mark::Edit, action(A::EditNote(n.group.clone()))),
                icon_btn(Mark::Close, action(A::RemoveReading(n.group.clone())))
            ]
            .spacing(8)
            .align_y(Center),
        );
    }
    group = group.push(
        row![
            input(tr("Kelompok model"), &s.group_input, A::Group),
            container(input(tr("Sisa %"), &s.remaining_input, A::Remaining)).width(85),
            container(input(tr("Reset mnt"), &s.dashboard.reset, A::ResetAfter)).width(112),
            choose(tr("Catat"), A::SaveReading, false).width(82)
        ]
        .align_y(Center)
        .spacing(6),
    );
    if key == Agent::Copilot.label() && s.agents.contains_key(&Agent::Copilot) {
        group = group.push(link(
            Mark::Copilot,
            tr("Periksa sesi lewat /usage"),
            action(A::CopilotUsage),
        ));
        if let Some(report) = &s.dashboard.copilot {
            group = group.push(muted(report).size(13));
        }
    } else if key == Agent::CodeBuddy.label() || key == Agent::CodeBuddyCn.label() {
        group = group.push(link(
            Mark::CodeBuddy,
            tr("Buka CodeBuddy · Profil → Usage"),
            action(A::CodeBuddyUsage(key == Agent::CodeBuddyCn.label())),
        ));
    } else if key == "Antigravity" {
        group = group.push(link(
            Mark::Relay,
            tr("Lihat Settings → Models di Antigravity"),
            Msg::Ask(Box::new(action(A::Antigravity))),
        ));
    } else if let Some(a) = s.prefs.profiles.iter().find(|a| a.meter_key() == key) {
        group = group.push(link(
            Mark::Relay,
            tr("Buka pemakaian di penyedia"),
            action(A::Usage(a.service)),
        ));
    } else if key == "mahirouter.cv" || key == "127.0.0.1:20800" {
        group = group.push(link(
            Mark::MahiRouter,
            tr("Kelola langganan"),
            action(A::RouterStatus),
        ));
    }
    container(group).padding([9, 15]).width(Fill).into()
}

pub(super) fn dashboard(s: &Settings) -> Element<'_, Msg> {
    let p = &s.prefs;
    let d = &s.dashboard;
    let rows = s.lines();
    let low = rows.iter().filter(|l| l.low).count();
    let targets = quotas::targets(p);
    let calls: i64 = s.usage.iter().map(|u| u.calls).sum();
    let reported: i64 = s.usage.iter().map(|u| u.measured).sum();
    let tokens: i64 = s.usage.iter().map(|u| u.tokens).sum();
    let mut periods = row![].spacing(5).align_y(Center);
    for (days, name) in [(1, tr("Hari ini")), (7, tr("7 hari")), (30, tr("30 hari"))] {
        periods = periods.push(choose(name, A::Period(days), s.days == days).width(82));
    }
    let mut body = column![
        row![
            title(tr("Kuota & pemakaian"), 19),
            space().width(Fill),
            link(Mark::Access, tr("API Key"), action(A::Tab(Tab::Keys))),
            link(Mark::Account, tr("Akun AI"), action(A::Tab(Tab::Accounts))),
            link(
                Mark::Refresh,
                tr("Sinkronkan"),
                action(A::RefreshQuota(None))
            )
        ]
        .align_y(Center),
        periods
            .push(space().width(Fill))
            .push(muted(&s.usage_date).size(12)),
        row![
            metric(tr("Panggilan"), calls.to_string()),
            metric(
                tr("Token dilaporkan"),
                if reported > 0 {
                    tokens.to_string()
                } else {
                    "—".into()
                }
            ),
            metric(tr("Sisa ≤ 20%"), format!("{low} koneksi"))
        ]
        .spacing(9),
        row![
            input(tr("Cari akun atau penyedia"), &d.query, A::QuotaFilter),
            choose(tr("Semua"), A::QuotaLow(false), !d.low).width(86),
            choose(tr("Menipis"), A::QuotaLow(true), d.low).width(90)
        ]
        .spacing(7)
        .align_y(Center)
    ]
    .spacing(11);
    let mut count = 0;
    for line in &rows {
        if d.low && !line.low
            || !format!("{} {}", line.key, line.name)
                .to_lowercase()
                .contains(&d.query.to_lowercase())
        {
            continue;
        }
        count += 1;
        body = body.push(card(s, line, targets.contains_key(&line.key)));
        if d.selected.as_ref() == Some(&line.key) {
            body = body.push(controls(s, &line.key));
        }
    }
    if count == 0 {
        body = body.push(
            muted(if rows.is_empty() {
                tr("Tambahkan akun atau API key untuk melihat kuota.")
            } else if d.low {
                tr("Tidak ada akun yang diketahui menipis.")
            } else {
                tr("Akun tidak ditemukan.")
            })
            .size(14),
        );
    }
    let today: i64 = d.state.today.iter().map(|m| m.calls).sum();
    let left = if p.daily_limit == 0 {
        tr("Tanpa batas").into()
    } else {
        format!(
            "Sisa {} dari {}",
            (i64::from(p.daily_limit) - today).max(0),
            p.daily_limit
        )
    };
    body = body.push(divider()).push(
        row![
            column![
                label(tr("Batas harian ruang ini")),
                muted(format!(
                    "{left} · {}",
                    countdown(d.state.midnight, d.state.now)
                ))
                .size(12)
            ]
            .spacing(4)
            .width(Fill),
            container(input("0 = bebas", &s.limit_input, A::Limit)).width(120),
            choose(tr("Simpan"), A::StoreLimit, false).width(98)
        ]
        .align_y(Center)
        .spacing(8),
    );
    if p.daily_limit > 0 {
        body = body.push(bar(percent(
            i64::from(p.daily_limit) - today,
            p.daily_limit.into(),
        )));
    }
    body=body.push(muted(tr("Periode berlaku untuk panggilan dan token lokal. Percobaan gagal tetap dihitung. Angka kuota mengikuti sumber dan waktu pengukuran masing-masing.")).size(12))
        .push(option(tr("Sinkronkan saldo tiap 5 menit saat panel terbuka"),p.auto_quota,A::AutoQuota))
        .push(muted(tr("Perlu izin jaringan. Mendukung kunci OpenRouter, MahiRouter, dan DeepSeek. Batas API mengikuti respons model jika tersedia.")).size(12));
    body.into()
}
