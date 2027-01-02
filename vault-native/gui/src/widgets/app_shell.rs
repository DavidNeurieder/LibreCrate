use iced::widget::{column, row};
use iced::{Element, Length};

use crate::widgets::sidebar::{self, SidebarAction};

/// Shared authenticated application shell: permanent sidebar + main content area.
///
/// All screens render inside the same shell and share the background token and
/// spacing. `map_sidebar` adapts sidebar actions to the caller's message type.
pub fn view<'a, M: Clone + 'a>(
    sidebar: Element<'a, SidebarAction>,
    header: Option<Element<'a, M>>,
    content: Element<'a, M>,
    map_sidebar: impl Fn(SidebarAction) -> M + 'a,
) -> Element<'a, M> {
    let mut main = column![];
    if let Some(header) = header {
        main = main.push(header);
    }
    let main = iced::widget::container(main.push(content).width(Length::Fill).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|theme| {
            let t = crate::theme::tokens(theme);
            iced::widget::container::Style {
                background: Some(iced::Background::Color(t.background)),
                ..Default::default()
            }
        });

    row![sidebar.map(map_sidebar), main]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Thin horizontal divider matching the app's border token.
#[allow(dead_code)]
pub fn divider() -> Element<'static, sidebar::ShellScreen> {
    iced::widget::rule::horizontal(1.0)
        .style(|theme| {
            let t = crate::theme::tokens(theme);
            iced::widget::rule::Style {
                color: t.border,
                radius: 0.0.into(),
                fill_mode: iced::widget::rule::FillMode::Full,
                snap: false,
            }
        })
        .into()
}
