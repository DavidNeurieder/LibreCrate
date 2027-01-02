//! Contextual right-hand details panel for the selected document.

use iced::widget::{column, container, row, scrollable, text, text_input};
use iced::{Border, Element, Length, Padding};
use vault_native::db::queries::{CollectionRow, DocumentRow, TagRow};

use crate::screens::library::Message;
use crate::theme::{radius, spacing, tokens, typography};
use crate::widgets::{common, document_card};

fn meta_row(label: &'static str, value: String) -> Element<'static, Message> {
    row![
        text(label)
            .size(typography::SECONDARY)
            .width(Length::Fixed(88.0))
            .style(|theme: &iced::Theme| iced::widget::text::Style {
                color: Some(tokens(theme).text_muted),
            }),
        text(value).size(typography::BODY),
    ]
    .spacing(spacing::SM)
    .align_y(iced::Alignment::Center)
    .into()
}

/// Details and actions for `doc`, shown in a collapsible right-hand panel.
///
/// Only fields already present in `DocumentRow` are displayed; missing values
/// are omitted rather than implying data that does not exist.
pub fn view<'a>(
    doc: &'a DocumentRow,
    collections: &'a [CollectionRow],
    tags: &'a [TagRow],
    rename_name: &'a str,
    width: f32,
) -> Element<'a, Message> {
    let mime_display = document_card::mime_label(&doc.mime_type);

    let imported_display = if doc.imported_at > 0 {
        common::format_relative_timestamp(doc.imported_at)
    } else {
        "Unknown".into()
    };
    let opened_display = common::format_relative_timestamp(doc.last_opened_at);
    let page_display = if doc.page_count > 0 {
        doc.page_count.to_string()
    } else {
        "-".into()
    };
    let collection_name = doc
        .collection_id
        .as_ref()
        .and_then(|id| collections.iter().find(|c| &c.id == id))
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "-".into());

    let mut details = column![
        row![
            text("Details").size(typography::SECTION_TITLE),
            text("").width(Length::Fill),
            common::icon_button("Close details", "×", 14.0, None, Message::HideDocumentInfo),
        ]
        .spacing(spacing::SM)
        .align_y(iced::Alignment::Center),
        row![
            text("Title")
                .size(typography::SECONDARY)
                .width(Length::Fixed(88.0))
                .style(|theme: &iced::Theme| iced::widget::text::Style {
                    color: Some(tokens(theme).text_muted),
                }),
            text_input("Document title", rename_name)
                .on_input(Message::RenameNameChanged)
                .on_submit(Message::ConfirmRename(doc.id.clone()))
                .style(common::text_input_style)
                .width(Length::Fill),
        ]
        .spacing(spacing::SM)
        .align_y(iced::Alignment::Center),
        meta_row("Type", mime_display.to_string()),
        meta_row("Size", document_card::format_file_size(doc.file_size)),
        meta_row("Pages", page_display),
    ]
    .spacing(spacing::SM);

    if !doc.author.is_empty() {
        details = details.push(meta_row("Author", doc.author.clone()));
    }
    details = details.push(meta_row("Collection", collection_name));
    details = details.push(meta_row("Imported", imported_display));
    details = details.push(meta_row("Last opened", opened_display));

    if doc.page_count > 0 && doc.current_page > 0 {
        let progress = (doc.current_page as f32 / doc.page_count as f32).clamp(0.0, 1.0);
        details = details.push(common::progress_bar(progress));
        details = details.push(common::muted(format!(
            "{} of {} pages · {:.0}%",
            doc.current_page,
            doc.page_count,
            progress * 100.0
        )));
    }

    if !tags.is_empty() {
        let mut tags_row = row![].spacing(spacing::XXS);
        for tag in tags {
            tags_row = tags_row.push(
                container(text(tag.name.clone()).size(typography::META))
                    .padding(Padding::new(spacing::XXS).horizontal(spacing::SM))
                    .style(|theme| {
                        let t = tokens(theme);
                        container::Style {
                            background: Some(iced::Background::Color(t.accent_soft)),
                            border: Border {
                                color: t.border,
                                width: 1.0,
                                radius: radius::PILL.into(),
                            },
                            ..Default::default()
                        }
                    }),
            );
        }
        details = details.push(common::section_label("TAGS"));
        details = details.push(tags_row);
    }

    details = details.push(
        row![
            common::primary_button("Open", Message::OpenDocument(doc.id.clone())),
            common::subtle_button(if doc.is_favorite {
                "Unfavorite"
            } else {
                "Favorite"
            })
            .on_press(Message::ToggleFavorite(doc.id.clone())),
            common::subtle_button("Delete").on_press(Message::RequestDelete(doc.id.clone())),
        ]
        .spacing(spacing::XS)
        .wrap(),
    );

    let panel_width = if width < 1000.0 { 260.0 } else { 300.0 };
    container(scrollable(details.padding(spacing::MD)).height(Length::Fill))
        .width(Length::Fixed(panel_width))
        .height(Length::Fill)
        .style(|theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(iced::Background::Color(t.surface)),
                border: Border {
                    color: t.border,
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            }
        })
        .into()
}
