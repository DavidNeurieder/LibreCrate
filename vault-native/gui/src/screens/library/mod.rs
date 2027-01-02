use iced::{
    widget::{
        button, column, container, image, pick_list, row, scrollable, text, text_input, Column,
        Row, Space,
    },
    Element, Length, Task,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use super::Navigation;
use crate::config::{LibrarySort, LibraryViewMode, SavedSearch};
use crate::theme::{spacing, tokens};
use crate::vault::Vault;
use crate::widgets::{app_shell, common, details_panel, document_card, document_list, sidebar};
#[allow(unused_imports)]
use sidebar::SidebarAction;
use vault_native::db::fts::DocumentSearchHit;
use vault_native::db::queries::{CollectionRow, DocumentRow, TagRow};

/// The library view selected in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryFilter {
    All,
    Favorites,
    Recent,
    ContinueReading,
    Unread,
    RecentlyImported,
    Duplicates,
    Collection { id: String, name: String },
    Tag { id: String, name: String },
}

impl LibraryFilter {
    pub fn title(&self) -> String {
        match self {
            LibraryFilter::All => "All documents".into(),
            LibraryFilter::Favorites => "Favorites".into(),
            LibraryFilter::Recent => "Recent".into(),
            LibraryFilter::ContinueReading => "Continue reading".into(),
            LibraryFilter::Unread => "Unread".into(),
            LibraryFilter::RecentlyImported => "Recently imported".into(),
            LibraryFilter::Duplicates => "Duplicates".into(),
            LibraryFilter::Collection { name, .. } => {
                if name.is_empty() {
                    "Collection".into()
                } else {
                    name.clone()
                }
            }
            LibraryFilter::Tag { name, .. } => format!("#{name}"),
        }
    }

    /// Client-side predicate for filters that only need document columns.
    /// Tag filters are resolved through the database and handled separately.
    fn matches(&self, doc: &DocumentRow) -> bool {
        match self {
            LibraryFilter::All => true,
            LibraryFilter::Favorites => doc.is_favorite,
            LibraryFilter::Recent => doc.last_opened_at > 0,
            LibraryFilter::ContinueReading => doc.current_page > 0,
            LibraryFilter::Unread => doc.last_opened_at == 0,
            LibraryFilter::Duplicates => true,
            LibraryFilter::RecentlyImported => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64;
                now - doc.imported_at < 7 * 24 * 3600
            }
            LibraryFilter::Collection { id, .. } => doc.collection_id.as_deref() == Some(id),
            LibraryFilter::Tag { .. } => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOption {
    RecentlyAdded,
    RecentlyOpened,
    NameAsc,
    NameDesc,
    Author,
    FileType,
    ReadingProgress,
}

impl SortOption {
    const ALL: &'static [SortOption] = &[
        SortOption::RecentlyAdded,
        SortOption::RecentlyOpened,
        SortOption::NameAsc,
        SortOption::NameDesc,
        SortOption::Author,
        SortOption::FileType,
        SortOption::ReadingProgress,
    ];

    pub fn from_config(sort: LibrarySort) -> Self {
        match sort {
            LibrarySort::RecentlyAdded => Self::RecentlyAdded,
            LibrarySort::RecentlyOpened => Self::RecentlyOpened,
            LibrarySort::TitleAsc => Self::NameAsc,
            LibrarySort::TitleDesc => Self::NameDesc,
            LibrarySort::Author => Self::Author,
            LibrarySort::FileType => Self::FileType,
            LibrarySort::ReadingProgress => Self::ReadingProgress,
        }
    }

    pub fn to_config(self) -> LibrarySort {
        match self {
            Self::RecentlyAdded => LibrarySort::RecentlyAdded,
            Self::RecentlyOpened => LibrarySort::RecentlyOpened,
            Self::NameAsc => LibrarySort::TitleAsc,
            Self::NameDesc => LibrarySort::TitleDesc,
            Self::Author => LibrarySort::Author,
            Self::FileType => LibrarySort::FileType,
            Self::ReadingProgress => LibrarySort::ReadingProgress,
        }
    }

    /// Short label used by sortable list-view column headers.
    #[allow(dead_code)] // Consumed by the list view in P1b.
    pub fn column_label(self) -> &'static str {
        match self {
            Self::RecentlyAdded => "Date added",
            Self::RecentlyOpened => "Recently opened",
            Self::NameAsc | Self::NameDesc => "Name",
            Self::Author => "Author",
            Self::FileType => "Type",
            Self::ReadingProgress => "Progress",
        }
    }
}

impl std::fmt::Display for SortOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SortOption::RecentlyAdded => write!(f, "Recently added"),
            SortOption::RecentlyOpened => write!(f, "Recently opened"),
            SortOption::NameAsc => write!(f, "Title (A–Z)"),
            SortOption::NameDesc => write!(f, "Title (Z–A)"),
            SortOption::Author => write!(f, "Author"),
            SortOption::FileType => write!(f, "File type"),
            SortOption::ReadingProgress => write!(f, "Reading progress"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeFilter {
    All,
    Pdf,
    Epub,
    Comic,
    Image,
    Note,
    Pass,
}

impl TypeFilter {
    const ALL: &'static [TypeFilter] = &[
        TypeFilter::All,
        TypeFilter::Pdf,
        TypeFilter::Epub,
        TypeFilter::Comic,
        TypeFilter::Image,
        TypeFilter::Note,
        TypeFilter::Pass,
    ];

    fn matches_mime(self, mime: &str) -> bool {
        match self {
            TypeFilter::All => true,
            TypeFilter::Pdf => mime.contains("pdf"),
            TypeFilter::Epub => {
                mime.contains("epub") || mime.contains("mobipocket") || mime.contains("fictionbook")
            }
            TypeFilter::Comic => mime.contains("comicbook") || mime.contains("cbr"),
            TypeFilter::Image => mime.starts_with("image/"),
            TypeFilter::Note => mime.contains("markdown") || mime.contains("text/plain"),
            TypeFilter::Pass => mime.contains("pkpass") || mime.contains("apple.pkpass"),
        }
    }
}

impl std::fmt::Display for TypeFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TypeFilter::All => write!(f, "All"),
            TypeFilter::Pdf => write!(f, "PDFs"),
            TypeFilter::Epub => write!(f, "Books"),
            TypeFilter::Comic => write!(f, "Comics"),
            TypeFilter::Image => write!(f, "Images"),
            TypeFilter::Note => write!(f, "Notes"),
            TypeFilter::Pass => write!(f, "Passes"),
        }
    }
}

/// How the document list is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Grid,
    List,
}

impl std::fmt::Display for ViewMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ViewMode::Grid => write!(f, "Grid"),
            ViewMode::List => write!(f, "List"),
        }
    }
}

/// A collection choice for batch assignment (core types cannot implement
/// `Display` here, which `pick_list` requires).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionOption {
    pub id: String,
    pub name: String,
}

impl std::fmt::Display for CollectionOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

/// A tag choice for batch tagging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagOption {
    pub id: String,
    pub name: String,
}

impl std::fmt::Display for TagOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

const SEARCH_INPUT_ID: &str = "library-search";

/// How long a deletion can be undone before it is committed to the vault.
const DELETE_UNDO_SECONDS: u64 = 8;

/// Maximum number of list rows rendered at once; more become available via
/// the "Load more" action.
const LIST_VISIBLE_CAP: usize = 60;

/// A deletion that is staged in memory and can still be undone.
pub struct DeletionBatch {
    pub token: u64,
    pub documents: Vec<DocumentRow>,
    pub thumbnails: Vec<(String, image::Handle)>,
}

/// Result of a file import operation (picker or drag-and-drop).
#[derive(Debug, Clone, Default)]
pub struct ImportReport {
    pub imported: usize,
    pub failed: Vec<(String, String)>,
}

impl ImportReport {
    pub fn is_empty(&self) -> bool {
        self.imported == 0 && self.failed.is_empty()
    }
}

/// User-visible status for an in-progress or completed import.
#[derive(Debug, Clone)]
pub enum ImportStatus {
    Importing,
    Finished(ImportReport),
}

/// Actions available from a document's right-click menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextAction {
    Open,
    ToggleFavorite,
    Details,
    Delete,
}

/// A collection/tag name dialog: create a new entry or rename an existing one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameEdit {
    NewCollection,
    NewTag,
    RenameCollection(String),
    RenameTag(String),
}

/// A pending destructive delete confirmation for a collection or tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteTarget {
    Collection(String),
    Tag(String),
}

