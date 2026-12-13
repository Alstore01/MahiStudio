//! Client-side frame drawn with the same strokes, spacing and palette as the studio.
use super::*;
use iced::mouse::Interaction;
use iced::widget::{column, mouse_area, stack};
use window::Direction;

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Drag,
    Size(Direction),
    Minimize,
    Maximize,
    Close,
}
pub fn run(action: Action) -> Task<Msg> {
    window::latest().and_then(move |id| match action {
        Action::Drag => window::drag(id),
        Action::Size(side) => window::drag_resize(id, side),
        Action::Minimize => window::minimize(id, true),
        Action::Maximize => window::toggle_maximize(id),
        Action::Close => window::close(id),
    })
}
fn control<'a>(mark: Mark, action: Action) -> Element<'a, Msg> {
    button(container(icon(mark, 15, WHITE)).center_x(33).center_y(25))
        .on_press(Msg::Window(action))
        .padding(1)
        .style(move |_, s| {
            let mut style = quiet(s, false);
            if matches!(action, Action::Close)
                && matches!(s, button::Status::Hovered | button::Status::Pressed)
            {
                style.background = Some(iced::color!(0xb64451).into());
            }
            style
        })
        .into()
}
fn edge<'a>(side: Direction) -> Element<'a, Msg> {
    use Direction::*;
    let (width, height, x, y, interaction) = match side {
        North => (
            Fill,
            4.into(),
            false,
            false,
            Interaction::ResizingVertically,
        ),
        South => (Fill, 4.into(), false, true, Interaction::ResizingVertically),
        West => (
            4.into(),
            Fill,
            false,
            false,
            Interaction::ResizingHorizontally,
        ),
        East => (
            4.into(),
            Fill,
            true,
            false,
            Interaction::ResizingHorizontally,
        ),
        NorthEast => (
            8.into(),
            8.into(),
            true,
            false,
            Interaction::ResizingDiagonallyUp,
        ),
        NorthWest => (
            8.into(),
            8.into(),
            false,
            false,
            Interaction::ResizingDiagonallyDown,
        ),
        SouthEast => (
            8.into(),
            8.into(),
            true,
            true,
            Interaction::ResizingDiagonallyDown,
        ),
        SouthWest => (
            8.into(),
            8.into(),
            false,
            true,
            Interaction::ResizingDiagonallyUp,
        ),
    };
    let align = |last| {
        if last {
            iced::Alignment::End
        } else {
            iced::Alignment::Start
        }
    };
    container(
        mouse_area(space().width(width).height(height))
            .on_press(Msg::Window(Action::Size(side)))
            .interaction(interaction),
    )
    .width(Fill)
    .height(Fill)
    .align_x(align(x))
    .align_y(align(y))
    .into()
}
pub fn draw<'a>(app: &'a Studio, content: Element<'a, Msg>) -> Element<'a, Msg> {
    let drag = mouse_area(
        row![image(app.mark.clone()).width(24), title("MahiStudio", 15)]
            .align_y(Center)
            .spacing(9)
            .width(Fill)
            .height(36)
            .padding([0, 13]),
    )
    .on_press(Msg::Window(Action::Drag))
    .on_double_click(Msg::Window(Action::Maximize));
    let language: Element<'_, Msg> = if app.page == Page::Chat {
        container(select(Kind::Language, Some(i18n::name())))
            .width(181)
            .into()
    } else {
        space().width(0).into()
    };
    let bar = container(
        row![
            drag,
            language,
            control(Mark::Minimize, Action::Minimize),
            control(Mark::Maximize, Action::Maximize),
            control(Mark::Close, Action::Close)
        ]
        .spacing(4)
        .align_y(Center),
    )
    .padding([2, 7])
    .width(Fill)
    .style(|_| panel(NAV, 0.));
    use Direction::*;
    let mut frame = stack![column![bar, divider(), content].width(Fill).height(Fill)];
    for side in [
        North, South, West, East, NorthWest, NorthEast, SouthEast, SouthWest,
    ] {
        frame = frame.push(edge(side));
    }
    frame.into()
}
