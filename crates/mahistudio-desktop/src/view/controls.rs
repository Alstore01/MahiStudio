use super::*;
use iced::widget::scrollable as scroll;

pub(super) fn short(s: &str, max: usize) -> String {
    let mut t = s.chars().take(max).collect::<String>();
    if t.len() < s.len() {
        t.push('…');
    }
    t
}
pub(super) fn divider<'a>() -> Element<'a, Msg> {
    container(space())
        .width(Fill)
        .height(1)
        .style(|_| panel(STROKE.scale_alpha(0.73), 0.))
        .into()
}
pub(super) fn scrollable<'a>(body: impl Into<Element<'a, Msg>>) -> scroll::Scrollable<'a, Msg> {
    scroll(body)
        .direction(scroll::Direction::Vertical(
            scroll::Scrollbar::new().width(5).scroller_width(5),
        ))
        .style(|t: &Theme, state| {
            let mut style = scroll::default(t, state);
            style.vertical_rail.background = None;
            style.vertical_rail.scroller.background = match state {
                scroll::Status::Active { .. } => STROKE,
                scroll::Status::Hovered { .. } => MUTED.scale_alpha(0.5),
                _ => t.palette().primary,
            }
            .into();
            style.vertical_rail.scroller.border = Border::default().rounded(5);
            style
        })
}
pub(super) fn clear_input(t: &Theme, s: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Border::default(),
        ..input_style(t, s)
    }
}
pub(super) fn quiet(s: button::Status, outline: bool) -> button::Style {
    let bg = match s {
        button::Status::Hovered => iced::color!(0x32353c),
        button::Status::Pressed => STROKE,
        _ if outline => PANEL,
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: if s == button::Status::Disabled {
            MUTED
        } else {
            WHITE
        },
        border: Border::default()
            .rounded(8)
            .width(if outline { 1. } else { 0. })
            .color(STROKE),
        ..Default::default()
    }
}
pub(super) fn link<'a>(mark: Mark, label: &str, msg: Msg) -> button::Button<'a, Msg> {
    button(
        row![icon(mark, 16, MUTED), text(label.to_owned()).size(13)]
            .spacing(9)
            .align_y(Center),
    )
    .on_press(msg)
    .padding([8, 10])
    .style(|_, s| quiet(s, false))
}
pub(super) fn icon_btn<'a>(mark: Mark, msg: Msg) -> button::Button<'a, Msg> {
    button(icon(mark, 17, MUTED))
        .on_press(msg)
        .padding(7)
        .style(|_, s| quiet(s, false))
}
pub(super) fn switch<'a>(
    on: bool,
    label: &'a str,
    f: impl Fn(bool) -> Msg + 'a,
) -> Element<'a, Msg> {
    let knob = container(space())
        .width(12)
        .height(12)
        .style(move |_| panel(if on { WHITE } else { MUTED }, 5.));
    let track = container(knob)
        .padding(3)
        .width(32)
        .height(18)
        .align_x(if on {
            iced::Alignment::End
        } else {
            iced::Alignment::Start
        })
        .style(move |t: &Theme| panel(if on { t.palette().primary } else { STROKE }, 7.));
    button(
        row![
            track,
            text(label).size(13).color(if on { WHITE } else { MUTED })
        ]
        .align_y(Center)
        .spacing(9),
    )
    .on_press(f(!on))
    .padding([4, 2])
    .style(|_, s| quiet(s, false))
    .into()
}
