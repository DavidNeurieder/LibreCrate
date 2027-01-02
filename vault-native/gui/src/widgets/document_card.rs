//! Document cards and compact rows for the library grid/list views.

use iced::widget::{button, column, container, image, mouse_area, row, text, tooltip, Space};
use iced::{Border, Element, Length, Padding};

use crate::screens::library;
use crate::theme::{radius, spacing, tokens, typography};
use crate::widgets::common;
use vault_native::db::queries::DocumentRow;

/// Returns a short, neutral label for the document type.
pub fn mime_label(mime_type: &str) -> &'static str {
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

pub fn format_file_size(bytes: i64) -> String {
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

fn favorite_glyph(doc: &DocumentRow) -> &'static str {
    if doc.is_favorite {
        "★"
    } else {
        "☆"
    }
}

fn favorite_label(doc: &DocumentRow) -> &'static str {
    if doc.is_favorite {
        "Remove from favorites"
    } else {
        "Add to favorites"
    }
}

fn favorite_color(theme: &iced::Theme, doc: &DocumentRow) -> iced::Color {
    let t = tokens(theme);
    if doc.is_favorite {
        t.warning
    } else {
        t.text_faint
    }
}

/// Card click-area style: clear hover and selected states without borders on every card.
fn card_body_style(selected: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens(theme);
        let background = match status {
            button::Status::Hovered => Some(t.surface_raised),
            button::Status::Pressed => Some(t.accent_soft),
            _ => {
                if selected {
                    Some(t.accent_soft)
                } else {
                    None
                }
            }
        };
        button::Style {
            background: background.map(iced::Background::Color),
            text_color: t.text,
            border: Border {
                color: t.border,
                width: 0.0,
                radius: radius::SM.into(),
            },
            ..Default::default()
        }
    }
}

/// Single muted metadata line: `TYPE · SIZE · TIME [· PROGRESS]`.
fn meta_line<'a, M: Clone + 'a>(
    type_label: &'static str,
    size: String,
    opened: String,
    progress: Option<String>,
) -> iced::widget::Row<'a, M> {
    let dot = |theme: &iced::Theme| iced::widget::text::Style {
        color: Some(tokens(theme).text_faint),
    };
    let mut line = row![
        text(type_label)
            .size(typography::META)
            .style(|theme: &iced::Theme| iced::widget::text::Style {
                color: Some(tokens(theme).text_muted),
            }),
        text("·").size(typography::META).style(dot),
        common::muted(size).size(typography::META),
        text("·").size(typography::META).style(dot),
        common::muted(opened).size(typography::META),
    ];
    if let Some(progress) = progress.filter(|p| !p.is_empty()) {
        line = line.push(text("·").size(typography::META).style(dot));
        line = line.push(common::muted(progress).size(typography::META));
    }
    line.spacing(spacing::XXS).align_y(iced::Alignment::Center)
}

