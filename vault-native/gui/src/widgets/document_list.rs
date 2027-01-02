//! Compact, column-aligned list view for the library.

use iced::widget::{button, column, container, row, scrollable, text, tooltip};
use iced::{Border, Element, Length, Padding};
use std::collections::{HashMap, HashSet};
use vault_native::db::queries::{CollectionRow, DocumentRow};

use crate::screens::library::{self, SortOption};
use crate::theme::{radius, spacing, tokens, typography};
use crate::widgets::{common, document_card};

/// Columns available in the list view and the sort each header selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    Name,
    Type,
    Author,
    Collection,
    DateAdded,
    Progress,
}

impl Column {
    fn label(self) -> &'static str {
        match self {
            Column::Name => "Name",
            Column::Type => "Type",
            Column::Author => "Author",
            Column::Collection => "Collection",
            Column::DateAdded => "Date added",
            Column::Progress => "Progress",
        }
    }

    fn sort_for(self, current: SortOption) -> Option<SortOption> {
        match self {
            Column::Name => Some(match current {
                SortOption::NameAsc => SortOption::NameDesc,
                _ => SortOption::NameAsc,
            }),
            Column::Type => Some(SortOption::FileType),
            Column::Author => Some(SortOption::Author),
            Column::DateAdded => Some(SortOption::RecentlyAdded),
            Column::Progress => Some(SortOption::ReadingProgress),
            Column::Collection => None,
        }
    }

    fn active(self, current: SortOption) -> bool {
        match self {
            Column::Name => matches!(current, SortOption::NameAsc | SortOption::NameDesc),
            Column::Type => current == SortOption::FileType,
            Column::Author => current == SortOption::Author,
            Column::DateAdded => current == SortOption::RecentlyAdded,
            Column::Progress => current == SortOption::ReadingProgress,
            Column::Collection => false,
        }
    }

    /// Column width weight; hidden columns use zero width on narrow windows.
    fn portion(self, width: f32) -> u16 {
        match self {
            Column::Name => 4,
            Column::Type => 2,
            Column::Author => {
                if width < 900.0 {
                    0
                } else {
                    3
                }
            }
            Column::Collection => {
                if width < 1100.0 {
                    0
                } else {
                    3
                }
            }
            Column::DateAdded => 2,
            Column::Progress => {
                if width < 760.0 {
                    0
                } else {
                    2
                }
            }
        }
    }
}

const ALL_COLUMNS: [Column; 6] = [
    Column::Name,
    Column::Type,
    Column::Author,
    Column::Collection,
    Column::DateAdded,
    Column::Progress,
];

