use iced::widget::{button, column, container, row, rule, text, text_input, Button, Row, Space};
use iced::{Background, Border, Element, Length, Padding};

use crate::theme::{radius, tokens};

/// Style for a subtle, flat button (1px border, rounded, hover/pressed states).
pub fn subtle_button_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let base = button::Style {
        background: Some(Background::Color(t.surface_raised)),
        text_color: t.text,
        border: Border {
            color: t.border,
            width: 1.0,
            radius: radius::SM.into(),
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(t.card)),
            border: Border {
                color: t.border_strong,
                ..base.border
            },
            ..base
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(t.surface)),
            ..base
        },
        _ => base,
    }
}

/// A subtle, flat button with a given label.
pub fn subtle_button<'a, Message: Clone + 'a>(
    label: &'a str,
) -> Button<'a, Message, iced::Theme, iced::Renderer> {
    button(text(label))
        .padding(Padding::new(6.0).horizontal(10.0))
        .style(subtle_button_style)
}

/// Style for filter chips.
pub fn chip_style(active: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens(theme);
        let base = if active {
            button::Style {
                background: Some(Background::Color(t.accent)),
                text_color: t.accent_text,
                border: Border {
                    color: t.accent,
                    width: 1.0,
                    radius: radius::PILL.into(),
                },
                ..Default::default()
            }
        } else {
            button::Style {
                background: Some(Background::Color(t.surface_raised)),
                text_color: t.text_muted,
                border: Border {
                    color: t.border,
                    width: 1.0,
                    radius: radius::PILL.into(),
                },
                ..Default::default()
            }
        };
        match status {
            button::Status::Hovered if !active => button::Style {
                background: Some(Background::Color(t.card)),
                border: Border {
                    color: t.border_strong,
                    ..base.border
                },
                ..base
            },
            _ => base,
        }
    }
}

/// A rounded filter chip that emits `msg` when pressed.
pub fn chip<'a, Message: Clone + 'a>(
    label: impl Into<String>,
    active: bool,
    msg: Message,
) -> Button<'a, Message, iced::Theme, iced::Renderer> {
    button(text(label.into()).size(12))
        .padding(Padding::new(4.0).horizontal(10.0))
        .style(chip_style(active))
        .on_press(msg)
}

/// Style for sidebar navigation entries.
pub fn nav_item_style(active: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens(theme);
        let base = button::Style {
            background: if active {
                Some(Background::Color(t.accent_soft))
            } else {
                None
            },
            text_color: if active { t.text } else { t.text_muted },
            border: Border {
                radius: radius::MD.into(),
                ..Default::default()
            },
            ..Default::default()
        };
        match status {
            button::Status::Hovered if !active => button::Style {
                background: Some(Background::Color(t.surface_raised)),
                ..base
            },
            button::Status::Pressed => button::Style {
                background: Some(Background::Color(t.surface)),
                ..base
            },
            _ => base,
        }
    }
}

/// A full-width sidebar entry with an optional count badge.
pub fn nav_item<'a, Message: Clone + 'a>(
    label: impl Into<String>,
    count: Option<usize>,
    active: bool,
    msg: Message,
) -> Button<'a, Message, iced::Theme, iced::Renderer> {
    let mut content = Row::new()
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .push(text(label.into()).size(13));
    content = content.push(Space::new().width(Length::Fill));
    if let Some(count) = count {
        content = content.push(text(count.to_string()).size(11));
    }
    button(content)
        .width(Length::Fill)
        .padding(Padding::new(6.0).horizontal(8.0))
        .style(nav_item_style(active))
        .on_press(msg)
}

/// Styling for a card container with border, rounded corners, and background.
pub fn card_style() -> impl Fn(&iced::Theme) -> container::Style {
    selectable_card_style(false)
}

/// Card styling that highlights the border when the item is selected.
pub fn selectable_card_style(selected: bool) -> impl Fn(&iced::Theme) -> container::Style {
    move |theme| {
        let t = tokens(theme);
        container::Style {
            background: Some(Background::Color(t.card)),
            border: Border {
                color: if selected { t.accent } else { t.border },
                width: if selected { 2.0 } else { 1.0 },
                radius: radius::MD.into(),
            },
            ..Default::default()
        }
    }
}