/// Quick actions shared by grid cards and list rows.
fn action_row<'a>(
    doc: &'a DocumentRow,
    selection_mode: bool,
    selected: bool,
) -> Element<'a, library::Message> {
    let selection_marker: Element<'a, library::Message> = if selection_mode {
        text(if selected { "☑" } else { "☐" })
            .size(typography::SECONDARY)
            .into()
    } else {
        Space::new().width(0.0).into()
    };

    row![
        selection_marker,
        Space::new().width(Length::Fill),
        common::icon_button(
            "Document details",
            "i",
            15.0,
            None,
            library::Message::ShowDocumentInfo(doc.id.clone()),
        ),
        common::icon_button_themed(
            favorite_label(doc),
            favorite_glyph(doc),
            16.0,
            move |theme| favorite_color(theme, doc),
            library::Message::ToggleFavorite(doc.id.clone()),
        ),
        common::icon_button(
            "Delete document",
            "×",
            16.0,
            None,
            library::Message::RequestDelete(doc.id.clone()),
        ),
    ]
    .spacing(spacing::XXS)
    .align_y(iced::Alignment::Center)
    .into()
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
        .height(150.0)
        .style(|_| container::Style {
            border: Border {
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
                .size(typography::SECTION_TITLE)
                .style(|theme: &iced::Theme| iced::widget::text::Style {
                    color: Some(tokens(theme).text_faint),
                }),
        )
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .width(Length::Fill)
        .height(150.0)
        .style(|theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(iced::Background::Color(t.surface_raised)),
                border: Border {
                    color: t.border,
                    width: 1.0,
                    radius: radius::SM.into(),
                },
                ..Default::default()
            }
        })
        .into()
    };

    let opened = if doc.last_opened_at > 0 {
        common::format_relative_timestamp(doc.last_opened_at)
    } else {
        "Not opened".into()
    };

    let mut meta = column![meta_line(
        mime_label(&doc.mime_type),
        format_file_size(doc.file_size),
        opened,
        None,
    )]
    .spacing(spacing::XS);
    if let Some(progress) = reading_progress(doc) {
        meta = meta.push(common::progress_bar(progress));
    }

    let on_press = if selection_mode {
        library::Message::ToggleSelected(doc.id.clone())
    } else {
        library::Message::OpenDocument(doc.id.clone())
    };

    // The interactive body is a real button (focusable + hover state); action
    // buttons live outside it so they never swallow each other's clicks.
    let body = button(
        column![
            thumb_element,
            tooltip(
                text(&doc.title)
                    .size(typography::DOCUMENT_TITLE)
                    .width(Length::Fill)
                    .height(Length::Fixed(40.0))
                    .wrapping(iced::widget::text::Wrapping::Word),
                text(&doc.title).size(typography::META),
                tooltip::Position::Bottom,
            )
            .style(|theme| container::Style {
                background: Some(iced::Background::Color(tokens(theme).surface_raised)),
                border: Border {
                    color: tokens(theme).border,
                    width: 1.0,
                    radius: radius::SM.into(),
                },
                ..Default::default()
            }),
            meta,
        ]
        .spacing(spacing::SM),
    )
    .on_press(on_press)
    .padding(spacing::XXS)
    .width(Length::Fill)
    .style(card_body_style(selected));

    let card = column![
        mouse_area(body).on_right_press(library::Message::ContextMenu(doc.id.clone())),
        action_row(doc, selection_mode, selected),
    ]
    .spacing(spacing::XXS)
    .padding(spacing::SM)
    .width(Length::Fill)
    .height(Length::Fixed(296.0));

    container(card)
        .width(Length::FillPortion(1))
        .height(Length::Fixed(296.0))
        .style(common::selectable_card_style(selected))
        .into()
}

/// A compact list row for the same document, used by the list layout.
#[allow(dead_code)] // Kept as a reusable compact row; grid/list view now uses `document_list`.
pub fn list_row<'a>(
    doc: &'a DocumentRow,
    thumbnail: Option<&'a image::Handle>,
    selection_mode: bool,
    selected: bool,
) -> Element<'a, library::Message> {
    let opened = common::format_relative_timestamp(doc.last_opened_at);
    let progress = reading_progress(doc)
        .map(|p| format!("{:.0}%", p * 100.0))
        .unwrap_or_default();

    let leading: Element<'a, library::Message> = if selection_mode {
        text(if selected { "☑" } else { "☐" })
            .size(typography::SECONDARY)
            .into()
    } else {
        Space::new().width(0.0).into()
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
            border: Border {
                radius: radius::SM.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    } else {
        container(text(mime_label(&doc.mime_type)).size(typography::META))
            .width(Length::Fixed(44.0))
            .height(Length::Fixed(60.0))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|theme| {
                let t = tokens(theme);
                container::Style {
                    background: Some(iced::Background::Color(t.surface_raised)),
                    border: Border {
                        color: t.border,
                        width: 1.0,
                        radius: radius::SM.into(),
                    },
                    ..Default::default()
                }
            })
            .into()
    };

    let on_press = if selection_mode {
        library::Message::ToggleSelected(doc.id.clone())
    } else {
        library::Message::OpenDocument(doc.id.clone())
    };

    let row_body = button(
        row![
            leading,
            thumb,
            column![
                text(&doc.title).size(typography::BODY),
                meta_line(
                    mime_label(&doc.mime_type),
                    format_file_size(doc.file_size),
                    opened,
                    Some(progress),
                ),
            ]
            .spacing(spacing::XXS)
            .width(Length::Fill),
        ]
        .spacing(spacing::SM)
        .align_y(iced::Alignment::Center)
        .width(Length::Fill),
    )
    .on_press(on_press)
    .padding(Padding::new(spacing::XS).horizontal(spacing::SM))
    .width(Length::Fill)
    .style(card_body_style(selected));

    container(
        row![
            mouse_area(row_body).on_right_press(library::Message::ContextMenu(doc.id.clone())),
            action_row(doc, selection_mode, selected),
        ]
        .spacing(spacing::XS)
        .align_y(iced::Alignment::Center)
        .padding(Padding::new(spacing::XXS).horizontal(spacing::SM)),
    )
    .width(Length::Fill)
    .style(common::selectable_card_style(selected))
    .into()
}