#[derive(Debug, Clone)]
pub enum Message {
    SearchChanged(String),
    Search,
    ClearSearch,
    FocusSearch,
    Escape,
    SaveSearch,
    RunSavedSearch(String),
    RemoveSavedSearch(String),
    SortChanged(SortOption),
    FilterChanged(TypeFilter),
    ClearFilters,
    FilterSelected(LibraryFilter),
    ViewModeChanged(ViewMode),
    ToggleSelectionMode,
    ToggleSelected(String),
    ClearSelection,
    ContextMenu(String),
    CloseContextMenu,
    ContextAction(String, ContextAction),
    UndoDelete,
    CommitDelete(u64),
    KeepNewestDuplicates,
    BatchFavorite,
    BatchDelete,
    BatchAssignCollection(CollectionOption),
    BatchAddTag(TagOption),
    ConfirmDeleteSelected,
    CollectionsLoaded(Result<Vec<CollectionRow>, String>),
    TagsLoaded(Result<Vec<TagRow>, String>),
    TagDocumentsLoaded(Result<Vec<DocumentRow>, String>),
    DetailsTagsLoaded(Vec<TagRow>),
    ToggleFavorite(String),
    RequestDelete(String),
    ConfirmDelete(String),
    CancelDelete,
    OpenDocument(String),
    ShowDocumentInfo(String),
    HideDocumentInfo,
    RenameNameChanged(String),
    RenameDocument(String, String),
    ToggleDetailsPanel,
    ConfirmRename(String),
    #[allow(dead_code)]
    NavigateToSettings,
    #[allow(dead_code)]
    NavigateToExport,
    #[allow(dead_code)]
    NavigateToExportDocs,
    Import,
    Imported(Result<ImportReport, String>),
    DocumentsLoaded(Result<Vec<DocumentRow>, String>),
    SearchResultsLoaded(Vec<DocumentSearchHit>),
    OpenSearchMatch(String, usize),
    DropResult(Result<ImportReport, String>),
    DismissImportStatus,
    StartNameEdit(NameEdit),
    NameEditChanged(String),
    ConfirmNameEdit,
    CancelNameEdit,
    StartDeleteTarget(DeleteTarget),
    ConfirmDeleteTarget,
    CancelDeleteTarget,
    LoadMoreList,
    ThumbnailLoaded(String, image::Handle),
    Noop,
}

pub struct State {
    pub vault: Arc<Vault>,
    pub documents: Vec<DocumentRow>,
    pub search_query: String,
    pub search_results: Option<Vec<DocumentSearchHit>>,
    pub loading: bool,
    pub error: Option<String>,
    pub thumbnails: HashMap<String, image::Handle>,
    pub sort_option: SortOption,
    pub type_filter: TypeFilter,
    pub filter: LibraryFilter,
    pub view_mode: ViewMode,
    pub selection_mode: bool,
    pub selected: HashSet<String>,
    pub context_menu_id: Option<String>,
    pub last_deletion: Option<DeletionBatch>,
    pub saved_searches: Vec<SavedSearch>,
    next_delete_token: u64,
    pub pending_delete_selected: bool,
    pub collections: Vec<CollectionRow>,
    pub tags: Vec<TagRow>,
    pub tag_document_ids: Option<HashSet<String>>,
    pub details_tags: Vec<TagRow>,
    pub pending_delete_id: Option<String>,
    pub info_doc_id: Option<String>,
    pub rename_name: String,
    /// Whether the contextual details panel is expanded.
    pub details_panel_open: bool,
    /// Latest window width, used to adapt list columns and details panel width.
    pub window_width: f32,
    /// Current import status shown as a non-blocking notice.
    pub import_status: Option<ImportStatus>,
    /// Whether files are currently being dragged over the window.
    pub drag_hovering: bool,
    /// Pending collection/tag name dialog (create or rename).
    pub name_edit: Option<NameEdit>,
    /// Current text of the pending name dialog.
    pub name_edit_text: String,
    /// Pending destructive delete confirmation (collection/tag).
    pub delete_target: Option<DeleteTarget>,
    /// Number of list rows currently rendered (bounded for large libraries).
    pub list_visible: usize,
}

impl State {
    pub fn new(vault: Arc<Vault>) -> (Self, Task<crate::app::Message>) {
        let state = Self {
            vault,
            documents: Vec::new(),
            search_query: String::new(),
            search_results: None,
            loading: true,
            error: None,
            thumbnails: HashMap::new(),
            sort_option: SortOption::RecentlyAdded,
            type_filter: TypeFilter::All,
            filter: LibraryFilter::All,
            view_mode: ViewMode::Grid,
            details_panel_open: false,
            window_width: 1200.0,
            import_status: None,
            drag_hovering: false,
            name_edit: None,
            name_edit_text: String::new(),
            delete_target: None,
            list_visible: LIST_VISIBLE_CAP,
            selection_mode: false,
            selected: HashSet::new(),
            context_menu_id: None,
            last_deletion: None,
            saved_searches: Vec::new(),
            next_delete_token: 0,
            pending_delete_selected: false,
            collections: Vec::new(),
            tags: Vec::new(),
            tag_document_ids: None,
            details_tags: Vec::new(),
            pending_delete_id: None,
            info_doc_id: None,
            rename_name: String::new(),
        };
        let task = Task::batch([state.reload(), state.reload_taxonomy()]);
        (state, task)
    }

