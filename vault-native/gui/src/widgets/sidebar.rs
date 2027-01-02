use iced::widget::{
    button, column, container, row, rule, scrollable, text, text_input, Column, Space,
};
use iced::{Element, Length, Padding};
use std::collections::HashMap;
use vault_native::db::queries::{CollectionRow, DocumentRow, TagRow};

use crate::config::SavedSearch;
use crate::screens::library::LibraryFilter;
use crate::theme::{spacing, tokens, typography};
use crate::widgets::common;

/// Counts shown next to sidebar navigation entries.
#[derive(Debug, Clone, Default)]
pub struct SidebarCounts {
    pub total: usize,
    pub favorites: usize,
    pub recent: usize,
    pub continuing: usize,
    pub unread: usize,
    pub recently_imported: usize,
    pub duplicates: usize,
    pub collections: HashMap<String, usize>,
}

impl SidebarCounts {
    pub fn from_documents(docs: &[DocumentRow]) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let mut hash_counts: HashMap<&str, usize> = HashMap::new();
        for doc in docs {
            if let Some(hash) = doc.content_hash.as_deref().filter(|h| !h.is_empty()) {
                *hash_counts.entry(hash).or_default() += 1;
            }
        }
        let mut counts = Self {
            total: docs.len(),
            favorites: docs.iter().filter(|d| d.is_favorite).count(),
            recent: docs.iter().filter(|d| d.last_opened_at > 0).count(),
            continuing: docs.iter().filter(|d| d.current_page > 0).count(),
            unread: docs.iter().filter(|d| d.last_opened_at == 0).count(),
            recently_imported: docs
                .iter()
                .filter(|d| now - d.imported_at < 7 * 24 * 3600)
                .count(),
            duplicates: docs
                .iter()
                .filter(|d| {
                    d.content_hash
                        .as_deref()
                        .map(|hash| hash_counts.get(hash).copied().unwrap_or(0) > 1)
                        .unwrap_or(false)
                })
                .count(),
            collections: HashMap::new(),
        };
        for doc in docs {
            if let Some(id) = &doc.collection_id {
                *counts.collections.entry(id.clone()).or_default() += 1;
            }
        }
        counts
    }
}

/// Cached sidebar data, kept in `App` so the shell can be rendered on any screen.
#[derive(Debug, Clone, Default)]
pub struct SidebarSnapshot {
    pub counts: SidebarCounts,
    pub collections: Vec<CollectionRow>,
    pub tags: Vec<TagRow>,
    pub saved_searches: Vec<SavedSearch>,
}

impl SidebarSnapshot {
    pub fn from_library(state: &crate::screens::library::State) -> Self {
        Self {
            counts: SidebarCounts::from_documents(&state.documents),
            collections: state.collections.clone(),
            tags: state.tags.clone(),
            saved_searches: state.saved_searches.clone(),
        }
    }
}

/// App-level navigation and organization actions emitted by the shell sidebar.
#[derive(Debug, Clone)]
pub enum SidebarAction {
    SelectFilter(LibraryFilter),
    RunSavedSearch(String),
    RemoveSavedSearch(String),
    SearchChanged(String),
    SearchSubmit,
    SearchClear,
    Import,
    BackupAndRestore,
    ExportDocuments,
    Settings,
    LockNow,
    ToggleCompact,
    CreateCollection,
    RenameCollection(String),
    DeleteCollection(String),
    CreateTag,
    RenameTag(String),
    DeleteTag(String),
}

/// Which screen the shell currently displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellScreen {
    Library,
    Settings,
    Export,
    ExportDocs,
}

fn section(label: &'static str, compact: bool) -> Element<'static, SidebarAction> {
    if compact {
        rule::horizontal(1.0)
            .style(|theme| {
                let t = tokens(theme);
                rule::Style {
                    color: t.border,
                    radius: 0.0.into(),
                    fill_mode: rule::FillMode::Full,
                    snap: false,
                }
            })
            .into()
    } else {
        container(common::section_label(label))
            .padding(Padding::new(spacing::XXS).top(spacing::SM))
            .into()
    }
}

fn nav_button(
    label: &'static str,
    glyph: &'static str,
    count: Option<usize>,
    active: bool,
    compact: bool,
    action: SidebarAction,
) -> Element<'static, SidebarAction> {
    if compact {
        common::icon_button(label, glyph, typography::BODY, None, action)
    } else {
        common::nav_item_with_icon(label, Some(glyph), count, active, action).into()
    }
}

/// ID of the library search input (shared so the library Ctrl+F handler can focus it).
pub const SEARCH_INPUT_ID: &str = "library-search";

