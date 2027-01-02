// Shared widget library: some helpers are introduced ahead of later UI slices.
#![allow(dead_code)]

use iced::widget::{
    button, column, container, row, rule, text, text_input, tooltip, Button, Column, Row, Space,
};
use iced::{Background, Border, Element, Length, Padding};

use crate::theme::{control, radius, spacing, tokens, typography};

/// Style for a subtle, flat button (1px border, rounded, hover/pressed/focused states).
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
        button::Status::Disabled => button::Style {
            text_color: t.text_faint,
            ..base
        },
        _ => base,
    }
}

/// Style for the primary action in a screen (e.g. Import).
pub fn primary_button_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let base = button::Style {
        background: Some(Background::Color(t.accent)),
        text_color: t.accent_text,
        border: Border {
            color: t.accent,
            width: 1.0,
            radius: radius::SM.into(),
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            border: Border {
                color: t.focus,
                width: 2.0,
                ..base.border
            },
            ..base
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(t.accent_soft)),
            ..base
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(t.surface_raised)),
            text_color: t.text_faint,
            border: Border {
                color: t.border,
                ..base.border
            },
            ..base
        },
        _ => base,
    }
}

/// Style for destructive actions (e.g. Delete confirmation).
pub fn danger_button_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let base = button::Style {
        background: Some(Background::Color(t.danger)),
        text_color: t.accent_text,
        border: Border {
            color: t.danger,
            width: 1.0,
            radius: radius::SM.into(),
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            border: Border {
                color: t.text,
                width: 2.0,
                ..base.border
            },
            ..base
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(t.surface_raised)),
            text_color: t.danger,
            ..base
        },
        _ => base,
    }
}

/// Borderless button style for inline/icon actions.
pub fn borderless_button_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    button::Style {
        background: if matches!(status, button::Status::Hovered) {
            Some(Background::Color(t.surface_raised))
        } else {
            None
        },
        text_color: match status {
            button::Status::Disabled => t.text_faint,
            _ => t.text_muted,
        },
        border: Border {
            color: if matches!(status, button::Status::Hovered) {
                t.border
            } else {
                with_alpha(t.border, 0.0)
            },
            width: 1.0,
            radius: radius::SM.into(),
        },
        ..Default::default()
    }
}

/// Theme-aware text input style with a visible focus indicator.
pub fn text_input_style(theme: &iced::Theme, status: text_input::Status) -> text_input::Style {
    let t = tokens(theme);
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(t.surface_raised),
        border: Border {
            color: if focused { t.focus } else { t.border },
            width: if focused { 2.0 } else { 1.0 },
            radius: radius::SM.into(),
        },
        icon: t.text_faint,
        placeholder: t.text_faint,
        value: t.text,
        selection: t.accent_soft,
    }
}

/// A standard-height text input with consistent styling.
pub fn styled_input<'a, Message: Clone + 'a>(
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> iced::widget::TextInput<'a, Message, iced::Theme, iced::Renderer> {
    text_input(placeholder, value)
        .on_input(on_input)
        .padding(Padding::new(spacing::XS).horizontal(spacing::SM))
        .style(text_input_style)
}

/// A subtle, flat button with a given label.
pub fn subtle_button<'a, Message: Clone + 'a>(
    label: &'a str,
) -> Button<'a, Message, iced::Theme, iced::Renderer> {
    button(text(label))
        .padding(Padding::new(6.0).horizontal(10.0))
        .style(subtle_button_style)
}

/// The primary action button for a screen.
pub fn primary_button<'a, Message: Clone + 'a>(
    label: &'a str,
    msg: Message,
) -> Button<'a, Message, iced::Theme, iced::Renderer> {
    button(text(label))
        .padding(Padding::new(8.0).horizontal(spacing::MD))
        .style(primary_button_style)
        .on_press(msg)
}

/// A destructive action button with token-based styling.
pub fn danger_button<'a, Message: Clone + 'a>(
    label: &'a str,
    msg: Message,
) -> Button<'a, Message, iced::Theme, iced::Renderer> {
    button(text(label))
        .padding(Padding::new(8.0).horizontal(spacing::MD))
        .style(danger_button_style)
        .on_press(msg)
}

/// An icon-only action with a hover state and an accessible tooltip.
pub fn icon_button<'a, Message: Clone + 'a>(
    label: impl Into<String>,
    glyph: &'static str,
    size: f32,
    color: Option<iced::Color>,
    msg: Message,
) -> Element<'a, Message> {
    if let Some(color) = color {
        icon_button_themed(label, glyph, size, move |_| color, msg)
    } else {
        icon_button_themed(label, glyph, size, |theme| tokens(theme).text_muted, msg)
    }
}

