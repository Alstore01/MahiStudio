use super::*;
use iced::widget::column;

pub(super) fn jobs(app: &Studio) -> Element<'_, Msg> {
    let waiting = app.jobs.iter().any(|j| j.status == "queued");
    let mut content = column![].spacing(12);
    if app.jobs.is_empty() {
        content = content.push(muted(tr(
            "Belum ada pekerjaan. Isi tujuan di War Room lalu pilih Antrekan.",
        )));
    }
    for job in &app.jobs {
        let (state, color) = match job.status.as_str() {
            "queued" => (tr("Menunggu"), GOLD),
            "running" => (tr("Berjalan"), AQUA),
            "succeeded" => (tr("Selesai"), AQUA),
            _ => (tr("Gagal"), CORAL),
        };
        let mut card = column![
            row![
                mono(format!("#{}", job.id)),
                title(&job.task, 17),
                space().width(Fill),
                dot(color),
                label(state).color(color)
            ]
            .spacing(10)
            .align_y(Center)
        ]
        .spacing(10);
        if job.status == "failed" {
            card = card.push(muted(&job.detail));
        }
        if let Ok(outcome) = serde_json::from_str::<serde_json::Value>(&job.detail)
            && let Ok(b) = serde_json::from_value::<Budget>(outcome["budget"].clone())
        {
            card = card.push(mono(format!(
                "{} agen   /   {} token   /   {} ronde",
                b.agents.len(),
                b.spent(),
                outcome["round"]
            )));
        }
        if job.status != "queued" {
            card = card
                .push(btn(tr("Buka tugas"), Some(Msg::Load(job.task.clone())), false).width(140));
        }
        content = content.push(
            container(card)
                .width(Fill)
                .padding(16)
                .style(|_| panel(NAV, 12.)),
        );
    }
    column![
        row![btn(tr("Proses satu"), (waiting&&app.worker.is_none()).then_some(Msg::Worker),true).width(158),
        btn(tr("+ Tugas baru"),app.vault.is_some().then_some(Msg::NewTask),false).width(146),
        space().width(Fill),mono("MAHISTUDIOD").color(AQUA)].align_y(Center).spacing(12),
        muted(tr("Proses satu menjalankan pekerjaan terdepan di latar. Kamu bisa menutup jendela setelah status berubah menjadi Berjalan. Persetujuan commit tetap manual.")),
        scrollable(content.padding([0,12])).height(Fill)
    ].spacing(15).height(Fill).into()
}