    fn reload(&self) -> Task<crate::app::Message> {
        let vault = self.vault.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    vault.list_documents().map_err(|e| e.to_string())
                })
                .await
                .map_err(|e| e.to_string())?
            },
            |result| crate::app::Message::Library(Message::DocumentsLoaded(result)),
        )
    }

    /// Seed the persisted saved searches after construction.
    pub fn set_saved_searches(&mut self, saved: Vec<SavedSearch>) {
        self.saved_searches = saved;
    }

    /// Update the available width for responsive layout decisions.
    pub fn set_window_width(&mut self, width: f32) {
        self.window_width = width;
    }

    fn load_details_for(&mut self, id: String) -> Task<crate::app::Message> {
        if let Some(doc) = self.documents.iter().find(|d| d.id == id) {
            self.info_doc_id = Some(id.clone());
            self.rename_name = doc.title.clone();
        }
        self.details_tags.clear();
        let vault = self.vault.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    vault.db.get_tags_for_document(id).unwrap_or_default()
                })
                .await
                .unwrap_or_default()
            },
            |tags| crate::app::Message::Library(Message::DetailsTagsLoaded(tags)),
        )
    }

    /// Seed persisted UI preferences after construction.
    pub fn set_preferences(
        &mut self,
        view_mode: LibraryViewMode,
        sort: LibrarySort,
        details_panel_open: bool,
    ) {
        self.view_mode = match view_mode {
            LibraryViewMode::Grid => ViewMode::Grid,
            LibraryViewMode::List => ViewMode::List,
        };
        self.sort_option = SortOption::from_config(sort);
        self.details_panel_open = details_panel_open;
        Self::sorted_documents(&mut self.documents, self.sort_option);
    }

    fn reload_taxonomy(&self) -> Task<crate::app::Message> {
        let vault = self.vault.clone();
        let collections = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || {
                    vault.list_collections().map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            },
            |result| crate::app::Message::Library(Message::CollectionsLoaded(result)),
        );
        let vault = self.vault.clone();
        let tags = Task::perform(
            async move {
                tokio::task::spawn_blocking(move || vault.list_tags().map_err(|e| e.to_string()))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            },
            |result| crate::app::Message::Library(Message::TagsLoaded(result)),
        );
        Task::batch([collections, tags])
    }

    fn stage_deletion(&mut self, documents: Vec<DocumentRow>) -> Task<crate::app::Message> {
        if documents.is_empty() {
            return Task::none();
        }
        let thumbnails: Vec<(String, image::Handle)> = documents
            .iter()
            .filter_map(|doc| {
                self.thumbnails
                    .remove(&doc.id)
                    .map(|thumbnail| (doc.id.clone(), thumbnail))
            })
            .collect();
        self.next_delete_token += 1;
        let token = self.next_delete_token;
        self.last_deletion = Some(DeletionBatch {
            token,
            documents,
            thumbnails,
        });
        Task::perform(
            async move {
                tokio::time::sleep(std::time::Duration::from_secs(DELETE_UNDO_SECONDS)).await;
            },
            move |_| crate::app::Message::Library(Message::CommitDelete(token)),
        )
    }

    fn filtered_documents(&self) -> Vec<&DocumentRow> {
        let duplicates =
            (self.filter == LibraryFilter::Duplicates).then(|| duplicate_ids(&self.documents));
        self.documents
            .iter()
            .filter(|d| self.type_filter.matches_mime(&d.mime_type))
            .filter(|d| self.filter.matches(d))
            .filter(|d| {
                duplicates
                    .as_ref()
                    .map(|ids| ids.contains(&d.id))
                    .unwrap_or(true)
            })
            .filter(|d| {
                self.tag_document_ids
                    .as_ref()
                    .map(|ids| ids.contains(&d.id))
                    .unwrap_or(true)
            })
            .collect()
    }

    fn sorted_documents(docs: &mut [DocumentRow], sort: SortOption) {
        match sort {
            SortOption::RecentlyAdded => docs.sort_by_key(|a| std::cmp::Reverse(a.imported_at)),
            SortOption::RecentlyOpened => {
                docs.sort_by_key(|a| std::cmp::Reverse(a.last_opened_at));
            }
            SortOption::NameAsc => {
                docs.sort_by_key(|a| a.title.to_lowercase());
            }
            SortOption::NameDesc => {
                docs.sort_by_key(|a| std::cmp::Reverse(a.title.to_lowercase()));
            }
            SortOption::Author => {
                docs.sort_by_key(|a| (a.author.to_lowercase(), a.title.to_lowercase()))
            }
            SortOption::FileType => {
                docs.sort_by_key(|a| (a.mime_type.to_lowercase(), a.title.to_lowercase()))
            }
            SortOption::ReadingProgress => {
                docs.sort_by(|a, b| reading_ratio(b).total_cmp(&reading_ratio(a)));
            }
        }
    }

    pub fn update(&mut self, message: Message) -> Task<crate::app::Message> {
        match message {
            Message::SearchChanged(query) => {
                self.search_query = query;
                self.list_visible = LIST_VISIBLE_CAP;
                Task::none()
            }
            Message::ClearSearch => {
                self.search_query.clear();
                self.search_results = None;
                Task::none()
            }
            Message::SaveSearch => {
                let query = self.search_query.trim().to_string();
                if query.is_empty() || self.saved_searches.iter().any(|saved| saved.query == query)
                {
                    return Task::none();
                }
                self.saved_searches.push(SavedSearch {
                    name: query.clone(),
                    query,
                });
                Task::done(crate::app::Message::SavedSearchesChanged(
                    self.saved_searches.clone(),
                ))
            }
            Message::RunSavedSearch(query) => {
                self.search_query = query;
                Task::done(crate::app::Message::Library(Message::Search))
            }
            Message::RemoveSavedSearch(query) => {
                self.saved_searches.retain(|saved| saved.query != query);
                Task::done(crate::app::Message::SavedSearchesChanged(
                    self.saved_searches.clone(),
                ))
            }
            Message::FocusSearch => {
                iced::widget::operation::focus(iced::widget::Id::new(SEARCH_INPUT_ID))
                    .map(crate::app::Message::Library)
            }
            Message::Escape => {
                if !self.search_query.is_empty() || self.search_results.is_some() {
                    self.search_query.clear();
                    self.search_results = None;
                } else if self.context_menu_id.is_some() {
                    self.context_menu_id = None;
                } else if self.pending_delete_id.is_some() || self.pending_delete_selected {
                    self.pending_delete_id = None;
                    self.pending_delete_selected = false;
                } else if self.info_doc_id.is_some() {
                    self.info_doc_id = None;
                    self.details_tags.clear();
                } else if self.selection_mode {
                    self.selection_mode = false;
                    self.selected.clear();
                }
                Task::none()
            }
            Message::FilterSelected(filter) => {
                self.filter = filter;
                self.tag_document_ids = None;
                if let LibraryFilter::Tag { id, .. } = &self.filter {
                    let tag_id = id.clone();
                    let vault = self.vault.clone();
                    return Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                vault
                                    .list_documents_filtered(None, false, Some(tag_id))
                                    .map_err(|e| e.to_string())
                            })
                            .await
                            .unwrap_or_else(|e| Err(e.to_string()))
                        },
                        |result| crate::app::Message::Library(Message::TagDocumentsLoaded(result)),
                    );
                }
                Task::none()
            }
            Message::CollectionsLoaded(result) => {
                match result {
                    Ok(collections) => self.collections = collections,
                    Err(error) => tracing::warn!("Could not load collections: {error}"),
                }
                Task::none()
            }
            Message::TagsLoaded(result) => {
                match result {
                    Ok(tags) => self.tags = tags,
                    Err(error) => tracing::warn!("Could not load tags: {error}"),
                }
                Task::none()
            }
            Message::TagDocumentsLoaded(result) => {
                match result {
                    Ok(documents) => {
                        self.tag_document_ids = Some(documents.into_iter().map(|d| d.id).collect())
                    }
                    Err(error) => self.error = Some(error),
                }
                Task::none()
            }
            Message::DetailsTagsLoaded(tags) => {
                self.details_tags = tags;
                Task::none()
            }
            Message::ViewModeChanged(mode) => {
                self.view_mode = mode;
                Task::none()
            }
            Message::ToggleSelectionMode => {
                self.selection_mode = !self.selection_mode;
                if !self.selection_mode {
                    self.selected.clear();
                }
                Task::none()
            }
            Message::ToggleSelected(id) => {
                if !self.selected.remove(&id) {
                    self.selected.insert(id);
                }
                Task::none()
            }
            Message::ClearSelection => {
                self.selected.clear();
                Task::none()
            }
            Message::ContextMenu(id) => {
                self.context_menu_id = Some(id);
                Task::none()
            }
            Message::CloseContextMenu => {
                self.context_menu_id = None;
                Task::none()
            }
            Message::ContextAction(id, action) => {
                self.context_menu_id = None;
                let message = match action {
                    ContextAction::Open => Message::OpenDocument(id),
                    ContextAction::ToggleFavorite => Message::ToggleFavorite(id),
                    ContextAction::Details => Message::ShowDocumentInfo(id),
                    ContextAction::Delete => Message::RequestDelete(id),
                };
                Task::done(crate::app::Message::Library(message))
            }
            Message::BatchFavorite => {
                let ids: Vec<String> = self.selected.iter().cloned().collect();
                for doc in self.documents.iter_mut().filter(|d| ids.contains(&d.id)) {
                    doc.is_favorite = true;
                }
                let vault = self.vault.clone();
                std::thread::spawn(move || {
                    for id in ids {
                        let _ = vault.set_favorite(&id, true);
                    }
                });
                Task::none()
            }
            Message::BatchAssignCollection(option) => {
                let ids: Vec<String> = self.selected.iter().cloned().collect();
                for doc in self.documents.iter_mut().filter(|d| ids.contains(&d.id)) {
                    doc.collection_id = Some(option.id.clone());
                }
                let vault = self.vault.clone();
                let collection_id = option.id;
                std::thread::spawn(move || {
                    for id in ids {
                        let _ = vault.set_collection(&id, Some(collection_id.clone()));
                    }
                });
                Task::none()
            }
            Message::BatchAddTag(option) => {
                let ids: Vec<String> = self.selected.iter().cloned().collect();
                let vault = self.vault.clone();
                std::thread::spawn(move || {
                    for id in ids {
                        let _ = vault.add_tag(&id, &option.id);
                    }
                });
                self.selected.clear();
                Task::none()
            }
            Message::BatchDelete => {
                if !self.selected.is_empty() {
                    self.pending_delete_selected = true;
                }
                Task::none()
            }
            Message::ConfirmDeleteSelected => {
                self.pending_delete_selected = false;
                let ids: Vec<String> = self.selected.drain().collect();
                let docs: Vec<DocumentRow> = self
                    .documents
                    .iter()
                    .filter(|d| ids.contains(&d.id))
                    .cloned()
                    .collect();
                self.documents.retain(|d| !ids.contains(&d.id));
                self.stage_deletion(docs)
            }
            Message::Search => {
                if self.search_query.is_empty() {
                    self.search_results = None;
                    return Task::none();
                }
                let vault = self.vault.clone();
                let query = self.search_query.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            vault.search_library_hits(&query).map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    |result| match result {
                        Ok(results) => {
                            crate::app::Message::Library(Message::SearchResultsLoaded(results))
                        }
                        Err(e) => {
                            tracing::error!("Search failed: {e}");
                            crate::app::Message::Library(Message::SearchChanged(String::new()))
                        }
                    },
                )
            }
            Message::SortChanged(sort) => {
                self.sort_option = sort;
                Self::sorted_documents(&mut self.documents, self.sort_option);
                self.list_visible = LIST_VISIBLE_CAP;
                Task::none()
            }
            Message::FilterChanged(filter) => {
                self.type_filter = filter;
                self.list_visible = LIST_VISIBLE_CAP;
                Task::none()
            }
            Message::ClearFilters => {
                self.type_filter = TypeFilter::All;
                self.filter = LibraryFilter::All;
                self.tag_document_ids = None;
                self.search_query.clear();
                self.search_results = None;
                self.list_visible = LIST_VISIBLE_CAP;
                Task::none()
            }
            Message::ToggleDetailsPanel => {
                self.details_panel_open = !self.details_panel_open;
                if self.details_panel_open && self.info_doc_id.is_none() && self.selected.len() == 1
                {
                    let id = self
                        .selected
                        .iter()
                        .next()
                        .cloned()
                        .expect("single selection");
                    return self.load_details_for(id);
                }
                if !self.details_panel_open {
                    self.info_doc_id = None;
                    self.details_tags.clear();
                }
                Task::none()
            }
            Message::ToggleFavorite(id) => {
                if let Some(doc) = self.documents.iter_mut().find(|d| d.id == id) {
                    doc.is_favorite = !doc.is_favorite;
                }
                let vault = self.vault.clone();
                std::thread::spawn(move || {
                    let _ = vault.toggle_favorite(id);
                });
                Task::none()
            }
            Message::RequestDelete(id) => {
                self.pending_delete_id = Some(id);
                Task::none()
            }
            Message::ConfirmDelete(id) => {
                self.pending_delete_id = None;
                self.selected.remove(&id);
                let doc = self.documents.iter().find(|d| d.id == id).cloned();
                self.documents.retain(|d| d.id != id);
                match doc {
                    Some(doc) => self.stage_deletion(vec![doc]),
                    None => Task::none(),
                }
            }
            Message::KeepNewestDuplicates => {
                let mut groups: HashMap<String, Vec<DocumentRow>> = HashMap::new();
                for doc in &self.documents {
                    if let Some(hash) = doc.content_hash.as_deref().filter(|hash| !hash.is_empty())
                    {
                        groups
                            .entry(hash.to_string())
                            .or_default()
                            .push(doc.clone());
                    }
                }
                let mut to_delete = Vec::new();
                for mut group in groups.into_values().filter(|group| group.len() > 1) {
                    group.sort_by_key(|doc| doc.imported_at);
                    group.pop(); // keep the newest copy
                    to_delete.extend(group);
                }
                if to_delete.is_empty() {
                    return Task::none();
                }
                let ids: HashSet<String> = to_delete.iter().map(|doc| doc.id.clone()).collect();
                self.documents.retain(|doc| !ids.contains(&doc.id));
                self.stage_deletion(to_delete)
            }
            Message::UndoDelete => {
                if let Some(batch) = self.last_deletion.take() {
                    for (id, thumbnail) in batch.thumbnails {
                        self.thumbnails.insert(id, thumbnail);
                    }
                    self.documents.extend(batch.documents);
                    Self::sorted_documents(&mut self.documents, self.sort_option);
                }
                Task::none()
            }
            Message::CommitDelete(token) => {
                let is_current = self
                    .last_deletion
                    .as_ref()
                    .map(|batch| batch.token == token)
                    .unwrap_or(false);
                if is_current {
                    if let Some(batch) = self.last_deletion.take() {
                        let vault = self.vault.clone();
                        std::thread::spawn(move || {
                            for doc in batch.documents {
                                let _ = vault.delete_document(&doc.id);
                            }
                        });
                    }
                }
                Task::none()
            }
            Message::CancelDelete => {
                self.pending_delete_id = None;
                self.pending_delete_selected = false;
                Task::none()
            }
            Message::StartNameEdit(edit) => {
                match edit {
                    NameEdit::NewCollection => {
                        self.name_edit = Some(NameEdit::NewCollection);
                        self.name_edit_text = "New collection".into();
                    }
                    NameEdit::NewTag => {
                        self.name_edit = Some(NameEdit::NewTag);
                        self.name_edit_text = "New tag".into();
                    }
                    NameEdit::RenameCollection(id) => {
                        if let Some(col) = self.collections.iter().find(|c| c.id == id) {
                            self.name_edit = Some(NameEdit::RenameCollection(id));
                            self.name_edit_text = col.name.clone();
                        }
                    }
                    NameEdit::RenameTag(id) => {
                        if let Some(tag) = self.tags.iter().find(|t| t.id == id) {
                            self.name_edit = Some(NameEdit::RenameTag(id));
                            self.name_edit_text = tag.name.clone();
                        }
                    }
                }
                Task::none()
            }
            Message::NameEditChanged(text) => {
                self.name_edit_text = text;
                Task::none()
            }
            Message::ConfirmNameEdit => {
                let name = self.name_edit_text.trim().to_string();
                if name.is_empty() {
                    return Task::none();
                }
                let edit = self.name_edit.take();
                match edit {
                    Some(NameEdit::NewCollection) => {
                        let sort_order = self
                            .collections
                            .iter()
                            .map(|c| c.sort_order)
                            .max()
                            .unwrap_or(0)
                            + 1;
                        let col = CollectionRow {
                            id: new_entity_id("collection"),
                            name: name.clone(),
                            icon: "▤".into(),
                            sort_order,
                            parent_id: None,
                        };
                        match self.vault.create_collection(&col) {
                            Ok(()) => return self.reload_taxonomy(),
                            Err(e) => {
                                self.error = Some(e.to_string());
                                return Task::none();
                            }
                        }
                    }
                    Some(NameEdit::NewTag) => {
                        let tag = TagRow {
                            id: new_entity_id("tag"),
                            name,
                            color: 0,
                        };
                        match self.vault.create_tag(&tag) {
                            Ok(()) => return self.reload_taxonomy(),
                            Err(e) => {
                                self.error = Some(e.to_string());
                                return Task::none();
                            }
                        }
                    }
                    Some(NameEdit::RenameCollection(id)) => {
                        match self.vault.rename_collection(&id, &name) {
                            Ok(true) => return self.reload_taxonomy(),
                            Ok(false) => {}
                            Err(e) => {
                                self.error = Some(e.to_string());
                                return Task::none();
                            }
                        }
                    }
                    Some(NameEdit::RenameTag(id)) => match self.vault.rename_tag(&id, &name) {
                        Ok(true) => return self.reload_taxonomy(),
                        Ok(false) => {}
                        Err(e) => {
                            self.error = Some(e.to_string());
                            return Task::none();
                        }
                    },
                    None => {}
                }
                Task::none()
            }
            Message::CancelNameEdit => {
                self.name_edit = None;
                self.name_edit_text.clear();
                Task::none()
            }
            Message::StartDeleteTarget(target) => {
                self.delete_target = Some(target);
                Task::none()
            }
            Message::ConfirmDeleteTarget => {
                let target = self.delete_target.take();
                match target {
                    Some(DeleteTarget::Collection(id)) => {
                        // Detach documents that reference the collection first.
                        for doc in &self.documents {
                            if doc.collection_id.as_deref() == Some(id.as_str()) {
                                let _ = self.vault.set_collection(&doc.id, None);
                            }
                        }
                        match self.vault.delete_collection(&id) {
                            Ok(_) => {
                                let filter_is_target = match &self.filter {
                                    LibraryFilter::Collection { id: filter_id, .. } => {
                                        *filter_id == id
                                    }
                                    _ => false,
                                };
                                if filter_is_target {
                                    self.filter = LibraryFilter::All;
                                }
                                return Task::batch([self.reload(), self.reload_taxonomy()]);
                            }
                            Err(e) => {
                                self.error = Some(e.to_string());
                            }
                        }
                    }
                    Some(DeleteTarget::Tag(id)) => match self.vault.delete_tag(&id) {
                        Ok(_) => return Task::batch([self.reload_taxonomy()]),
                        Err(e) => {
                            self.error = Some(e.to_string());
                        }
                    },
                    None => {}
                }
                Task::none()
            }
            Message::CancelDeleteTarget => {
                self.delete_target = None;
                Task::none()
            }
            Message::LoadMoreList => {
                self.list_visible += LIST_VISIBLE_CAP;
                Task::none()
            }
            Message::ShowDocumentInfo(id) => {
                self.details_panel_open = true;
                self.load_details_for(id)
            }
            Message::HideDocumentInfo => {
                self.info_doc_id = None;
                self.details_panel_open = false;
                self.details_tags.clear();
                Task::none()
            }
            Message::RenameNameChanged(name) => {
                self.rename_name = name;
                Task::none()
            }
            Message::RenameDocument(id, new_name) => {
                let trimmed = new_name.trim().to_string();
                if trimmed.is_empty() {
                    return Task::none();
                }
                if let Some(doc) = self.documents.iter_mut().find(|d| d.id == id) {
                    doc.title = trimmed.clone();
                }
                self.info_doc_id = None;
                let vault = self.vault.clone();
                let new_title = trimmed;
                std::thread::spawn(move || {
                    let _ = vault.rename_document(&id, &new_title);
                });
                Task::none()
            }
            Message::ConfirmRename(id) => {
                let new_name = self.rename_name.clone();
                self.rename_name.clear();
                Task::done(crate::app::Message::Library(Message::RenameDocument(
                    id, new_name,
                )))
            }
            Message::OpenDocument(id) => {
                if let Some(doc) = self.documents.iter().find(|d| d.id == id) {
                    return Task::done(crate::app::Message::Navigate(open_navigation(
                        doc,
                        self.vault.clone(),
                    )));
                }
                let vault = self.vault.clone();
                let vault2 = self.vault.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            vault.db.get_document(id).ok().flatten()
                        })
                        .await
                        .ok()
                        .flatten()
                    },
                    move |maybe_doc| {
                        if let Some(doc) = maybe_doc {
                            crate::app::Message::Navigate(open_navigation(&doc, vault2))
                        } else {
                            crate::app::Message::Library(Message::SearchChanged(String::new()))
                        }
                    },
                )
            }
            Message::NavigateToSettings => Task::done(crate::app::Message::Navigate(
                Navigation::Settings(self.vault.clone()),
            )),
            Message::NavigateToExport => Task::done(crate::app::Message::Navigate(
                Navigation::Export(self.vault.clone()),
            )),
            Message::NavigateToExportDocs => Task::done(crate::app::Message::Navigate(
                Navigation::ExportDocs(self.vault.clone()),
            )),
            Message::DocumentsLoaded(Ok(mut docs)) => {
                Self::sorted_documents(&mut docs, self.sort_option);
                self.documents = docs;
                self.list_visible = LIST_VISIBLE_CAP;
                self.loading = false;
                self.thumbnails.clear();
                let vault = self.vault.clone();
                let tasks: Vec<Task<crate::app::Message>> = self
                    .documents
                    .iter()
                    .map(|doc| {
                        let vault = vault.clone();
                        let id = doc.id.clone();
                        let id2 = id.clone();
                        Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || vault.load_thumbnail(&id2))
                                    .await
                                    .ok()
                                    .flatten()
                            },
                            move |thumb| {
                                thumb
                                    .map(|data| {
                                        let handle = image::Handle::from_bytes(data);
                                        crate::app::Message::Library(Message::ThumbnailLoaded(
                                            id, handle,
                                        ))
                                    })
                                    .unwrap_or(crate::app::Message::Library(Message::Noop))
                            },
                        )
                    })
                    .collect();
                Task::batch(tasks)
            }
            Message::DocumentsLoaded(Err(e)) => {
                self.error = Some(e);
                self.loading = false;
                Task::none()
            }
            Message::SearchResultsLoaded(results) => {
                self.search_results = Some(results);
                Task::none()
            }
            Message::OpenSearchMatch(id, page) => {
                if let Some(doc) = self.documents.iter().find(|d| d.id == id) {
                    return Task::done(crate::app::Message::Navigate(open_navigation_at_page(
                        doc,
                        self.vault.clone(),
                        page,
                    )));
                }
                let vault = self.vault.clone();
                let vault2 = self.vault.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            vault.db.get_document(id).ok().flatten()
                        })
                        .await
                        .ok()
                        .flatten()
                    },
                    move |maybe_doc| {
                        if let Some(doc) = maybe_doc {
                            crate::app::Message::Navigate(open_navigation_at_page(
                                &doc, vault2, page,
                            ))
                        } else {
                            crate::app::Message::Library(Message::SearchChanged(String::new()))
                        }
                    },
                )
            }
            Message::ThumbnailLoaded(id, data) => {
                self.thumbnails.insert(id, data);
                Task::none()
            }
            Message::Noop => Task::none(),
            Message::Import => {
                self.import_status = Some(ImportStatus::Importing);
                self.error = None;
                let vault = self.vault.clone();
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || -> Result<ImportReport, String> {
                            let files = rfd::FileDialog::new()
                                .set_title("Import Documents")
                                .add_filter(
                                    "Documents",
                                    &[
                                        "pdf", "epub", "cbz", "cbr", "djvu", "mobi", "azw3", "fb2",
                                        "txt", "md",
                                    ],
                                )
                                .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp"])
                                .add_filter("All Files", &["*"])
                                .pick_files();
                            match files {
                                Some(paths) if !paths.is_empty() => Ok(import_paths(&vault, paths)),
                                _ => Ok(ImportReport::default()),
                            }
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    |result| crate::app::Message::Library(Message::Imported(result)),
                )
            }
            Message::Imported(Ok(report)) => {
                if report.is_empty() {
                    self.import_status = None;
                    return Task::none();
                }
                self.import_status = Some(ImportStatus::Finished(report.clone()));
                if report.imported > 0 {
                    self.loading = true;
                    self.error = None;
                    return self.reload();
                }
                Task::none()
            }
            Message::Imported(Err(e)) => {
                self.import_status = None;
                self.error = Some(friendly_import_error(&e));
                Task::none()
            }
            Message::DropResult(Ok(report)) => {
                self.drag_hovering = false;
                if report.is_empty() {
                    self.import_status = None;
                    return Task::none();
                }
                self.import_status = Some(ImportStatus::Finished(report.clone()));
                if report.imported > 0 {
                    self.loading = true;
                    self.error = None;
                    return self.reload();
                }
                Task::none()
            }
            Message::DropResult(Err(e)) => {
                self.drag_hovering = false;
                self.import_status = None;
                self.error = Some(friendly_import_error(&e));
                Task::none()
            }
            Message::DismissImportStatus => {
                self.import_status = None;
                Task::none()
            }
        }
    }

    /// Main library workspace (header, controls, document area, dialogs).
    /// Rendered inside the shared app shell by `view()` or `app::view()`.
    pub fn view_content(&self) -> Element<'_, Message> {
        let sort_picker = pick_list(
            SortOption::ALL,
            Some(self.sort_option),
            Message::SortChanged,
        )
        .width(Length::Shrink);

        let filter_row = TypeFilter::ALL
            .iter()
            .fold(Row::new().spacing(6), |row, &f| {
                row.push(common::chip(
                    format!("{f}"),
                    self.type_filter == f,
                    Message::FilterChanged(f),
                ))
            });

        let visible_count = self.filtered_documents().len();
        let subtitle = format!(
            "{} · {}",
            self.filter.title(),
            match visible_count {
                1 => "1 document".to_string(),
                n => format!("{n} documents"),
            }
        );
        let title_bar = common::page_header(
            "Library",
            Some(subtitle),
            vec![common::primary_button("+ Import", Message::Import).into()],
        );

        let search_field: Element<'_, Message> = {
            let input = text_input("Search your library...", &self.search_query)
                .id(iced::widget::Id::new(SEARCH_INPUT_ID))
                .on_input(Message::SearchChanged)
                .on_submit(Message::Search)
                .padding(iced::Padding {
                    top: 8.0,
                    right: if self.search_query.is_empty() {
                        12.0
                    } else {
                        34.0
                    },
                    bottom: 8.0,
                    left: 12.0,
                })
                .style(common::text_input_style)
                .width(Length::Fill);
            if self.search_query.is_empty() {
                input.into()
            } else {
                let clear = container(
                    button(text("×").size(14))
                        .padding(iced::Padding::new(2.0).horizontal(8.0))
                        .style(common::borderless_button_style)
                        .on_press(Message::ClearSearch),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right)
                .align_y(iced::alignment::Vertical::Center)
                .padding(iced::Padding::new(0.0).right(4.0));
                iced::widget::stack![input, clear].into()
            }
        };

        let toolbar = common::elevated_bar(
            row![
                search_field,
                if self.search_query.trim().is_empty() {
                    row![].into()
                } else {
                    let save_search: Element<'_, Message> = common::subtle_button("Save search")
                        .on_press(Message::SaveSearch)
                        .into();
                    save_search
                },
                common::subtle_button(if self.selection_mode {
                    "Done"
                } else {
                    "Select"
                })
                .on_press(Message::ToggleSelectionMode),
                common::chip(
                    "Grid",
                    self.view_mode == ViewMode::Grid,
                    Message::ViewModeChanged(ViewMode::Grid)
                ),
                common::chip(
                    "List",
                    self.view_mode == ViewMode::List,
                    Message::ViewModeChanged(ViewMode::List)
                ),
                common::icon_button(
                    if self.details_panel_open {
                        "Hide details panel"
                    } else {
                        "Show details panel"
                    },
                    "i",
                    15.0,
                    None,
                    Message::ToggleDetailsPanel,
                ),
            ]
            .spacing(crate::theme::spacing::SM)
            .padding(iced::Padding::new(8.0).left(16.0).right(16.0))
            .align_y(iced::Alignment::Center),
        );

        let cleanup: Element<'_, Message> =
            if self.filter == LibraryFilter::Duplicates && !self.documents.is_empty() {
                common::subtle_button("Keep newest only")
                    .on_press(Message::KeepNewestDuplicates)
                    .into()
            } else {
                row![].into()
            };

        // Compact filter controls plus individually removable active filter chips.
        let mut active_filters = Row::new().spacing(crate::theme::spacing::XS);
        let has_active_filters = self.type_filter != TypeFilter::All
            || self.filter != LibraryFilter::All
            || self.tag_document_ids.is_some()
            || !self.search_query.trim().is_empty();
        if self.type_filter != TypeFilter::All {
            active_filters = active_filters.push(common::chip(
                format!("Type: {} ×", self.type_filter),
                true,
                Message::FilterChanged(TypeFilter::All),
            ));
        }
        if self.filter != LibraryFilter::All {
            active_filters = active_filters.push(common::chip(
                format!("{} ×", self.filter.title()),
                true,
                Message::FilterSelected(LibraryFilter::All),
            ));
        }
        if self.tag_document_ids.is_some() {
            active_filters = active_filters.push(common::chip(
                "Tag filter ×",
                true,
                Message::FilterSelected(LibraryFilter::All),
            ));
        }
        if !self.search_query.trim().is_empty() {
            active_filters = active_filters.push(common::chip(
                format!("Search: {} ×", self.search_query.trim()),
                true,
                Message::ClearSearch,
            ));
        }
        if has_active_filters {
            active_filters = active_filters
                .push(common::subtle_button("Clear filters").on_press(Message::ClearFilters));
        }

        let mut filter_elements = row![
            sort_picker,
            cleanup,
            text("").width(Length::Fill),
            filter_row,
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center);
        if has_active_filters {
            filter_elements = filter_elements.push(active_filters);
        }
        let filter_bar = common::elevated_bar(
            filter_elements.padding(iced::Padding::new(8.0).left(16.0).right(16.0)),
        );

        let body: Element<'_, Message> = if self.loading {
            container(text("Loading documents...").size(16))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else if let Some(ref err) = self.error {
            container(
                column![
                    text("Error")
                        .size(18)
                        .style(|theme: &iced::Theme| iced::widget::text::Style {
                            color: Some(tokens(theme).danger),
                        }),
                    text(err).size(14),
                ]
                .spacing(8)
                .align_x(iced::Alignment::Center),
            )
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else if let Some(ref results) = self.search_results {
            if results.is_empty() {
                common::empty_state_with_action(
                    "No results found",
                    Some("⌕"),
                    "Try a different search term.",
                    Some(("Clear search", Message::ClearSearch)),
                )
            } else {
                let list = results
                    .iter()
                    .fold(Column::new().spacing(8).padding(16), |col, hit| {
                        let page = hit.page_number.unwrap_or(0).max(0) as usize;
                        let card = column![
                            text(&hit.title).size(14).width(300),
                            common::muted(format!(
                                "{}  •  {} match(es)",
                                hit.location_label, hit.match_count
                            ))
                            .size(11),
                            button(text(plain_snippet(&hit.snippet)).size(11))
                                .on_press(Message::OpenSearchMatch(hit.document_id.clone(), page,))
                                .style(common::subtle_button_style),
                            common::subtle_button("Open")
                                .on_press(Message::OpenDocument(hit.document_id.clone())),
                        ];
                        col.push(container(card.spacing(6).padding(12)).style(common::card_style()))
                    });
                scrollable(list).into()
            }
        } else {
            let filtered = self.filtered_documents();
            if filtered.is_empty() {
                let hint = if self.type_filter != TypeFilter::All {
                    "No documents match this filter."
                } else if self.filter != LibraryFilter::All {
                    "Nothing in this view yet."
                } else {
                    "Import documents or drag and drop files here. Supported: PDF, EPUB, CBZ/CBR, images, text."
                };
                common::empty_state_with_action(
                    "No documents",
                    Some("▤"),
                    hint,
                    if has_active_filters {
                        Some(("Clear filters", Message::ClearFilters))
                    } else {
                        Some(("+ Import", Message::Import))
                    },
                )
            } else {
                let content: Element<'_, Message> = if self.view_mode == ViewMode::List {
                    let visible = self.list_visible.min(filtered.len());
                    let list = document_list::view(
                        &filtered[..visible],
                        &self.thumbnails,
                        self.selection_mode,
                        &self.selected,
                        self.sort_option,
                        self.window_width,
                        &self.collections,
                    );
                    if filtered.len() > visible {
                        column![
                            list,
                            common::subtle_button("Load more").on_press(Message::LoadMoreList)
                        ]
                        .spacing(spacing::XS)
                        .into()
                    } else {
                        list
                    }
                } else {
                    let grid = filtered.chunks(4).fold(
                        Column::new().spacing(12).padding(16),
                        |col, chunk| {
                            let mut row = Row::new().spacing(12).width(Length::Fill);
                            for doc in chunk {
                                let thumb = self.thumbnails.get(&doc.id);
                                row = row.push(
                                    container(document_card::view(
                                        doc,
                                        thumb,
                                        self.selection_mode,
                                        self.selected.contains(&doc.id),
                                    ))
                                    .width(Length::FillPortion(1)),
                                );
                            }
                            for _ in chunk.len()..4 {
                                row = row.push(Space::new().width(Length::FillPortion(1)));
                            }
                            col.push(row)
                        },
                    );
                    scrollable(grid).into()
                };
                content
            }
        };

        let collection_options: Vec<CollectionOption> = self
            .collections
            .iter()
            .map(|c| CollectionOption {
                id: c.id.clone(),
                name: c.name.clone(),
            })
            .collect();
        let tag_options: Vec<TagOption> = self
            .tags
            .iter()
            .map(|t| TagOption {
                id: t.id.clone(),
                name: t.name.clone(),
            })
            .collect();

        let mut content_area = column![toolbar, filter_bar];
        if let Some(status) = &self.import_status {
            let (level, message) = match status {
                ImportStatus::Importing => (
                    common::NoticeLevel::Info,
                    "Importing documents…".to_string(),
                ),
                ImportStatus::Finished(report) => {
                    let mut parts = Vec::new();
                    if report.imported > 0 {
                        parts.push(match report.imported {
                            1 => "1 document imported.".to_string(),
                            n => format!("{n} documents imported."),
                        });
                    }
                    if !report.failed.is_empty() {
                        parts.push(match report.failed.len() {
                            1 => "1 file could not be imported.".to_string(),
                            n => format!("{n} files could not be imported."),
                        });
                    }
                    let level = if report.failed.is_empty() {
                        common::NoticeLevel::Success
                    } else if report.imported > 0 {
                        common::NoticeLevel::Warning
                    } else {
                        common::NoticeLevel::Error
                    };
                    (level, parts.join(" "))
                }
            };
            let mut notice_col = column![common::notice(
                level,
                message,
                Some(Message::DismissImportStatus)
            )];
            if let ImportStatus::Finished(report) = status {
                for (name, reason) in report.failed.iter().take(3) {
                    notice_col = notice_col.push(
                        container(common::muted(format!("{name}: {reason}")).size(12))
                            .padding(iced::Padding::new(0.0).left(16.0).right(16.0).bottom(4.0)),
                    );
                }
                if report.failed.len() > 3 {
                    notice_col = notice_col.push(
                        container(
                            common::muted(format!("+{} more", report.failed.len() - 3)).size(12),
                        )
                        .padding(iced::Padding::new(0.0).left(16.0).right(16.0).bottom(4.0)),
                    );
                }
            }
            content_area = content_area.push(
                container(notice_col).padding(iced::Padding::new(8.0).left(16.0).right(16.0)),
            );
        }
        if let Some(batch) = &self.last_deletion {
            content_area = content_area.push(common::elevated_bar(
                row![
                    text(format!("{} document(s) deleted", batch.documents.len())).size(12),
                    text("").width(Length::Fill),
                    common::subtle_button("Undo").on_press(Message::UndoDelete),
                ]
                .spacing(10)
                .align_y(iced::Alignment::Center)
                .padding(iced::Padding::new(8.0).left(16.0).right(16.0)),
            ));
        }
        if !self.selected.is_empty() {
            let batch_bar = common::elevated_bar(
                row![
                    text(format!("{} selected", self.selected.len())).size(12),
                    pick_list(
                        collection_options,
                        None::<CollectionOption>,
                        Message::BatchAssignCollection
                    )
                    .placeholder("Move to collection…"),
                    pick_list(tag_options, None::<TagOption>, Message::BatchAddTag)
                        .placeholder("Add tag…"),
                    common::subtle_button("Favorite").on_press(Message::BatchFavorite),
                    common::subtle_button("Delete").on_press(Message::BatchDelete),
                    common::subtle_button("Clear").on_press(Message::ClearSelection),
                ]
                .spacing(10)
                .align_y(iced::Alignment::Center)
                .padding(iced::Padding::new(8.0).left(16.0).right(16.0)),
            );
            content_area = content_area.push(batch_bar);
        }
        content_area = content_area
            .push(body)
            .width(Length::Fill)
            .height(Length::Fill);

        let details_doc_id = self.info_doc_id.as_ref().or_else(|| {
            if self.details_panel_open {
                self.selected.iter().next()
            } else {
                None
            }
        });
        let mut main_row = row![content_area].height(Length::Fill);
        if let Some(doc_id) = details_doc_id {
            if let Some(doc) = self.documents.iter().find(|d| d.id == *doc_id) {
                // Hide the panel on narrow windows where it would crowd the grid.
                if self.window_width >= 700.0 {
                    main_row = main_row.push(details_panel::view(
                        doc,
                        &self.collections,
                        &self.details_tags,
                        &self.rename_name,
                        self.window_width,
                    ));
                }
            }
        }

        let page = column![title_bar, main_row]
            .width(Length::Fill)
            .height(Length::Fill);

        let mut layers: Vec<Element<'_, Message>> = vec![page.into()];

        if self.drag_hovering {
            layers.push(
                container(
                    container(
                        column![
                            text("Drop files to import")
                                .size(crate::theme::typography::SECTION_TITLE),
                            common::muted(
                                "PDF, EPUB, CBZ/CBR, images, and text files are supported."
                            )
                            .size(crate::theme::typography::BODY),
                        ]
                        .spacing(crate::theme::spacing::SM)
                        .align_x(iced::Alignment::Center),
                    )
                    .padding(crate::theme::spacing::XL)
                    .style(|theme| {
                        let t = tokens(theme);
                        container::Style {
                            background: Some(iced::Background::Color(t.surface)),
                            border: iced::Border {
                                color: t.accent,
                                width: 2.0,
                                radius: crate::theme::radius::MD.into(),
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
                    background: Some(iced::Background::Color(iced::Color {
                        a: 0.35,
                        ..tokens(theme).background
                    })),
                    ..Default::default()
                })
                .into(),
            );
        }

        if let Some(ref edit) = self.name_edit {
            layers.push(Self::name_edit_dialog(edit, &self.name_edit_text));
        }
        if let Some(ref target) = self.delete_target {
            let (title, detail) = match target {
                DeleteTarget::Collection(id) => {
                    let col = self.collections.iter().find(|c| c.id == *id);
                    (
                        "Delete collection",
                        col.map(|c| c.name.clone()).unwrap_or_default(),
                    )
                }
                DeleteTarget::Tag(id) => {
                    let tag = self.tags.iter().find(|t| t.id == *id);
                    (
                        "Delete tag",
                        tag.map(|t| t.name.clone()).unwrap_or_default(),
                    )
                }
            };
            layers.push(Self::delete_target_dialog(title, &detail));
        }

        if let Some(ref context_id) = self.context_menu_id {
            if let Some(doc) = self.documents.iter().find(|d| d.id == *context_id) {
                layers.push(self.context_menu(doc));
            }
        }

        if self.pending_delete_selected {
            layers.push(Self::delete_selected_dialog(self.selected.len()));
        }

        if let Some(ref delete_id) = self.pending_delete_id.clone() {
            let doc_name = self
                .documents
                .iter()
                .find(|d| d.id == *delete_id)
                .map(|d| d.title.clone())
                .unwrap_or_default();
            layers.push(Self::delete_dialog(delete_id.clone(), doc_name));
        }

        if layers.len() == 1 {
            layers.pop().expect("page layer")
        } else {
            iced::widget::stack(layers)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        }
    }

    /// Full library screen including the shared application sidebar.
    /// Used by standalone previews/tests; `app::view` composes the same shell.
    #[allow(dead_code)]
    pub fn view(&self) -> Element<'_, Message> {
        let snapshot = sidebar::SidebarSnapshot::from_library(self);
        let sidebar_view = sidebar::view(
            &snapshot,
            &self.filter,
            sidebar::ShellScreen::Library,
            false,
            "",
            "",
        );
        app_shell::view(sidebar_view, None, self.view_content(), map_sidebar_action)
    }

    fn context_menu<'a>(&self, doc: &'a DocumentRow) -> Element<'a, Message> {
        let favorite_label = if doc.is_favorite {
            "Remove favorite"
        } else {
            "Favorite"
        };
        let menu = column![
            text(&doc.title).size(15),
            common::muted(doc.mime_type.clone()).size(11),
            common::subtle_button("Open")
                .on_press(Message::ContextAction(doc.id.clone(), ContextAction::Open)),
            common::subtle_button(favorite_label).on_press(Message::ContextAction(
                doc.id.clone(),
                ContextAction::ToggleFavorite
            )),
            common::subtle_button("Details").on_press(Message::ContextAction(
                doc.id.clone(),
                ContextAction::Details
            )),
            common::subtle_button("Delete").on_press(Message::ContextAction(
                doc.id.clone(),
                ContextAction::Delete
            )),
            common::subtle_button("Cancel").on_press(Message::CloseContextMenu),
        ]
        .spacing(8)
        .padding(16)
        .width(Length::Fixed(320.0));

        container(container(menu).style(common::card_style()))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|theme| container::Style {
                background: Some(iced::Background::Color(tokens(theme).overlay)),
                ..Default::default()
            })
            .into()
    }

    fn delete_dialog(doc_id: String, doc_name: String) -> Element<'static, Message> {
        let dialog = column![
            text("Delete Document").size(16),
            text(format!("Are you sure you want to delete \"{}\"?", doc_name))
                .size(13)
                .width(Length::Fixed(320.0)),
            text("This action cannot be undone.")
                .size(11)
                .style(|theme: &iced::Theme| text::Style {
                    color: Some(tokens(theme).text_muted),
                }),
            row![
                crate::widgets::common::subtle_button("Cancel").on_press(Message::CancelDelete),
                button(text("Delete").size(13).color(iced::Color::WHITE))
                    .on_press(Message::ConfirmDelete(doc_id))
                    .style(|theme, _status| button::Style {
                        text_color: iced::Color::WHITE,
                        background: Some(iced::Background::Color(tokens(theme).danger)),
                        border: iced::Border {
                            color: tokens(theme).danger,
                            width: 1.0,
                            radius: 6.0.into(),
                        },
                        ..Default::default()
                    })
                    .padding(iced::Padding::new(6.0).left(16.0).right(16.0)),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(12)
        .padding(20)
        .width(Length::Fixed(380.0));

        container(container(dialog).style(crate::widgets::common::card_style()))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|theme| container::Style {
                background: Some(iced::Background::Color(tokens(theme).overlay)),
                ..Default::default()
            })
            .into()
    }

    fn delete_selected_dialog(count: usize) -> Element<'static, Message> {
        let dialog = column![
            text("Delete Documents").size(16),
            text(format!(
                "Are you sure you want to delete {count} selected document(s)?"
            ))
            .size(13)
            .width(Length::Fixed(320.0)),
            text("This action cannot be undone.")
                .size(11)
                .style(|theme: &iced::Theme| text::Style {
                    color: Some(tokens(theme).text_muted),
                }),
            row![
                crate::widgets::common::subtle_button("Cancel").on_press(Message::CancelDelete),
                button(text("Delete").size(13).color(iced::Color::WHITE))
                    .on_press(Message::ConfirmDeleteSelected)
                    .style(|theme, _status| button::Style {
                        text_color: tokens(theme).accent_text,
                        background: Some(iced::Background::Color(tokens(theme).danger)),
                        border: iced::Border {
                            color: tokens(theme).danger,
                            width: 1.0,
                            radius: 6.0.into(),
                        },
                        ..Default::default()
                    })
                    .padding(iced::Padding::new(6.0).left(16.0).right(16.0)),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(12)
        .padding(20)
        .width(Length::Fixed(380.0));

        container(container(dialog).style(crate::widgets::common::card_style()))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|theme| container::Style {
                background: Some(iced::Background::Color(tokens(theme).overlay)),
                ..Default::default()
            })
            .into()
    }

    fn name_edit_dialog(edit: &NameEdit, initial_name: &str) -> Element<'static, Message> {
        let (title, confirm) = match edit {
            NameEdit::NewCollection => ("New collection", "Create"),
            NameEdit::NewTag => ("New tag", "Create"),
            NameEdit::RenameCollection(_) => ("Rename collection", "Save"),
            NameEdit::RenameTag(_) => ("Rename tag", "Save"),
        };
        let input = text_input("Name", initial_name)
            .on_input(Message::NameEditChanged)
            .on_submit(Message::ConfirmNameEdit)
            .style(common::text_input_style);
        let dialog = column![
            text(title.to_string()).size(16),
            row![text("Name").size(12), input,]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            row![
                common::primary_button(confirm, Message::ConfirmNameEdit),
                common::subtle_button("Cancel").on_press(Message::CancelNameEdit),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(12)
        .padding(20)
        .width(Length::Fixed(380.0));

        container(container(dialog).style(crate::widgets::common::card_style()))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|theme| container::Style {
                background: Some(iced::Background::Color(tokens(theme).overlay)),
                ..Default::default()
            })
            .into()
    }

    fn delete_target_dialog(title: &str, detail: &str) -> Element<'static, Message> {
        let dialog = column![
            text(title.to_string()).size(16),
            text(format!("Are you sure you want to delete \"{detail}\"?"))
                .size(13)
                .width(Length::Fixed(320.0)),
            text("This action cannot be undone.")
                .size(11)
                .style(|theme: &iced::Theme| text::Style {
                    color: Some(tokens(theme).text_muted),
                }),
            row![
                crate::widgets::common::subtle_button("Cancel")
                    .on_press(Message::CancelDeleteTarget),
                crate::widgets::common::primary_button("Delete", Message::ConfirmDeleteTarget),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(12)
        .padding(20)
        .width(Length::Fixed(380.0));

        container(container(dialog).style(crate::widgets::common::card_style()))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|theme| container::Style {
                background: Some(iced::Background::Color(tokens(theme).overlay)),
                ..Default::default()
            })
            .into()
    }
}