/// An icon-only action whose glyph colour is resolved from the active theme.
pub fn icon_button_themed<'a, Message: Clone + 'a>(
    label: impl Into<String>,
    glyph: &'static str,
    size: f32,
    color: impl Fn(&iced::Theme) -> iced::Color + 'a,
    msg: Message,
) -> Element<'a, Message> {
    let label = label.into();
    let content =
        text(glyph)
            .size(size)
            .style(move |theme: &iced::Theme| iced::widget::text::Style {
                color: Some(color(theme)),
            });
    tooltip(
        button(content)
            .padding(Padding::new(spacing::XXS).horizontal(spacing::SM))
            .style(borderless_button_style)
            .on_press(msg),
        text(label.clone()).size(typography::META),
        tooltip::Position::Bottom,
    )
    .style(|theme| container::Style {
        background: Some(Background::Color(tokens(theme).surface_raised)),
        border: Border {
            color: tokens(theme).border,
            width: 1.0,
            radius: radius::SM.into(),
        },
        ..Default::default()
    })
    .into()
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
    button(text(label.into()).size(typography::SECONDARY))
        .padding(Padding::new(spacing::XXS).horizontal(spacing::SM))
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
                color: if active {
                    t.accent
                } else {
                    with_alpha(t.border, 0.0)
                },
                width: if active { 1.0 } else { 0.0 },
                radius: radius::SM.into(),
            },
            ..Default::default()
        };
        match status {
            button::Status::Hovered if !active => button::Style {
                background: Some(Background::Color(t.surface_raised)),
                text_color: t.text,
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
    nav_item_with_icon(label, None, count, active, msg)
}

/// A full-width sidebar entry with an optional simple line-icon glyph.
pub fn nav_item_with_icon<'a, Message: Clone + 'a>(
    label: impl Into<String>,
    icon: Option<&'static str>,
    count: Option<usize>,
    active: bool,
    msg: Message,
) -> Button<'a, Message, iced::Theme, iced::Renderer> {
    let mut content = Row::new()
        .spacing(spacing::XS)
        .align_y(iced::Alignment::Center);
    if let Some(glyph) = icon {
        content = content.push(text(glyph).size(typography::BODY).style(
            move |theme: &iced::Theme| iced::widget::text::Style {
                color: Some(if active {
                    tokens(theme).accent
                } else {
                    tokens(theme).text_faint
                }),
            },
        ));
    }
    content = content.push(text(label.into()).size(typography::SECONDARY));
    content = content.push(Space::new().width(Length::Fill));
    if let Some(count) = count {
        content = content.push(text(count.to_string()).size(typography::META));
    }
    button(content)
        .width(Length::Fill)
        .padding(Padding::new(7.0).horizontal(spacing::XS))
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
            background: Some(Background::Color(t.sidebar)),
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
        .size(typography::SECONDARY)
        .style(|theme: &iced::Theme| iced::widget::text::Style {
            color: Some(tokens(theme).text_muted),
        })
}

/// A small section heading used in the sidebar and panels.
pub fn section_label<'a>(label: &'a str) -> iced::widget::Text<'a, iced::Theme, iced::Renderer> {
    text(label)
        .size(typography::META)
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
            row![text("←").size(16), text("Back").size(typography::SECONDARY)]
                .spacing(spacing::XXS)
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
        .size(typography::SECTION_TITLE)
        .font(iced::Font {
            weight: iced::font::Weight::Bold,
            ..iced::Font::DEFAULT
        })
        .wrapping(iced::widget::text::Wrapping::None),]
    .spacing(2);
    if let Some(sub) = subtitle {
        title_col = title_col.push(muted(sub).size(typography::SECONDARY));
    }

    column![
        container(
            row![back, title_col]
                .spacing(spacing::SM)
                .align_y(iced::Alignment::Center)
                .padding(
                    Padding::new(spacing::SM)
                        .left(spacing::MD)
                        .right(spacing::MD)
                )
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

/// A page header with title, optional description, and trailing actions.
pub fn page_header<'a, Message: Clone + 'a>(
    title: impl Into<String>,
    description: Option<String>,
    actions: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut heading = column![text(title.into())
        .size(typography::PAGE_TITLE)
        .font(iced::Font {
            weight: iced::font::Weight::Bold,
            ..iced::Font::DEFAULT
        })];
    if let Some(description) = description {
        heading = heading.push(muted(description).size(typography::BODY));
    }
    let mut bar = row![heading]
        .spacing(spacing::MD)
        .align_y(iced::Alignment::Center);
    bar = bar.push(Space::new().width(Length::Fill));
    for action in actions {
        bar = bar.push(action);
    }
    container(bar)
        .width(Length::Fill)
        .padding(
            Padding::new(spacing::SM)
                .left(spacing::MD)
                .right(spacing::MD),
        )
        .style(|theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(Background::Color(t.surface)),
                ..Default::default()
            }
        })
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
        .padding(Padding::new(spacing::XS).horizontal(spacing::SM))
        .style(text_input_style)
        .width(Length::Fill);
    if let Some(id) = id {
        input = input.id(id);
    }
    row![
        input,
        button(text(label).size(typography::SECONDARY))
            .on_press(on_toggle)
            .padding(Padding::new(6.0).horizontal(10.0))
            .style(borderless_button_style),
    ]
    .spacing(spacing::XXS)
    .align_y(iced::Alignment::Center)
    .into()
}