/// Styling for the sidebar surface.
pub fn sidebar_style() -> impl Fn(&iced::Theme) -> container::Style {
    |theme| {
        let t = tokens(theme);
        container::Style {
            background: Some(Background::Color(t.surface)),
            border: Border {
                color: t.border,
                width: 0.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Format a Unix timestamp as a short relative age ("3h ago").
pub fn format_relative_timestamp(ts: i64) -> String {
    if ts <= 0 {
        return "Never".into();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let diff = (now - ts) / 1000;
    if diff < 0 {
        return "Just now".into();
    }
    if diff < 60 {
        format!("{diff}s ago")
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86400 {
        format!("{}h ago", diff / 3600)
    } else if diff < 604800 {
        format!("{}d ago", diff / 86400)
    } else {
        format!("{}w ago", diff / 604800)
    }
}

/// Text in the muted colour, for secondary metadata.
pub fn muted<'a>(label: impl Into<String>) -> iced::widget::Text<'a, iced::Theme, iced::Renderer> {
    text(label.into())
        .size(12)
        .style(|theme: &iced::Theme| iced::widget::text::Style {
            color: Some(tokens(theme).text_muted),
        })
}

/// A small uppercase section heading used in the sidebar and panels.
pub fn section_label<'a>(label: &'a str) -> iced::widget::Text<'a, iced::Theme, iced::Renderer> {
    text(label)
        .size(10)
        .style(|theme: &iced::Theme| iced::widget::text::Style {
            color: Some(tokens(theme).text_faint),
        })
}

/// Elevated bar with a 1px bottom rule, matching the navbar's look.
pub fn elevated_bar<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![
        container(content.into())
            .width(Length::Fill)
            .style(|theme| {
                let t = tokens(theme);
                container::Style {
                    background: Some(Background::Color(t.surface)),
                    ..Default::default()
                }
            }),
        rule::horizontal(1.0).style(|theme| {
            let t = tokens(theme);
            rule::Style {
                color: t.border,
                radius: 0.0.into(),
                fill_mode: rule::FillMode::Full,
                snap: false,
            }
        }),
    ]
    .width(Length::Fill)
    .spacing(0)
    .into()
}

/// Navigation bar with optional back button, screen title, and subtitle.
pub fn navbar<'a, Message: 'a + Clone>(
    title: &'a str,
    subtitle: Option<String>,
    on_back: Option<Message>,
) -> Element<'a, Message> {
    let back: iced::Element<'a, Message> = if let Some(msg) = on_back {
        button(
            row![text("←").size(16), text("Back").size(13),]
                .spacing(4)
                .align_y(iced::Alignment::Center),
        )
        .on_press(msg)
        .padding(Padding::new(6.0).horizontal(10.0))
        .style(subtle_button_style)
        .into()
    } else {
        row![].into()
    };

    let mut title_col = column![text(title)
        .size(19)
        .font(iced::Font {
            weight: iced::font::Weight::Bold,
            ..iced::Font::DEFAULT
        })
        .wrapping(iced::widget::text::Wrapping::None),]
    .spacing(2);
    if let Some(sub) = subtitle {
        title_col = title_col.push(muted(sub).size(12));
    }

    column![
        container(
            row![back, title_col]
                .spacing(12)
                .align_y(iced::Alignment::Center)
                .padding(Padding::new(12.0).left(16.0).right(16.0))
                .width(Length::Fill),
        )
        .width(Length::Fill)
        .style(|theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(Background::Color(t.surface)),
                ..Default::default()
            }
        }),
        rule::horizontal(1.0).style(|theme| {
            let t = tokens(theme);
            rule::Style {
                color: t.border,
                radius: 0.0.into(),
                fill_mode: rule::FillMode::Full,
                snap: false,
            }
        }),
    ]
    .width(Length::Fill)
    .spacing(0)
    .into()
}

/// A password input field with a show/hide toggle button.
pub fn secure_field<'a, Message: Clone + 'a>(
    placeholder: &'a str,
    value: &'a str,
    show: bool,
    on_input: impl Fn(String) -> Message + 'a,
    on_toggle: Message,
    on_submit: Option<Message>,
) -> Element<'a, Message> {
    secure_field_id(
        placeholder,
        value,
        show,
        on_input,
        on_toggle,
        on_submit,
        None,
    )
}

/// A password input field with a show/hide toggle button and optional input ID.
pub fn secure_field_id<'a, Message: Clone + 'a>(
    placeholder: &'a str,
    value: &'a str,
    show: bool,
    on_input: impl Fn(String) -> Message + 'a,
    on_toggle: Message,
    on_submit: Option<Message>,
    id: Option<iced::widget::Id>,
) -> Element<'a, Message> {
    let label = if show { "Hide" } else { "Show" };
    let mut input = text_input(placeholder, value)
        .secure(!show)
        .on_input(on_input)
        .on_submit_maybe(on_submit)
        .width(Length::Fill);
    if let Some(id) = id {
        input = input.id(id);
    }
    row![
        input,
        button(text(label).size(12))
            .on_press(on_toggle)
            .padding(Padding::new(6.0).horizontal(10.0))
            .style(|theme: &iced::Theme, _status| {
                let t = tokens(theme);
                button::Style {
                    background: None,
                    text_color: t.accent,
                    border: Border {
                        color: t.accent,
                        width: 1.0,
                        radius: radius::SM.into(),
                    },
                    ..Default::default()
                }
            }),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center)
    .into()
}

/// A centred empty/placeholder message.
pub fn empty_state<'a, Message: 'a>(title: &'a str, hint: &'a str) -> Element<'a, Message> {
    container(
        column![text(title).size(18), muted(hint).size(13)]
            .spacing(8)
            .align_x(iced::Alignment::Center),
    )
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// A thin progress bar (0.0..=1.0) rendered with theme-aware colours.
pub fn progress_bar<'a, Message: 'a>(progress: f32) -> Element<'a, Message> {
    iced::widget::progress_bar(0.0..=1.0, progress.clamp(0.0, 1.0))
        .girth(4.0)
        .style(|theme| {
            let t = tokens(theme);
            iced::widget::progress_bar::Style {
                background: Background::Color(t.progress_track),
                bar: Background::Color(t.accent),
                border: Border {
                    radius: radius::PILL.into(),
                    ..Default::default()
                },
            }
        })
        .into()
}