/// Map shell sidebar actions to library screen messages (for standalone views).
#[allow(dead_code)]
fn map_sidebar_action(action: SidebarAction) -> Message {
    match action {
        SidebarAction::SelectFilter(filter) => Message::FilterSelected(filter),
        SidebarAction::RunSavedSearch(query) => Message::RunSavedSearch(query),
        SidebarAction::RemoveSavedSearch(query) => Message::RemoveSavedSearch(query),
        SidebarAction::Import => Message::Import,
        SidebarAction::BackupAndRestore => Message::NavigateToExport,
        SidebarAction::ExportDocuments => Message::NavigateToExportDocs,
        SidebarAction::Settings => Message::NavigateToSettings,
        SidebarAction::CreateCollection => Message::StartNameEdit(NameEdit::NewCollection),
        SidebarAction::RenameCollection(id) => {
            Message::StartNameEdit(NameEdit::RenameCollection(id))
        }
        SidebarAction::DeleteCollection(id) => {
            Message::StartDeleteTarget(DeleteTarget::Collection(id))
        }
        SidebarAction::CreateTag => Message::StartNameEdit(NameEdit::NewTag),
        SidebarAction::RenameTag(id) => Message::StartNameEdit(NameEdit::RenameTag(id)),
        SidebarAction::DeleteTag(id) => Message::StartDeleteTarget(DeleteTarget::Tag(id)),
        _ => Message::Noop,
    }
}