/// A centred empty/placeholder message (heading, explanation, optional action).
pub fn empty_state<'a, Message: Clone + 'a>(title: &'a str, hint: &'a str) -> Element<'a, Message> {
    empty_state_with_action(title, None, hint, None)
}

/// An intentional empty state: icon, heading, one explanatory sentence, optional action.
pub fn empty_state_with_action<'a, Message: Clone + 'a>(
    title: &'a str,
    icon: Option<&'static str>,
    hint: &'a str,
    action: Option<(&'a str, Message)>,
) -> Element<'a, Message> {
    let mut content = Column::new()
        .spacing(spacing::SM)
        .align_x(iced::Alignment::Center);
    if let Some(glyph) = icon {
        content = content.push(text(glyph).size(32.0).style(|theme: &iced::Theme| {
            iced::widget::text::Style {
                color: Some(tokens(theme).text_faint),
            }
        }));
    }
    content = content.push(text(title).size(typography::SECTION_TITLE));
    content = content.push(muted(hint).size(typography::BODY));
    if let Some((label, msg)) = action {
        content = content.push(subtle_button(label).on_press(msg));
    }
    container(content)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(spacing::LG)
        .into()
}

/// Severity of a non-intrusive inline notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Success,
    Warning,
    Error,
}

fn with_alpha(color: iced::Color, alpha: f32) -> iced::Color {
    iced::Color { a: alpha, ..color }
}

fn notice_colors(theme: &iced::Theme, level: NoticeLevel) -> (iced::Color, iced::Color) {
    let t = tokens(theme);
    match level {
        NoticeLevel::Info => (t.accent, t.accent_soft),
        NoticeLevel::Success => (t.success, with_alpha(t.success, 0.14)),
        NoticeLevel::Warning => (t.warning, t.warning_soft),
        NoticeLevel::Error => (t.error, with_alpha(t.error, 0.14)),
    }
}

/// A non-intrusive notification bar with a dismiss action.
pub fn notice<'a, Message: Clone + 'a>(
    level: NoticeLevel,
    message: impl Into<String>,
    on_dismiss: Option<Message>,
) -> Element<'a, Message> {
    let message = message.into();
    let mut bar = row![
        text(match level {
            NoticeLevel::Info => "●",
            NoticeLevel::Success => "✓",
            NoticeLevel::Warning => "!",
            NoticeLevel::Error => "×",
        })
        .size(typography::BODY),
        text(message)
            .size(typography::SECONDARY)
            .width(Length::Fill),
    ]
    .spacing(spacing::XS)
    .align_y(iced::Alignment::Center);
    if let Some(msg) = on_dismiss {
        bar = bar.push(
            button(text("×").size(14))
                .on_press(msg)
                .style(borderless_button_style),
        );
    }
    container(bar)
        .width(Length::Fill)
        .padding(Padding::new(spacing::XS).horizontal(spacing::MD))
        .style(move |theme| {
            let (fg, bg) = notice_colors(theme, level);
            container::Style {
                background: Some(Background::Color(bg)),
                border: Border {
                    color: fg,
                    width: 1.0,
                    radius: radius::SM.into(),
                },
                text_color: Some(tokens(theme).text),
                ..Default::default()
            }
        })
        .into()
}

/// A standardised modal dialog shell with overlay, title, body, and actions.
pub fn dialog<'a, Message: Clone + 'a>(
    title: &'a str,
    body: Element<'a, Message>,
    actions: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut dialog = column![text(title).size(typography::SECTION_TITLE)].spacing(spacing::SM);
    dialog = dialog.push(body);
    let mut buttons = Row::new()
        .spacing(spacing::XS)
        .align_y(iced::Alignment::Center);
    buttons = buttons.push(Space::new().width(Length::Fill));
    for action in actions {
        buttons = buttons.push(action);
    }
    dialog = dialog.push(buttons);

    container(
        container(dialog.padding(spacing::LG).width(Length::Fixed(400.0))).style(|theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(Background::Color(t.card)),
                border: Border {
                    color: t.border,
                    width: 1.0,
                    radius: radius::LG.into(),
                },
                ..Default::default()
            }
        }),
    )
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|theme| container::Style {
        background: Some(Background::Color(tokens(theme).overlay)),
        ..Default::default()
    })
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

/// Standard control height, for callers laying out controls alongside inputs.
#[allow(dead_code)]
pub fn control_height() -> f32 {
    control::HEIGHT
}