fn cell<'a, M: Clone + 'a>(content: impl Into<Element<'a, M>>, portion: u16) -> Element<'a, M> {
    container(content.into())
        .width(if portion == 0 {
            Length::Fixed(0.0)
        } else {
            Length::FillPortion(portion)
        })
        .into()
}

fn header_style(theme: &iced::Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(iced::Background::Color(t.surface)),
        border: Border {
            color: t.border,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

fn progress_text(doc: &DocumentRow) -> String {
    if doc.page_count <= 0 || doc.current_page <= 0 {
        return "—".into();
    }
    let pct = ((doc.current_page as f32 / doc.page_count as f32).clamp(0.0, 1.0) * 100.0).round();
    format!("{pct:.0}%")
}

fn added_text(doc: &DocumentRow) -> String {
    if doc.imported_at <= 0 {
        "—".into()
    } else {
        common::format_relative_timestamp(doc.imported_at)
    }
}

/// Column-aligned document list with sortable headers and row actions.
pub fn view<'a>(
    docs: &[&'a DocumentRow],
    thumbnails: &'a HashMap<String, iced::widget::image::Handle>,
    selection_mode: bool,
    selected: &'a HashSet<String>,
    sort: SortOption,
    width: f32,
    collections: &'a [CollectionRow],
) -> Element<'a, library::Message> {
    let mut header = row![
        cell(
            text(if selection_mode { "☑" } else { "" }).size(typography::META),
            1
        ),
        cell(text("").size(typography::META), 1),
    ]
    .spacing(spacing::SM)
    .align_y(iced::Alignment::Center);

    for column in ALL_COLUMNS {
        let portion = column.portion(width);
        if portion == 0 {
            continue;
        }
        let label = format!(
            "{}{}",
            column.label(),
            if column.active(sort) {
                if sort == SortOption::NameDesc || sort == SortOption::ReadingProgress {
                    " ↓"
                } else {
                    " ↑"
                }
            } else {
                ""
            }
        );
        let cell_content: Element<'a, library::Message> = match column.sort_for(sort) {
            Some(next) => button(text(label).size(typography::META).style(
                move |theme: &iced::Theme| iced::widget::text::Style {
                    color: Some(if column.active(sort) {
                        tokens(theme).accent
                    } else {
                        tokens(theme).text_muted
                    }),
                },
            ))
            .on_press(library::Message::SortChanged(next))
            .padding(Padding::new(spacing::XXS).horizontal(spacing::XXS))
            .style(common::borderless_button_style)
            .into(),
            None => text(label).size(typography::META).into(),
        };
        header = header.push(cell(cell_content, portion));
    }
    header = header.push(cell(text("Actions").size(typography::META), 3));

    let header = container(header.padding(Padding::new(spacing::XS).horizontal(spacing::SM)))
        .width(Length::Fill)
        .style(header_style);

    let rows = docs.iter().fold(
        iced::widget::Column::new().spacing(spacing::XXS).padding(
            Padding::new(spacing::XXS)
                .horizontal(spacing::SM)
                .bottom(spacing::SM),
        ),
        |col, doc| {
            let doc = *doc;
            let is_selected = selected.contains(&doc.id);
            let on_press = if selection_mode {
                library::Message::ToggleSelected(doc.id.clone())
            } else {
                library::Message::OpenDocument(doc.id.clone())
            };

            let mut row_content = row![
                cell(
                    text(if selection_mode {
                        if is_selected {
                            "☑"
                        } else {
                            "☐"
                        }
                    } else {
                        ""
                    })
                    .size(typography::SECONDARY),
                    1
                ),
                cell(
                    {
                        let thumb: Element<'a, library::Message> = match thumbnails.get(&doc.id) {
                            Some(handle) => container(
                                iced::widget::image::Image::new(handle.clone())
                                    .content_fit(iced::ContentFit::Cover)
                                    .width(Length::Fill)
                                    .height(Length::Fill),
                            )
                            .width(Length::Fixed(28.0))
                            .height(Length::Fixed(38.0))
                            .style(|_| container::Style {
                                border: Border {
                                    radius: radius::SM.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .into(),
                            None => container(
                                text(document_card::mime_label(&doc.mime_type))
                                    .size(typography::META),
                            )
                            .width(Length::Fixed(28.0))
                            .height(Length::Fixed(38.0))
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
                            .into(),
                        };
                        thumb
                    },
                    1
                ),
            ]
            .spacing(spacing::SM)
            .align_y(iced::Alignment::Center);

            for column in ALL_COLUMNS {
                let portion = column.portion(width);
                if portion == 0 {
                    continue;
                }
                let content: Element<'a, library::Message> = match column {
                    Column::Name => tooltip(
                        text(&doc.title)
                            .size(typography::BODY)
                            .wrapping(iced::widget::text::Wrapping::None),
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
                    })
                    .into(),
                    Column::Type => common::muted(document_card::mime_label(&doc.mime_type))
                        .size(typography::SECONDARY)
                        .into(),
                    Column::Author => common::muted(if doc.author.is_empty() {
                        "—".to_string()
                    } else {
                        doc.author.clone()
                    })
                    .size(typography::SECONDARY)
                    .into(),
                    Column::Collection => common::muted(
                        doc.collection_id
                            .as_deref()
                            .and_then(|id| collections.iter().find(|c| c.id == id))
                            .map(|c| c.name.clone())
                            .filter(|name| !name.is_empty())
                            .unwrap_or_else(|| "—".to_string()),
                    )
                    .size(typography::SECONDARY)
                    .into(),
                    Column::DateAdded => common::muted(added_text(doc))
                        .size(typography::SECONDARY)
                        .into(),
                    Column::Progress => common::muted(progress_text(doc))
                        .size(typography::SECONDARY)
                        .into(),
                };
                row_content = row_content.push(cell(content, portion));
            }

            row_content = row_content.push(cell(
                row![
                    common::icon_button(
                        "Document details",
                        "i",
                        15.0,
                        None,
                        library::Message::ShowDocumentInfo(doc.id.clone()),
                    ),
                    common::icon_button_themed(
                        if doc.is_favorite {
                            "Remove from favorites"
                        } else {
                            "Add to favorites"
                        },
                        if doc.is_favorite { "★" } else { "☆" },
                        16.0,
                        move |theme| {
                            let t = tokens(theme);
                            if doc.is_favorite {
                                t.warning
                            } else {
                                t.text_faint
                            }
                        },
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
                .spacing(spacing::XXS),
                3,
            ));

            let body = button(row_content.width(Length::Fill))
                .on_press(on_press)
                .padding(Padding::new(spacing::XS).horizontal(spacing::SM))
                .width(Length::Fill)
                .style(move |theme, status| {
                    let t = tokens(theme);
                    button::Style {
                        background: Some(iced::Background::Color(match status {
                            button::Status::Hovered => t.surface_raised,
                            _ if is_selected => t.accent_soft,
                            _ => t.card,
                        })),
                        text_color: t.text,
                        border: Border {
                            color: if is_selected { t.accent } else { t.border },
                            width: if is_selected { 1.0 } else { 0.0 },
                            radius: radius::SM.into(),
                        },
                        ..Default::default()
                    }
                });

            col.push(
                iced::widget::mouse_area(body)
                    .on_right_press(library::Message::ContextMenu(doc.id.clone())),
            )
        },
    );

    column![header, scrollable(rows).height(Length::Fill)]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