/// Permanent left navigation for authenticated screens.
pub fn view(
    snapshot: &SidebarSnapshot,
    selected: &LibraryFilter,
    active_screen: ShellScreen,
    compact: bool,
    vault_name: &str,
    security_status: &str,
    search_query: &str,
) -> Element<'static, SidebarAction> {
    // Own the inputs so the resulting element tree has no borrowed lifetimes.
    let snapshot = snapshot.clone();
    let selected = selected.clone();
    let vault_name = vault_name.to_string();
    let security_status = security_status.to_string();
    let counts = &snapshot.counts;
    let library_active = active_screen == ShellScreen::Library;
    let search_query = search_query.to_string();
    let mut nav = Column::new().spacing(2).padding(spacing::XS);

    // Search at the top of the left panel.
    if !compact {
        let search_input = text_input("Search your library...", &search_query)
            .id(iced::widget::Id::new(SEARCH_INPUT_ID))
            .on_input(SidebarAction::SearchChanged)
            .on_submit(SidebarAction::SearchSubmit)
            .padding(iced::Padding {
                top: 8.0,
                right: if search_query.is_empty() { 12.0 } else { 34.0 },
                bottom: 8.0,
                left: 12.0,
            })
            .style(common::text_input_style)
            .width(Length::Fill);
        let search_field: Element<'static, SidebarAction> = if search_query.is_empty() {
            search_input.into()
        } else {
            let clear = container(
                button(text("×").size(14))
                    .padding(iced::Padding::new(2.0).horizontal(8.0))
                    .style(common::borderless_button_style)
                    .on_press(SidebarAction::SearchClear),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Right)
            .align_y(iced::alignment::Vertical::Center)
            .padding(iced::Padding::new(0.0).right(4.0));
            iced::widget::stack![search_input, clear].into()
        };
        nav = nav
            .push(container(search_field).padding(Padding::new(spacing::XXS).bottom(spacing::XS)));
    } else {
        nav = nav.push(common::icon_button(
            "Search",
            "⌕",
            typography::BODY,
            None,
            SidebarAction::SelectFilter(LibraryFilter::All),
        ));
    }

    nav = nav.push(section("LIBRARY", compact));
    nav = nav.push(nav_button(
        "Library",
        "▤",
        Some(counts.total),
        library_active && selected == LibraryFilter::All,
        compact,
        SidebarAction::SelectFilter(LibraryFilter::All),
    ));
    nav = nav.push(nav_button(
        "Favorites",
        "★",
        Some(counts.favorites),
        library_active && selected == LibraryFilter::Favorites,
        compact,
        SidebarAction::SelectFilter(LibraryFilter::Favorites),
    ));
    nav = nav.push(nav_button(
        "Recently opened",
        "◷",
        Some(counts.recent),
        library_active && selected == LibraryFilter::Recent,
        compact,
        SidebarAction::SelectFilter(LibraryFilter::Recent),
    ));
    nav = nav.push(nav_button(
        "Continue reading",
        "▷",
        Some(counts.continuing),
        library_active && selected == LibraryFilter::ContinueReading,
        compact,
        SidebarAction::SelectFilter(LibraryFilter::ContinueReading),
    ));
    nav = nav.push(nav_button(
        "Unread",
        "○",
        Some(counts.unread),
        library_active && selected == LibraryFilter::Unread,
        compact,
        SidebarAction::SelectFilter(LibraryFilter::Unread),
    ));
    nav = nav.push(nav_button(
        "Recently imported",
        "↓",
        Some(counts.recently_imported),
        library_active && selected == LibraryFilter::RecentlyImported,
        compact,
        SidebarAction::SelectFilter(LibraryFilter::RecentlyImported),
    ));
    nav = nav.push(nav_button(
        "Duplicates",
        "⧉",
        Some(counts.duplicates),
        library_active && selected == LibraryFilter::Duplicates,
        compact,
        SidebarAction::SelectFilter(LibraryFilter::Duplicates),
    ));

    nav = nav.push(section("COLLECTIONS", compact));
    for collection in &snapshot.collections {
        let active = library_active
            && matches!(&selected, LibraryFilter::Collection { id, .. } if id == &collection.id);
        let name = if collection.name.is_empty() {
            "Untitled collection".to_string()
        } else {
            collection.name.clone()
        };
        let count = counts.collections.get(&collection.id).copied();
        let action = SidebarAction::SelectFilter(LibraryFilter::Collection {
            id: collection.id.clone(),
            name: collection.name.clone(),
        });
        nav = nav.push(if compact {
            common::icon_button(&name, "◫", typography::BODY, None, action)
        } else {
            common::nav_item_with_icon(name, Some("◫"), count, active, action).into()
        });
        // Visible management actions (accessible labels/tooltips).
        nav = nav.push(common::icon_button(
            "Rename collection".to_string(),
            "✎",
            14.0,
            None,
            SidebarAction::RenameCollection(collection.id.clone()),
        ));
        nav = nav.push(common::icon_button(
            "Delete collection".to_string(),
            "✕",
            14.0,
            None,
            SidebarAction::DeleteCollection(collection.id.clone()),
        ));
    }
    if !compact {
        nav = nav.push(
            common::subtle_button("+ New collection").on_press(SidebarAction::CreateCollection),
        );
    }

    nav = nav.push(section("TAGS", compact));
    for tag in &snapshot.tags {
        let active =
            library_active && matches!(&selected, LibraryFilter::Tag { id, .. } if id == &tag.id);
        let action = SidebarAction::SelectFilter(LibraryFilter::Tag {
            id: tag.id.clone(),
            name: tag.name.clone(),
        });
        nav = nav.push(if compact {
            common::icon_button(&tag.name, "#", typography::BODY, None, action)
        } else {
            common::nav_item_with_icon(tag.name.clone(), Some("#"), None, active, action).into()
        });
        nav = nav.push(common::icon_button(
            "Rename tag".to_string(),
            "✎",
            14.0,
            None,
            SidebarAction::RenameTag(tag.id.clone()),
        ));
        nav = nav.push(common::icon_button(
            "Delete tag".to_string(),
            "✕",
            14.0,
            None,
            SidebarAction::DeleteTag(tag.id.clone()),
        ));
    }
    if !compact {
        nav = nav.push(common::subtle_button("+ New tag").on_press(SidebarAction::CreateTag));
    }

    if !snapshot.saved_searches.is_empty() && !compact {
        nav = nav.push(section("SAVED SEARCHES", false));
        for saved in &snapshot.saved_searches {
            nav = nav.push(
                row![
                    common::nav_item_with_icon(
                        saved.name.clone(),
                        Some("⌕"),
                        None,
                        false,
                        SidebarAction::RunSavedSearch(saved.query.clone()),
                    ),
                    common::icon_button(
                        "Remove saved search",
                        "×",
                        14.0,
                        None,
                        SidebarAction::RemoveSavedSearch(saved.query.clone()),
                    ),
                ]
                .spacing(2)
                .align_y(iced::Alignment::Center),
            );
        }
    }

    nav = nav.push(Space::new().height(Length::Fill));
    nav = nav.push(section("ACTIONS", compact));
    nav = nav.push(nav_button(
        "Import documents",
        "+",
        None,
        false,
        compact,
        SidebarAction::Import,
    ));
    nav = nav.push(nav_button(
        "Backup and restore",
        "⇄",
        None,
        active_screen == ShellScreen::Export,
        compact,
        SidebarAction::BackupAndRestore,
    ));
    nav = nav.push(nav_button(
        "Export documents",
        "⇩",
        None,
        active_screen == ShellScreen::ExportDocs,
        compact,
        SidebarAction::ExportDocuments,
    ));
    nav = nav.push(nav_button(
        "Settings",
        "⚙",
        None,
        active_screen == ShellScreen::Settings,
        compact,
        SidebarAction::Settings,
    ));

    let mut footer = column![].spacing(spacing::XS);
    if compact {
        footer = footer.push(
            row![
                common::icon_button("Lock vault", "⧉", 15.0, None, SidebarAction::LockNow),
                common::icon_button(
                    "Expand sidebar",
                    "»",
                    15.0,
                    None,
                    SidebarAction::ToggleCompact,
                ),
            ]
            .spacing(spacing::XXS),
        );
    } else {
        let vault_display = if vault_name.is_empty() {
            "Vault".to_string()
        } else {
            vault_name.to_string()
        };
        footer = footer.push(rule::horizontal(1.0).style(|theme| {
            let t = tokens(theme);
            rule::Style {
                color: t.border,
                radius: 0.0.into(),
                fill_mode: rule::FillMode::Full,
                snap: false,
            }
        }));
        footer = footer.push(
            column![
                text(vault_display).size(typography::SECONDARY),
                common::muted(security_status.clone()).size(typography::META),
            ]
            .padding(Padding::new(0.0).horizontal(spacing::XS)),
        );
        footer = footer.push(
            row![
                common::subtle_button("Lock").on_press(SidebarAction::LockNow),
                button(text("‹").size(14))
                    .on_press(SidebarAction::ToggleCompact)
                    .padding(Padding::new(6.0).horizontal(spacing::SM))
                    .style(common::borderless_button_style),
            ]
            .spacing(spacing::XXS),
        );
    }

    let sidebar_width = if compact { 64.0 } else { 220.0 };
    container(
        column![scrollable(nav).height(Length::Fill), footer]
            .height(Length::Fill)
            .padding(Padding::new(spacing::XS).bottom(spacing::SM)),
    )
    .width(Length::Fixed(sidebar_width))
    .height(Length::Fill)
    .style(common::sidebar_style())
    .into()
}
