use iced::widget::{column, container, scrollable, text, Column, Space};
use iced::{Element, Length, Padding};
use vault_native::db::queries::{CollectionRow, TagRow};

use crate::config::SavedSearch;
use crate::screens::library::{self, LibraryFilter};
use crate::widgets::common;

/// Data the sidebar needs to render the current library state.
pub struct SidebarData<'a> {
    pub selected: &'a LibraryFilter,
    pub collections: &'a [CollectionRow],
    pub tags: &'a [TagRow],
    pub saved_searches: &'a [SavedSearch],
    pub total: usize,
    pub favorites: usize,
    pub recent: usize,
    pub continuing: usize,
    pub unread: usize,
    pub recently_imported: usize,
    pub duplicates: usize,
}

fn section(label: &'static str) -> Element<'static, library::Message> {
    container(common::section_label(label))
        .padding(Padding::new(10.0).top(14.0))
        .into()
}

/// Persistent left navigation for the library screen.
pub fn view(data: SidebarData<'_>) -> Element<'_, library::Message> {
    let selected = data.selected;

    let mut nav = Column::new().spacing(2).padding(Padding::new(10.0));

    nav = nav.push(section("LIBRARY"));
    nav = nav.push(common::nav_item(
        "All documents",
        Some(data.total),
        *selected == LibraryFilter::All,
        library::Message::FilterSelected(LibraryFilter::All),
    ));
    nav = nav.push(common::nav_item(
        "Favorites",
        Some(data.favorites),
        *selected == LibraryFilter::Favorites,
        library::Message::FilterSelected(LibraryFilter::Favorites),
    ));
    nav = nav.push(common::nav_item(
        "Recent",
        Some(data.recent),
        *selected == LibraryFilter::Recent,
        library::Message::FilterSelected(LibraryFilter::Recent),
    ));
    nav = nav.push(common::nav_item(
        "Continue reading",
        Some(data.continuing),
        *selected == LibraryFilter::ContinueReading,
        library::Message::FilterSelected(LibraryFilter::ContinueReading),
    ));
    nav = nav.push(common::nav_item(
        "Unread",
        Some(data.unread),
        *selected == LibraryFilter::Unread,
        library::Message::FilterSelected(LibraryFilter::Unread),
    ));
    nav = nav.push(common::nav_item(
        "Recently imported",
        Some(data.recently_imported),
        *selected == LibraryFilter::RecentlyImported,
        library::Message::FilterSelected(LibraryFilter::RecentlyImported),
    ));
    nav = nav.push(common::nav_item(
        "Duplicates",
        Some(data.duplicates),
        *selected == LibraryFilter::Duplicates,
        library::Message::FilterSelected(LibraryFilter::Duplicates),
    ));

    if !data.collections.is_empty() {
        nav = nav.push(section("COLLECTIONS"));
        for collection in data.collections {
            let active = matches!(
                selected,
                LibraryFilter::Collection { id, .. } if *id == collection.id
            );
            nav = nav.push(common::nav_item(
                if collection.name.is_empty() {
                    "Untitled collection"
                } else {
                    collection.name.as_str()
                },
                None,
                active,
                library::Message::FilterSelected(LibraryFilter::Collection {
                    id: collection.id.clone(),
                    name: collection.name.clone(),
                }),
            ));
        }
    }

    if !data.tags.is_empty() {
        nav = nav.push(section("TAGS"));
        for tag in data.tags {
            let active = matches!(
                selected,
                LibraryFilter::Tag { id, .. } if *id == tag.id
            );
            nav = nav.push(common::nav_item(
                tag.name.as_str(),
                None,
                active,
                library::Message::FilterSelected(LibraryFilter::Tag {
                    id: tag.id.clone(),
                    name: tag.name.clone(),
                }),
            ));
        }
    }

    if !data.saved_searches.is_empty() {
        nav = nav.push(section("SAVED SEARCHES"));
        for saved in data.saved_searches {
            nav = nav.push(
                iced::widget::row![
                    common::nav_item(
                        saved.name.as_str(),
                        None,
                        false,
                        library::Message::RunSavedSearch(saved.query.clone()),
                    ),
                    common::subtle_button("×")
                        .on_press(library::Message::RemoveSavedSearch(saved.query.clone())),
                ]
                .spacing(4)
                .align_y(iced::Alignment::Center),
            );
        }
    }

    nav = nav.push(Space::new().height(Length::Fill));
    nav = nav.push(section("ACTIONS"));
    nav = nav.push(common::nav_item(
        "Import documents",
        None,
        false,
        library::Message::Import,
    ));
    nav = nav.push(common::nav_item(
        "Export backup",
        None,
        false,
        library::Message::NavigateToExport,
    ));
    nav = nav.push(common::nav_item(
        "Export documents",
        None,
        false,
        library::Message::NavigateToExportDocs,
    ));
    nav = nav.push(common::nav_item(
        "Settings",
        None,
        false,
        library::Message::NavigateToSettings,
    ));

    let footer = column![container(text("LibreCrate").size(11)).padding(Padding::new(10.0)),];

    container(column![scrollable(nav).height(Length::Fill), footer].height(Length::Fill))
        .width(Length::Fixed(210.0))
        .height(Length::Fill)
        .style(common::sidebar_style())
        .into()
}