/// Reading progress ratio (0.0 when page count is unknown).
fn reading_ratio(doc: &DocumentRow) -> f32 {
    if doc.page_count <= 0 || doc.current_page <= 0 {
        return 0.0;
    }
    (doc.current_page as f32 / doc.page_count as f32).clamp(0.0, 1.0)
}

fn friendly_import_error(error: &str) -> String {
    let lower = error.to_ascii_lowercase();
    if lower.contains("unsupported") || lower.contains("not supported") {
        "This file type is not supported.".to_string()
    } else if lower.contains("permission") || lower.contains("denied") {
        "LibreCrate could not read this file.".to_string()
    } else if lower.contains("no such file") || lower.contains("not found") {
        "The file could not be found.".to_string()
    } else if lower.contains("encrypted") || lower.contains("password") {
        "This file is protected and could not be imported.".to_string()
    } else {
        "The file could not be imported.".to_string()
    }
}

pub fn import_paths(vault: &Vault, paths: Vec<PathBuf>) -> ImportReport {
    let mut report = ImportReport::default();
    for path in paths {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());
        match vault.import_file(&path) {
            Ok(_) => report.imported += 1,
            Err(err) => report
                .failed
                .push((name, friendly_import_error(&err.to_string()))),
        }
    }
    report
}

