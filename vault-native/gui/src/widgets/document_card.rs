use iced::widget::{button, column, container, image, mouse_area, row, text};
use iced::{Border, Color, Element, Length, Padding};

use crate::screens::library;
use crate::theme::{radius, tokens};
use crate::widgets::common;
use vault_native::db::queries::DocumentRow;

/// Returns a short, neutral label for the document type.
fn mime_label(mime_type: &str) -> &'static str {
    match mime_type {
        "application/pdf" => "PDF",
        "application/epub+zip" => "EPUB",
        "application/vnd.comicbook+zip" | "application/x-cbr" => "CBZ",
        "application/vnd.apple.pkpass" => "PKPass",
        "text/markdown" | "text/plain" => "Note",
        mt if mt.starts_with("image/") => "Image",
        _ => "File",
    }
}

fn format_file_size(bytes: i64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Reading progress as a ratio, when the document reports a page count.
fn reading_progress(doc: &DocumentRow) -> Option<f32> {
    if doc.page_count <= 0 || doc.current_page <= 0 {
        return None;
    }
    Some((doc.current_page as f32 / doc.page_count as f32).clamp(0.0, 1.0))
}

/// Borderless button style for icon actions on document cards.
fn borderless_icon_button_style(
    _theme: &iced::Theme,
    status: iced::widget::button::Status,
) -> iced::widget::button::Style {
    iced::widget::button::Style {
        background: if matches!(status, iced::widget::button::Status::Hovered) {
            Some(iced::Background::Color(Color::from_rgba(
                0.5, 0.5, 0.5, 0.12,
            )))
        } else {
            None
        },
        border: Border {
            width: 0.0,
            radius: radius::SM.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Single muted metadata line: `TYPE · SIZE · TIME [· PROGRESS]`.
fn meta_line<'a>(
    type_label: &'static str,
    size: String,
    opened: String,
    progress: Option<String>,
) -> iced::widget::Row<'a, library::Message> {
    let dot = |theme: &iced::Theme| iced::widget::text::Style {
        color: Some(tokens(theme).text_faint),
    };
    let mut line = row![
        text(type_label).size(11).style(|theme: &iced::Theme| {
            iced::widget::text::Style {
                color: Some(tokens(theme).text_muted),
            }
        }),
        text("·").size(11).style(dot),
        common::muted(size).size(11),
        text("·").size(11).style(dot),
        common::muted(opened).size(11),
    ];
    if let Some(progress) = progress.filter(|p| !p.is_empty()) {
        line = line.push(text("·").size(11).style(dot));
        line = line.push(common::muted(progress.clone()).size(11));
    }
    line.spacing(6).align_y(iced::Alignment::Center)
}

/// A library document card with thumbnail, type badge, metadata and quick actions.
pub fn view<'a>(
    doc: &'a DocumentRow,
    thumbnail: Option<&'a image::Handle>,
    selection_mode: bool,
    selected: bool,
) -> Element<'a, library::Message> {
    let thumb_element: Element<'a, library::Message> = if let Some(handle) = thumbnail {
        container(
            image::Image::new(handle.clone())
                .content_fit(iced::ContentFit::Cover)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(160)
        .style(|_| container::Style {
            border: iced::Border {
                radius: radius::SM.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    } else {
        let label = mime_label(&doc.mime_type);
        container(
            text(label)
                .size(20)
                .style(|theme: &iced::Theme| iced::widget::text::Style {
                    color: Some(tokens(theme).text_muted),
                }),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .width(Length::Fill)
        .height(160)
        .style(|theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(iced::Background::Color(t.surface_raised)),
                border: iced::Border {
                    color: t.border,
                    width: 1.0,
                    radius: radius::SM.into(),
                },
                ..Default::default()
            }
        })
        .into()
    };

    let badge_label = mime_label(&doc.mime_type);

    let star_color = if doc.is_favorite {
        Color::from_rgb(1.0, 0.85, 0.0)
    } else {
        Color::from_rgb(0.5, 0.5, 0.5)
    };
    let star_label = if doc.is_favorite { "★" } else { "☆" };

    let opened = if doc.last_opened_at > 0 {
        common::format_relative_timestamp(doc.last_opened_at)
    } else {
        "Not opened".into()
    };

    let mut meta = column![].spacing(6);
    meta = meta.push(meta_line(
        badge_label,
        format_file_size(doc.file_size),
        opened,
        None,
    ));
    if let Some(progress) = reading_progress(doc) {
        meta = meta.push(common::progress_bar(progress));
    }

    let selection_marker: Element<'a, library::Message> = if selection_mode {
        text(if selected { "☑" } else { "☐" }).size(13).into()
    } else {
        text("").into()
    };

    let card_content = column![
        thumb_element,
        column![
            text(&doc.title)
                .size(13)
                .width(Length::Fill)
                .height(Length::Fixed(36.0)),
            meta,
            row![
                selection_marker,
                text("").width(Length::Fill),
                button(text("i").size(21).color(Color::from_rgb(0.5, 0.6, 0.8)))
                    .padding(iced::Padding::new(6.0).horizontal(12.0))
                    .style(borderless_icon_button_style)
                    .on_press(library::Message::ShowDocumentInfo(doc.id.clone())),
                button(text(star_label).size(24).color(star_color))
                    .padding(iced::Padding::new(6.0).horizontal(12.0))
                    .style(borderless_icon_button_style)
                    .on_press(library::Message::ToggleFavorite(doc.id.clone())),
                button(text("×").size(24).color(Color::from_rgb(0.8, 0.4, 0.4)))
                    .padding(iced::Padding::new(6.0).horizontal(12.0))
                    .style(borderless_icon_button_style)
                    .on_press(library::Message::RequestDelete(doc.id.clone())),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(8)
        .padding(Padding::new(12.0)),
    ]
    .spacing(0)
    .width(Length::Fill)
    .height(Length::Fixed(290.0));

    let on_press = if selection_mode {
        library::Message::ToggleSelected(doc.id.clone())
    } else {
        library::Message::OpenDocument(doc.id.clone())
    };

    mouse_area(
        container(card_content)
            .width(Length::FillPortion(1))
            .height(Length::Fixed(290.0))
            .style(common::selectable_card_style(selected)),
    )
    .on_press(on_press)
    .on_right_press(library::Message::ContextMenu(doc.id.clone()))
    .into()
}

/// A compact list row for the same document, used by the list layout.
pub fn list_row<'a>(
    doc: &'a DocumentRow,
    thumbnail: Option<&'a image::Handle>,
    selection_mode: bool,
    selected: bool,
) -> Element<'a, library::Message> {
    let badge_label = mime_label(&doc.mime_type);
    let opened = common::format_relative_timestamp(doc.last_opened_at);
    let progress = reading_progress(doc)
        .map(|p| format!("{:.0}%", p * 100.0))
        .unwrap_or_default();
    let star_label = if doc.is_favorite { "★" } else { "☆" };
    let star_color = if doc.is_favorite {
        Color::from_rgb(1.0, 0.85, 0.0)
    } else {
        Color::from_rgb(0.5, 0.5, 0.5)
    };

    let leading: Element<'a, library::Message> = if selection_mode {
        text(if selected { "☑" } else { "☐" }).size(14).into()
    } else {
        text(badge_label)
            .size(11)
            .style(|theme: &iced::Theme| iced::widget::text::Style {
                color: Some(tokens(theme).text_muted),
            })
            .into()
    };

    let thumb: Element<'a, library::Message> = if let Some(handle) = thumbnail {
        container(
            image::Image::new(handle.clone())
                .content_fit(iced::ContentFit::Cover)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fixed(44.0))
        .height(Length::Fixed(60.0))
        .style(|_| container::Style {
            border: iced::Border {
                radius: radius::SM.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    } else {
        let label = mime_label(&doc.mime_type);
        container(
            text(label)
                .size(10)
                .style(|theme: &iced::Theme| iced::widget::text::Style {
                    color: Some(tokens(theme).text_muted),
                }),
        )
        .width(Length::Fixed(44.0))
        .height(Length::Fixed(60.0))
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(|theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(iced::Background::Color(t.surface_raised)),
                border: iced::Border {
                    color: t.border,
                    width: 1.0,
                    radius: radius::SM.into(),
                },
                ..Default::default()
            }
        })
        .into()
    };

    let row_content = row![
        leading,
        thumb,
        column![
            text(&doc.title).size(13),
            meta_line(
                badge_label,
                format_file_size(doc.file_size),
                opened,
                Some(progress),
            ),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(text("i").size(21).color(Color::from_rgb(0.5, 0.6, 0.8)))
            .padding(iced::Padding::new(6.0).horizontal(12.0))
            .style(borderless_icon_button_style)
            .on_press(library::Message::ShowDocumentInfo(doc.id.clone())),
        button(text(star_label).size(24).color(star_color))
            .padding(iced::Padding::new(6.0).horizontal(12.0))
            .style(borderless_icon_button_style)
            .on_press(library::Message::ToggleFavorite(doc.id.clone())),
        button(text("×").size(24).color(Color::from_rgb(0.8, 0.4, 0.4)))
            .padding(iced::Padding::new(6.0).horizontal(12.0))
            .style(borderless_icon_button_style)
            .on_press(library::Message::RequestDelete(doc.id.clone())),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center)
    .padding(Padding::new(8.0).horizontal(12.0));

    let on_press = if selection_mode {
        library::Message::ToggleSelected(doc.id.clone())
    } else {
        library::Message::OpenDocument(doc.id.clone())
    };

    mouse_area(
        container(row_content)
            .width(Length::Fill)
            .style(common::selectable_card_style(selected)),
    )
    .on_press(on_press)
    .on_right_press(library::Message::ContextMenu(doc.id.clone()))
    .into()
}