pub fn collect_import_paths(path: PathBuf) -> Result<Vec<PathBuf>, String> {
    if path.is_dir() {
        let mut out = Vec::new();
        let entries = std::fs::read_dir(&path)
            .map_err(|_| "The selected folder could not be read.".to_string())?;
        for entry in entries {
            let entry = entry.map_err(|_| "Some files could not be read.".to_string())?;
            let child = entry.path();
            if child.is_file() {
                out.push(child);
            }
        }
        Ok(out)
    } else {
        Ok(vec![path])
    }
}

/// Generate a unique-enough entity id for new collections/tags.
fn new_entity_id(prefix: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{prefix}-{}", nanos)
}

/// Ids of documents whose content hash appears more than once.
fn duplicate_ids(docs: &[DocumentRow]) -> HashSet<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for doc in docs {
        if let Some(hash) = doc.content_hash.as_deref().filter(|h| !h.is_empty()) {
            *counts.entry(hash).or_default() += 1;
        }
    }
    docs.iter()
        .filter(|doc| {
            doc.content_hash
                .as_deref()
                .map(|hash| counts.get(hash).copied().unwrap_or(0) > 1)
                .unwrap_or(false)
        })
        .map(|doc| doc.id.clone())
        .collect()
}

fn open_navigation(doc: &DocumentRow, vault: Arc<Vault>) -> Navigation {
    let mime = doc.mime_type.as_str();
    let viewer_mime = mime.contains("pdf")
        || mime.contains("epub")
        || mime.contains("mobipocket")
        || mime.contains("fictionbook")
        || mime.contains("x-cbr")
        || mime.contains("comicbook");
    if viewer_mime {
        Navigation::OpenViewer(doc.clone(), vault)
    } else {
        Navigation::OpenDocument(doc.clone(), vault)
    }
}

fn open_navigation_at_page(doc: &DocumentRow, vault: Arc<Vault>, page: usize) -> Navigation {
    let mime = doc.mime_type.as_str();
    let viewer_mime = mime.contains("pdf")
        || mime.contains("epub")
        || mime.contains("mobipocket")
        || mime.contains("fictionbook")
        || mime.contains("x-cbr")
        || mime.contains("comicbook");
    if viewer_mime {
        Navigation::OpenViewerAt(doc.clone(), vault, page)
    } else {
        Navigation::OpenDocument(doc.clone(), vault)
    }
}

/// Strip FTS highlight tags and page/section markers for plain display.
fn plain_snippet(snippet: &str) -> String {
    let no_tags = snippet.replace("<b>", "").replace("</b>", "");
    let mut out = String::with_capacity(no_tags.len());
    let mut i = 0;
    while i < no_tags.len() {
        if no_tags[i..].starts_with("[PAGE=") || no_tags[i..].starts_with("[SECTION=") {
            if let Some(rel) = no_tags[i..].find(']') {
                i += rel + 1;
                continue;
            }
        }
        let ch = no_tags[i..].chars().next().expect("valid char");
        out.push(ch);
        i += ch.len_utf8();
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests;
