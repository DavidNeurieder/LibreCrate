use iced::widget::{
    button, canvas, column, container, image, operation, row, scrollable, text, text_input, Column,
    Row, Scrollable, Space,
};
use iced::{Background, Border, Color, Element, Length, Task};
use std::collections::HashMap;
use std::sync::Arc;

use super::Navigation;
use crate::theme::{radius, tokens, typography};
use crate::vault::Vault;
use crate::widgets::common;
use vault_native::db::queries::DocumentRow;
use vault_native::pdf::{PdfHandle, PdfOutlineEntry, PdfPageRender};

const PAGE_GAP: f32 = 8.0;
const PAD_TOP: f32 = 10.0;
const PAD_BOTTOM: f32 = 10.0;
const BASE_WIDTH: f32 = 880.0;
const ZOOM_STEPS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
const MAX_PRELOAD_PAGES: usize = 12;
const PRELOAD_BATCH: usize = 20;
const CACHE_BYTE_CAP: usize = 192 * 1024 * 1024;
const KEEP_RADIUS: usize = 24;
const HOLE_WINDOW: usize = 5;
const MEASURE_LIMIT: usize = 600;
const SCROLL_ID: &str = "viewer-scroll";
const SEARCH_INPUT_ID: &str = "viewer-search";
const THUMBNAIL_WIDTH: i32 = 96;
const THUMBNAIL_LIMIT: usize = 200;
/// How long the fullscreen reading HUD stays visible after the last activity.
pub const READING_CONTROLS_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(2500);
/// Interval for checking whether the reading HUD should auto-hide.
pub const READING_TICK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);

#[derive(Debug, Clone)]
pub struct RenderedPage {
    pub index: usize,
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone)]
pub struct LoadedDoc {
    pub handle: Arc<PdfHandle>,
    pub tmp_dir: Arc<tempfile::TempDir>,
    pub page_count: usize,
    pub first: RenderedPage,
}

impl std::fmt::Debug for LoadedDoc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadedDoc")
            .field("page_count", &self.page_count)
            .field("first", &self.first)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JumpTarget {
    pub page: usize,
    pub offset_within_page: f32,
}

#[derive(Clone)]
pub struct CachedViewer {
    pub doc_id: String,
    pub handle: Arc<PdfHandle>,
    pub tmp_dir: Arc<tempfile::TempDir>,
    pub page_count: usize,
    pub heights: Vec<Option<f32>>,
    pub zoom: f32,
    pub scroll_y: f32,
    pub current_page: usize,
    pub viewport_visible: f32,
}

#[derive(Debug, Clone)]
pub enum Message {
    Back,
    OpenExternally,
    Loaded(Result<LoadedDoc, String>),
    PageRendered(Result<RenderedPage, String>),
    ViewportChanged(f32, f32),
    ScrollBy(f32),
    ScrollPage(i8),
    JumpToFirstPage,
    JumpToLastPage,
    PageInputChanged(String),
    PageInputSubmit,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    SearchChanged(String),
    SearchSubmit,
    SearchClear,
    SearchNext,
    SearchPrev,
    SearchDone(Result<SearchData, String>),
    MeasureDone(Result<Vec<f32>, String>),
    ToggleOutline,
    ViewportSize(f32, f32),
    FitWidth,
    FitPage,
    OutlineLoaded(Result<Vec<PdfOutlineEntry>, String>),
    JumpToOutlinePage(usize),
    ToggleThumbnails,
    ThumbnailsRendered(Vec<(usize, Vec<u8>)>),
    ToggleSearchResults,
    JumpToSearchResult(usize),
    FocusSearch,
    ToggleFullscreen,
    ExitReadingMode,
    ReadingActivity,
    ReadingInactivityTick,
    RestoreScroll(f32),
}

/// A match rectangle normalised to the page (0.0..=1.0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativeRect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// Page-level search results with snippets and highlight rectangles.
#[derive(Debug, Default, Clone)]
pub struct SearchData {
    pub pages: Vec<usize>,
    pub snippets: HashMap<usize, String>,
    pub highlights: HashMap<usize, Vec<RelativeRect>>,
}

struct HighlightProgram {
    rects: Vec<RelativeRect>,
}

impl canvas::Program<Message> for HighlightProgram {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        for rect in &self.rects {
            frame.fill_rectangle(
                iced::Point::new(rect.x0 * bounds.width, rect.y0 * bounds.height),
                iced::Size::new(
                    (rect.x1 - rect.x0).max(0.0) * bounds.width,
                    (rect.y1 - rect.y0).max(0.0) * bounds.height,
                ),
                iced::Color::from_rgba(1.0, 0.85, 0.0, 0.35),
            );
        }
        vec![frame.into_geometry()]
    }
}

pub struct State {
    vault: Arc<Vault>,
    doc: DocumentRow,
    header_subtitle: Option<String>,
    handle: Option<Arc<PdfHandle>>,
    tmp_dir: Option<Arc<tempfile::TempDir>>,
    page_count: usize,
    pages: HashMap<usize, image::Handle>,
    page_widths: HashMap<usize, i32>,
    heights: Vec<Option<f32>>,
    offsets: std::cell::RefCell<Vec<f32>>,
    offsets_dirty: std::cell::Cell<bool>,
    cached_avg_height: std::cell::Cell<f32>,
    page_bytes: Vec<usize>,
    render_cursor: usize,
    render_limit: usize,
    zoom: f32,
    scroll_id: iced::widget::Id,
    pending_jump: Option<JumpTarget>,
    restore: Option<JumpTarget>,
    current_page: usize,
    last_scroll_y: f32,
    last_persisted_page: usize,
    last_persist_at: std::time::Instant,
    rendering: bool,
    measuring: bool,
    viewport_y: f32,
    viewport_visible: f32,
    loading: bool,
    error: Option<String>,
    search_query: String,
    search_results: Vec<usize>,
    search_index: usize,
    searching: bool,
    search_status: Option<String>,
    search_snippets: HashMap<usize, String>,
    search_highlights: HashMap<usize, Vec<RelativeRect>>,
    search_results_open: bool,
    page_input: String,
    outline: Vec<PdfOutlineEntry>,
    outline_open: bool,
    thumbnail_pages: HashMap<usize, image::Handle>,
    thumbnails_open: bool,
    thumbnails_loading: bool,
    window_width: f32,
    window_height: f32,
    /// Immersive fullscreen reading mode (no navbar, toolbar, or side panels).
    reading_mode: bool,
    /// Panel visibility saved when entering reading mode, restored on exit.
    pre_reading_panels: Option<(bool, bool, bool)>,
    reading_controls_visible: bool,
    last_activity: std::time::Instant,
    /// Focus the document search field once reading mode is exited.
    pending_focus_search: bool,
}

fn target_width(zoom: f32) -> i32 {
    ((BASE_WIDTH * zoom).round() as i32).max(8)
}

fn format_size(bytes: i64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes.max(0) as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes.max(0), UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn type_label(mime: &str) -> String {
    let m = mime.to_lowercase();
    if m.contains("pdf") {
        "PDF".into()
    } else if m.contains("epub") {
        "EPUB".into()
    } else if m.starts_with("image/") {
        "Image".into()
    } else if m.contains("html") {
        "HTML".into()
    } else if m.contains("word") {
        "DOCX".into()
    } else if m.contains("rtf") {
        "RTF".into()
    } else if m.starts_with("text/") {
        "Text".into()
    } else {
        "Document".into()
    }
}

/// Documents with an outline (PDF, EPUB) open their contents panel by default.
fn outline_capability(doc: &DocumentRow) -> bool {
    doc.mime_type.contains("pdf") || doc.mime_type.contains("epub")
}

fn subtitle_for(doc: &DocumentRow, page_count: usize) -> String {
    format!(
        "{page_count} pages · {} · {}",
        format_size(doc.file_size),
        type_label(&doc.mime_type)
    )
}

fn zoom_center_target(
    anchor_exact: f32,
    offset_within_anchor: f32,
    ratio: f32,
    viewport_visible: f32,
) -> f32 {
    anchor_exact + offset_within_anchor * ratio - viewport_visible / 2.0
}

fn render_page(handle: &PdfHandle, index: usize, width: i32) -> Result<RenderedPage, String> {
    let PdfPageRender {
        data,
        width: w,
        height: h,
    } = handle
        .render_page(index as i32, width)
        .map_err(|e| e.to_string())?;
    Ok(RenderedPage {
        index,
        data,
        width: w.max(0) as u32,
        height: h.max(0) as u32,
    })
}

fn search_document(handle: &PdfHandle, page_count: usize, query: &str) -> SearchData {
    let mut data = SearchData::default();
    for i in 0..page_count {
        let Ok(text) = handle.extract_text(i as i32) else {
            continue;
        };
        let lower = text.to_lowercase();
        let Some(pos) = lower.find(query) else {
            continue;
        };
        data.pages.push(i);

        let mut start = pos.saturating_sub(40);
        while start > 0 && !text.is_char_boundary(start) {
            start -= 1;
        }
        let mut end = (pos + query.len() + 60).min(text.len());
        while end < text.len() && !text.is_char_boundary(end) {
            end += 1;
        }
        data.snippets.insert(
            i,
            text[start..end]
                .replace(['\n', '\r'], " ")
                .trim()
                .to_string(),
        );

        if let Ok(size) = handle.page_size(i as i32) {
            if size.width > 0.0 && size.height > 0.0 {
                if let Ok(rects) = handle.search_page(i as i32, query.to_string(), 200) {
                    data.highlights.insert(
                        i,
                        rects
                            .into_iter()
                            .map(|r| RelativeRect {
                                x0: (r.x0 / size.width).clamp(0.0, 1.0),
                                y0: (r.y0 / size.height).clamp(0.0, 1.0),
                                x1: (r.x1 / size.width).clamp(0.0, 1.0),
                                y1: (r.y1 / size.height).clamp(0.0, 1.0),
                            })
                            .collect(),
                    );
                }
            }
        }
    }
    data
}

fn render_thumbnail_batch(handle: &PdfHandle, count: usize) -> Vec<(usize, Vec<u8>)> {
    (0..count)
        .filter_map(|index| {
            render_page(handle, index, THUMBNAIL_WIDTH)
                .ok()
                .map(|rendered| (index, rendered.data))
        })
        .collect()
}

fn load_document(vault: &Vault, doc: &DocumentRow, zoom: f32) -> Result<LoadedDoc, String> {
    let data = vault
        .db
        .export_document_file(vault.base_dir.to_string_lossy().to_string(), doc.id.clone())
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("File data not found for {}", doc.id))?;

    let tmp_dir = Arc::new(tempfile::TempDir::new().map_err(|e| e.to_string())?);
    let tmp_path = tmp_dir.path().join(&doc.file_name);
    std::fs::write(&tmp_path, &data).map_err(|e| e.to_string())?;

    let handle =
        PdfHandle::open(tmp_path.to_str().unwrap_or("").to_string()).map_err(|e| e.to_string())?;
    let page_count = handle.page_count().map_err(|e| e.to_string())?;
    if page_count <= 0 {
        return Err("This PDF has no pages".to_string());
    }
    // Render the first page once at the actual display width so it can be used
    // directly as a fresh page (no low-res preview + duplicate full render).
    let first = render_page(&handle, 0, target_width(zoom))?;

    Ok(LoadedDoc {
        handle,
        tmp_dir,
        page_count: page_count as usize,
        first,
    })
}

fn parse_restore(doc: &DocumentRow) -> (f32, Option<JumpTarget>) {
    let page = doc.current_page.max(0) as usize;
    let mut offset = 0.0f32;
    let mut zoom = 1.0f32;
    if let Some(pos) = doc.reading_position.as_deref() {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(pos) {
            offset = v.get("offsetY").and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
            zoom = v.get("zoom").and_then(|x| x.as_f64()).unwrap_or(1.0) as f32;
        }
    }
    if zoom < ZOOM_STEPS[0] || zoom > ZOOM_STEPS[ZOOM_STEPS.len() - 1] {
        zoom = 1.0;
    }
    let restore = if page > 0 || offset > 0.0 {
        Some(JumpTarget {
            page,
            offset_within_page: offset,
        })
    } else {
        None
    };
    (zoom, restore)
}

impl State {
    pub fn vault_arc(&self) -> Arc<Vault> {
        self.vault.clone()
    }

    /// Create the viewer with a configured default zoom (used when the document
    /// has no saved reading position).
    pub fn new(
        doc: DocumentRow,
        vault: Arc<Vault>,
        default_zoom: Option<f32>,
    ) -> (Self, Task<crate::app::Message>) {
        let state = Self::base_with_zoom(doc, vault, default_zoom);
        let task = state.load();
        (state, task)
    }

    pub fn new_at(
        doc: DocumentRow,
        vault: Arc<Vault>,
        page: usize,
    ) -> (Self, Task<crate::app::Message>) {
        let mut state = Self::base(doc, vault);
        state.restore = Some(JumpTarget {
            page,
            offset_within_page: 0.0,
        });
        let task = state.load();
        (state, task)
    }

    fn base(doc: DocumentRow, vault: Arc<Vault>) -> Self {
        Self::base_with_zoom(doc, vault, None)
    }

    fn base_with_zoom(doc: DocumentRow, vault: Arc<Vault>, default_zoom: Option<f32>) -> Self {
        let (mut zoom, restore) = parse_restore(&doc);
        if restore.is_none() {
            if let Some(z) = default_zoom {
                if z.is_finite() && z > 0.0 {
                    zoom = z.clamp(0.25, 3.0);
                }
            }
        }
        let outline_open = outline_capability(&doc);
        Self {
            vault,
            doc,
            header_subtitle: None,
            handle: None,
            tmp_dir: None,
            page_count: 0,
            pages: HashMap::new(),
            page_widths: HashMap::new(),
            heights: Vec::new(),
            offsets: std::cell::RefCell::new(Vec::new()),
            offsets_dirty: std::cell::Cell::new(true),
            cached_avg_height: std::cell::Cell::new(BASE_WIDTH),
            page_bytes: Vec::new(),
            render_cursor: 0,
            render_limit: 0,
            zoom,
            scroll_id: iced::widget::Id::new(SCROLL_ID),
            pending_jump: None,
            restore,
            current_page: 0,
            last_scroll_y: 0.0,
            last_persisted_page: 0,
            last_persist_at: std::time::Instant::now(),
            rendering: false,
            measuring: false,
            viewport_y: 0.0,
            viewport_visible: 0.0,
            loading: true,
            error: None,
            search_query: String::new(),
            search_results: Vec::new(),
            search_index: 0,
            searching: false,
            search_status: None,
            search_snippets: HashMap::new(),
            search_highlights: HashMap::new(),
            search_results_open: false,
            page_input: String::new(),
            outline: Vec::new(),
            outline_open,
            thumbnail_pages: HashMap::new(),
            thumbnails_open: false,
            thumbnails_loading: false,
            window_width: 0.0,
            window_height: 0.0,
            reading_mode: false,
            pre_reading_panels: None,
            reading_controls_visible: false,
            last_activity: std::time::Instant::now(),
            pending_focus_search: false,
        }
    }

    fn load(&self) -> Task<crate::app::Message> {
        let vault = self.vault.clone();
        let doc = self.doc.clone();
        let zoom = self.zoom;
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || load_document(&vault, &doc, zoom))
                    .await
                    .map_err(|e| e.to_string())?
            },
            |res| crate::app::Message::Viewer(Message::Loaded(res)),
        )
    }

    pub fn from_cached(
        doc: DocumentRow,
        vault: Arc<Vault>,
        cached: CachedViewer,
    ) -> (Self, Task<crate::app::Message>) {
        Self::from_cached_at(doc, vault, cached, None)
    }

    pub fn from_cached_at(
        doc: DocumentRow,
        vault: Arc<Vault>,
        cached: CachedViewer,
        jump_page: Option<usize>,
    ) -> (Self, Task<crate::app::Message>) {
        let mut state = Self::base(doc, vault);
        state.header_subtitle = Some(subtitle_for(&state.doc, cached.page_count));
        state.handle = Some(cached.handle);
        state.tmp_dir = Some(cached.tmp_dir);
        state.page_count = cached.page_count;
        state.heights = cached.heights;
        state.mark_geometry_dirty();
        state.page_bytes = vec![0; cached.page_count];
        state.zoom = cached.zoom;
        state.mark_geometry_dirty();
        state.render_limit = cached.page_count.min(MAX_PRELOAD_PAGES);
        state.render_cursor = 0;
        state.loading = false;
        state.last_scroll_y = cached.scroll_y;
        state.viewport_visible = cached.viewport_visible;
        let page = jump_page
            .map(|p| p.min(cached.page_count.saturating_sub(1)))
            .unwrap_or(cached.current_page.min(cached.page_count.saturating_sub(1)));
        let offset = jump_page
            .map(|_| 0.0)
            .unwrap_or_else(|| (cached.scroll_y - state.exact_offset_of(page)).max(0.0));
        state.current_page = page;
        state.last_persisted_page = page;
        state.viewport_y = jump_page.map(|_| 0.0).unwrap_or(cached.scroll_y);
        let mut tasks = vec![state.jump_to(page, offset)];
        if let Some(task) = state.outline_load_task() {
            tasks.push(task);
        }
        let task = Task::batch(tasks);
        (state, task)
    }

    fn persist_position(&mut self) {
        if self.loading || self.handle.is_none() || self.page_count == 0 {
            return;
        }
        let page = self.current_page.min(self.page_count - 1);
        let offset = (self.last_scroll_y - self.exact_offset_of(page)).max(0.0);
        let json = serde_json::json!({
            "page": page,
            "offsetY": offset,
            "zoom": self.zoom,
        });
        if let Err(e) = self
            .vault
            .db
            .set_current_page(self.doc.id.clone(), page as i32)
        {
            tracing::warn!("Failed to persist current page: {e}");
        }
        if let Err(e) = self
            .vault
            .db
            .set_reading_position(self.doc.id.clone(), json.to_string())
        {
            tracing::warn!("Failed to persist reading position: {e}");
        }
        self.last_persisted_page = page;
        self.last_persist_at = std::time::Instant::now();
    }

    /// Persist the current page/offset immediately (e.g. before closing).
    pub fn persist_now(&mut self) {
        self.persist_position();
    }

    pub fn leaving(&mut self) -> Option<CachedViewer> {
        self.persist_position();
        let handle = self.handle.clone()?;
        let tmp_dir = self.tmp_dir.clone()?;
        Some(CachedViewer {
            doc_id: self.doc.id.clone(),
            handle,
            tmp_dir,
            page_count: self.page_count,
            heights: self.heights.clone(),
            zoom: self.zoom,
            scroll_y: self.last_scroll_y,
            current_page: self.current_page,
            viewport_visible: self.viewport_visible,
        })
    }

    pub fn is_reading_mode(&self) -> bool {
        self.reading_mode
    }

    pub fn reading_controls_visible(&self) -> bool {
        self.reading_controls_visible
    }

    fn restore_scroll_task(&self) -> Task<crate::app::Message> {
        let y = self.last_scroll_y;
        if self.handle.is_none() || self.page_count == 0 {
            return Task::none();
        }
        let immediate = operation::scroll_to(
            self.scroll_id.clone(),
            scrollable::AbsoluteOffset { x: 0.0, y },
        );
        // The window fullscreen transition and layout changes can arrive
        // asynchronously; re-apply the position after they settle.
        let delayed = Task::perform(
            async move {
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                y
            },
            |y| crate::app::Message::Viewer(Message::RestoreScroll(y)),
        );
        Task::batch([immediate, delayed])
    }

    /// Enter or leave immersive reading mode.
    ///
    /// Side-panel state is saved/restored, and the document scroll position is
    /// re-applied so the layout change does not jump the reading position.
    pub fn toggle_reading_mode(&mut self) -> Task<crate::app::Message> {
        let restore_y = self.last_scroll_y;
        self.reading_mode = !self.reading_mode;
        let mut tasks: Vec<Task<crate::app::Message>> = Vec::new();
        if self.reading_mode {
            self.pre_reading_panels = Some((
                self.outline_open,
                self.thumbnails_open,
                self.search_results_open,
            ));
            self.outline_open = false;
            self.thumbnails_open = false;
            self.search_results_open = false;
            self.reading_controls_visible = true;
            self.last_activity = std::time::Instant::now();
        } else {
            if let Some((outline, thumbnails, results)) = self.pre_reading_panels.take() {
                self.outline_open = outline;
                self.thumbnails_open = thumbnails;
                self.search_results_open = results;
            }
            if self.pending_focus_search {
                self.pending_focus_search = false;
                tasks.push(
                    iced::widget::operation::focus(iced::widget::Id::new(SEARCH_INPUT_ID))
                        .map(crate::app::Message::Viewer),
                );
            }
            self.reading_controls_visible = false;
        }
        if self.handle.is_some() && self.page_count > 0 {
            self.last_scroll_y = restore_y;
            tasks.push(operation::scroll_to(
                self.scroll_id.clone(),
                scrollable::AbsoluteOffset {
                    x: 0.0,
                    y: restore_y,
                },
            ));
            // Re-apply after fullscreen/layout settles.
            tasks.push(Task::perform(
                async move {
                    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                    restore_y
                },
                |y| crate::app::Message::Viewer(Message::RestoreScroll(y)),
            ));
        }
        tasks.push(
            iced::window::latest()
                .and_then(iced::window::size)
                .map(|size| {
                    crate::app::Message::Viewer(Message::ViewportSize(size.width, size.height))
                }),
        );
        Task::batch(tasks)
    }

    pub fn update(&mut self, message: Message) -> Task<crate::app::Message> {
        match message {
            Message::FocusSearch => {
                if self.reading_mode {
                    self.pending_focus_search = true;
                    Task::done(crate::app::Message::ToggleFullscreen)
                } else {
                    iced::widget::operation::focus(iced::widget::Id::new(SEARCH_INPUT_ID))
                }
            }
            Message::ToggleFullscreen | Message::ExitReadingMode => {
                Task::done(crate::app::Message::ToggleFullscreen)
            }
            Message::ReadingActivity => {
                let was_visible = self.reading_controls_visible;
                self.last_activity = std::time::Instant::now();
                self.reading_controls_visible = true;
                if !was_visible {
                    return self.restore_scroll_task();
                }
                Task::none()
            }
            Message::ReadingInactivityTick => {
                if self.reading_controls_visible
                    && self.last_activity.elapsed() >= READING_CONTROLS_TIMEOUT
                {
                    self.reading_controls_visible = false;
                    return self.restore_scroll_task();
                }
                Task::none()
            }
            Message::RestoreScroll(y) => {
                if self.handle.is_some() && self.page_count > 0 {
                    self.last_scroll_y = y;
                    return operation::scroll_to(
                        self.scroll_id.clone(),
                        scrollable::AbsoluteOffset { x: 0.0, y },
                    );
                }
                Task::none()
            }
            Message::Back => {
                let vault = self.vault.clone();
                Task::done(crate::app::Message::Navigate(Navigation::ViewerExit(vault)))
            }
            Message::OpenExternally => {
                let vault = self.vault.clone();
                let doc = self.doc.clone();
                std::thread::spawn(move || {
                    if let Err(e) = vault.open_document(&doc) {
                        tracing::error!("Failed to open document externally: {e}");
                    }
                });
                let vault = self.vault.clone();
                Task::done(crate::app::Message::Navigate(Navigation::ViewerExit(vault)))
            }
            Message::Loaded(Ok(loaded)) => {
                let LoadedDoc {
                    handle,
                    tmp_dir,
                    page_count,
                    first,
                } = loaded;
                self.handle = Some(handle);
                self.tmp_dir = Some(tmp_dir);
                self.page_count = page_count;
                self.header_subtitle = Some(subtitle_for(&self.doc, page_count));
                self.heights = vec![None; page_count];
                self.mark_geometry_dirty();
                self.page_bytes = vec![0; page_count];
                self.render_limit = page_count.min(MAX_PRELOAD_PAGES);
                self.render_cursor = 1;
                self.loading = false;
                let first_rendered = RenderedPage {
                    index: first.index,
                    data: first.data,
                    width: first.width,
                    height: first.height,
                };
                let fresh_first =
                    (first_rendered.width as i32 - target_width(self.zoom)).abs() <= 2;
                if fresh_first {
                    self.insert_rendered(first_rendered);
                } else {
                    self.insert_preview(first_rendered);
                }
                let mut tasks = Vec::new();
                if !fresh_first {
                    tasks.push(self.spawn_render(0));
                }
                if let Some(jump) = self.restore.take() {
                    let page = jump.page.min(self.page_count - 1);
                    self.current_page = page;
                    self.last_persisted_page = page;
                    tasks.push(self.jump_to(page, jump.offset_within_page));
                }
                if let Some(task) = self.outline_load_task() {
                    tasks.push(task);
                }
                if tasks.len() == 1 {
                    tasks.remove(0)
                } else {
                    Task::batch(tasks)
                }
            }
            Message::Loaded(Err(e)) => {
                self.loading = false;
                self.error = Some(e);
                Task::none()
            }
            Message::PageRendered(Ok(page)) => {
                self.rendering = false;
                let page_index = page.index;
                self.insert_rendered(page);
                let mut tasks: Vec<Task<crate::app::Message>> = Vec::new();
                if let Some(jump) = self
                    .pending_jump
                    .as_ref()
                    .filter(|j| j.page == page_index && self.all_heights_up_to(page_index))
                {
                    let y = self.exact_offset_of(page_index) + jump.offset_within_page;
                    self.pending_jump = None;
                    tasks.push(operation::scroll_to(
                        self.scroll_id.clone(),
                        scrollable::AbsoluteOffset { x: 0.0, y },
                    ));
                }
                if let Some(t) = self.next_render_task() {
                    tasks.push(t);
                }
                if tasks.is_empty() {
                    Task::none()
                } else {
                    Task::batch(tasks)
                }
            }
            Message::PageRendered(Err(e)) => {
                self.rendering = false;
                self.error = Some(e);
                Task::none()
            }
            Message::ViewportChanged(y, visible) => {
                self.viewport_y = y;
                self.viewport_visible = visible;
                self.last_scroll_y = y;
                let top = self.page_at_y(y);
                self.current_page = top;
                if top != self.last_persisted_page
                    || self.last_persist_at.elapsed() >= std::time::Duration::from_secs(3)
                {
                    self.persist_position();
                }
                let bottom_page = self.page_at_y(y + visible);
                let target_limit = bottom_page
                    .saturating_add(PRELOAD_BATCH)
                    .min(self.page_count);
                if target_limit > self.render_limit {
                    self.render_limit = target_limit;
                }
                self.next_render_task().unwrap_or_else(Task::none)
            }
            Message::ScrollBy(delta) => self
                .scroll_to_y(self.viewport_y + delta)
                .unwrap_or_else(Task::none),
            Message::ScrollPage(dir) => self
                .scroll_to_y(self.viewport_y + dir as f32 * self.viewport_visible)
                .unwrap_or_else(Task::none),
            Message::JumpToFirstPage => self.jump_to(0, 0.0),
            Message::JumpToLastPage => {
                if self.page_count > 0 {
                    self.jump_to(self.page_count - 1, 0.0)
                } else {
                    Task::none()
                }
            }
            Message::PageInputChanged(value) => {
                self.page_input = value;
                Task::none()
            }
            Message::PageInputSubmit => {
                let page = self
                    .page_input
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .map(|page| page.clamp(1, self.page_count.max(1)) - 1);
                self.page_input.clear();
                match page {
                    Some(page) if self.page_count > 0 => self.jump_to(page, 0.0),
                    _ => Task::none(),
                }
            }
            Message::ZoomIn => self.set_zoom(self.zoom_index().saturating_add(1)),
            Message::ZoomOut => self.set_zoom(self.zoom_index().saturating_sub(1)),
            Message::ResetZoom => self.set_zoom(self.default_zoom_index()),
            Message::SearchChanged(q) => {
                self.search_query = q;
                self.search_status = None;
                if self.search_query.is_empty() {
                    self.search_results.clear();
                    self.search_snippets.clear();
                    self.search_highlights.clear();
                    self.search_index = 0;
                    self.search_results_open = false;
                    self.searching = false;
                }
                Task::none()
            }
            Message::SearchSubmit => self.run_search(),
            Message::SearchClear => {
                self.search_query.clear();
                self.search_results.clear();
                self.search_snippets.clear();
                self.search_highlights.clear();
                self.search_index = 0;
                self.search_results_open = false;
                self.searching = false;
                self.search_status = None;
                Task::none()
            }
            Message::SearchNext => self.step_search(1),
            Message::SearchPrev => self.step_search(-1),
            Message::SearchDone(Ok(data)) => {
                self.searching = false;
                self.search_results = data.pages;
                self.search_snippets = data.snippets;
                self.search_highlights = data.highlights;
                self.search_index = 0;
                self.search_results_open = !self.search_results.is_empty();
                self.search_status = if self.search_results.is_empty() {
                    Some("No matches".to_string())
                } else {
                    None
                };
                if let Some(&page) = self.search_results.first() {
                    self.jump_to(page, 0.0)
                } else {
                    Task::none()
                }
            }
            Message::ToggleSearchResults => {
                self.search_results_open = !self.search_results_open;
                // Keep the document at the same position when the side panel
                // layout changes.
                if self.handle.is_some() && self.page_count > 0 {
                    return operation::scroll_to(
                        self.scroll_id.clone(),
                        scrollable::AbsoluteOffset {
                            x: 0.0,
                            y: self.last_scroll_y,
                        },
                    );
                }
                Task::none()
            }
            Message::JumpToSearchResult(index) => {
                if let Some(&page) = self.search_results.get(index) {
                    self.search_index = index;
                    return self.jump_to(page, 0.0);
                }
                Task::none()
            }
            Message::SearchDone(Err(e)) => {
                self.searching = false;
                self.error = Some(e);
                Task::none()
            }
            Message::MeasureDone(Ok(heights_base)) => {
                self.measuring = false;
                if let Some(jump) = self.pending_jump.take() {
                    let scale = self.zoom;
                    for (k, h) in heights_base.iter().enumerate() {
                        if k < self.page_count && self.heights[k].is_none() {
                            self.heights[k] = Some(h * scale);
                        }
                        self.mark_geometry_dirty();
                    }
                    let page = jump.page.min(self.page_count.saturating_sub(1));
                    let y = self.exact_offset_of(page) + jump.offset_within_page;
                    let mut tasks = vec![operation::scroll_to(
                        self.scroll_id.clone(),
                        scrollable::AbsoluteOffset { x: 0.0, y },
                    )];
                    if let Some(t) = self.next_render_task() {
                        tasks.push(t);
                    }
                    Task::batch(tasks)
                } else {
                    Task::none()
                }
            }
            Message::ViewportSize(width, height) => {
                self.window_width = width;
                self.window_height = height;
                Task::none()
            }
            Message::FitWidth => {
                if self.window_width > 0.0 {
                    let horizontal_chrome = if self.reading_mode { 0.0 } else { 48.0 };
                    self.set_zoom_value((self.window_width - horizontal_chrome) / BASE_WIDTH)
                } else {
                    Task::none()
                }
            }
            Message::FitPage => {
                if self.window_width > 0.0 && self.window_height > 0.0 {
                    let (horizontal_chrome, vertical_chrome) = if self.reading_mode {
                        (0.0, 0.0)
                    } else {
                        (48.0, 150.0)
                    };
                    let width_zoom = (self.window_width - horizontal_chrome) / BASE_WIDTH;
                    let page_height = self
                        .heights
                        .first()
                        .copied()
                        .flatten()
                        .unwrap_or(self.window_height);
                    let height_zoom = (self.window_height - vertical_chrome) / page_height.max(1.0);
                    self.set_zoom_value(width_zoom.min(height_zoom))
                } else {
                    Task::none()
                }
            }
            Message::ToggleOutline => {
                self.outline_open = !self.outline_open;
                let mut tasks: Vec<Task<crate::app::Message>> = Vec::new();
                // Keep the document at the same position when the side panel
                // layout changes.
                if self.handle.is_some() && self.page_count > 0 {
                    tasks.push(operation::scroll_to(
                        self.scroll_id.clone(),
                        scrollable::AbsoluteOffset {
                            x: 0.0,
                            y: self.last_scroll_y,
                        },
                    ));
                }
                if self.outline_open {
                    if let Some(task) = self.outline_load_task() {
                        tasks.push(task);
                    }
                }
                match tasks.len() {
                    0 => Task::none(),
                    1 => tasks.remove(0),
                    _ => Task::batch(tasks),
                }
            }
            Message::OutlineLoaded(Ok(entries)) => {
                self.outline = entries;
                Task::none()
            }
            Message::OutlineLoaded(Err(e)) => {
                tracing::warn!("Could not load document outline: {e}");
                self.outline_open = false;
                Task::none()
            }
            Message::ToggleThumbnails => {
                self.thumbnails_open = !self.thumbnails_open;
                let mut tasks: Vec<Task<crate::app::Message>> = Vec::new();
                // Keep the document at the same position when the side panel
                // layout changes.
                if self.handle.is_some() && self.page_count > 0 {
                    tasks.push(operation::scroll_to(
                        self.scroll_id.clone(),
                        scrollable::AbsoluteOffset {
                            x: 0.0,
                            y: self.last_scroll_y,
                        },
                    ));
                }
                if self.thumbnails_open && self.thumbnail_pages.is_empty() {
                    if let Some(handle) = self.handle.clone() {
                        self.thumbnails_loading = true;
                        let count = self.page_count.min(THUMBNAIL_LIMIT);
                        tasks.push(Task::perform(
                            async move {
                                tokio::task::spawn_blocking(move || {
                                    render_thumbnail_batch(&handle, count)
                                })
                                .await
                                .unwrap_or_default()
                            },
                            |rendered| {
                                crate::app::Message::Viewer(Message::ThumbnailsRendered(rendered))
                            },
                        ));
                    }
                }
                match tasks.len() {
                    0 => Task::none(),
                    1 => tasks.remove(0),
                    _ => Task::batch(tasks),
                }
            }
            Message::ThumbnailsRendered(rendered) => {
                self.thumbnails_loading = false;
                for (index, data) in rendered {
                    self.thumbnail_pages
                        .insert(index, image::Handle::from_bytes(data));
                }
                Task::none()
            }
            Message::JumpToOutlinePage(page) => {
                if page < self.page_count {
                    self.jump_to(page, 0.0)
                } else {
                    Task::none()
                }
            }
            Message::MeasureDone(Err(e)) => {
                self.measuring = false;
                self.error = Some(e);
                Task::none()
            }
        }
    }

    fn insert_rendered(&mut self, page: RenderedPage) {
        let expected = target_width(self.zoom);
        if (page.width as i32 - expected).abs() > 2 {
            return;
        }
        let i = page.index;
        self.heights[i] = Some(page.height as f32);
        self.mark_geometry_dirty();
        self.page_bytes[i] = page.data.len();
        self.page_widths.insert(i, page.width as i32);
        let handle = image::Handle::from_rgba(page.width, page.height, page.data);
        self.pages.insert(i, handle);
        self.evict_pages();
    }

    fn insert_preview(&mut self, first: RenderedPage) {
        self.page_widths.insert(first.index, first.width as i32);
        let handle = image::Handle::from_rgba(first.width, first.height, first.data);
        self.pages.insert(first.index, handle);
    }

    fn evict_pages(&mut self) {
        let total: usize = self
            .pages
            .keys()
            .map(|&i| self.page_bytes.get(i).copied().unwrap_or(0))
            .sum();
        if total <= CACHE_BYTE_CAP {
            return;
        }
        let center = self.page_at_y(self.viewport_y + self.viewport_visible / 2.0);
        let mut candidates: Vec<usize> = self
            .pages
            .keys()
            .copied()
            .filter(|&i| i.abs_diff(center) > KEEP_RADIUS)
            .collect();
        candidates.sort_by_key(|&i| std::cmp::Reverse(i.abs_diff(center)));
        let mut freed = 0usize;
        for idx in candidates {
            if total - freed <= CACHE_BYTE_CAP {
                break;
            }
            if let Some(b) = self.page_bytes.get(idx).copied() {
                freed += b;
            }
            self.pages.remove(&idx);
        }
    }

    fn next_render_task(&mut self) -> Option<Task<crate::app::Message>> {
        if self.rendering
            || self.measuring
            || self.handle.is_none()
            || self.loading
            || self.page_count == 0
        {
            return None;
        }
        let center = self.page_at_y(self.viewport_y + self.viewport_visible / 2.0);
        let window_start = center.saturating_sub(HOLE_WINDOW);
        let window_end = (center + HOLE_WINDOW + 1).min(self.page_count);
        let target = target_width(self.zoom);
        for idx in window_start..window_end {
            let fresh = self.pages.contains_key(&idx)
                && self.page_widths.get(&idx).copied() == Some(target);
            if !fresh {
                return Some(self.spawn_render(idx));
            }
        }
        if self.render_cursor < self.render_limit {
            let idx = self.render_cursor;
            self.render_cursor += 1;
            return Some(self.spawn_render(idx));
        }
        None
    }

    fn spawn_render(&mut self, index: usize) -> Task<crate::app::Message> {
        self.rendering = true;
        let handle = self.handle.clone().expect("handle present");
        let width = target_width(self.zoom);
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || render_page(&handle, index, width))
                    .await
                    .map_err(|e| e.to_string())?
            },
            |res| crate::app::Message::Viewer(Message::PageRendered(res)),
        )
    }

    fn mark_geometry_dirty(&self) {
        self.offsets_dirty.set(true);
    }

    /// Recompute page offsets (top of each page) and the average height.
    fn rebuild_offsets(&self) {
        let mut sum = 0.0f32;
        let mut n = 0usize;
        for h in self.heights.iter().copied().flatten() {
            sum += h;
            n += 1;
        }
        let avg = if n > 0 {
            sum / n as f32
        } else {
            (BASE_WIDTH * self.zoom) * 1.4
        };
        self.cached_avg_height.set(avg);

        let gap = PAGE_GAP * self.zoom;
        let mut acc = PAD_TOP * self.zoom;
        let mut offsets = Vec::with_capacity(self.page_count + 1);
        for i in 0..self.page_count {
            offsets.push(acc);
            let h = self.heights.get(i).copied().flatten().unwrap_or(avg);
            acc += h + gap;
        }
        offsets.push(acc);
        *self.offsets.borrow_mut() = offsets;
        self.offsets_dirty.set(false);
    }

    fn offsets(&self) -> std::cell::Ref<'_, Vec<f32>> {
        if self.offsets_dirty.get() {
            self.rebuild_offsets();
        }
        self.offsets.borrow()
    }

    fn avg_page_height(&self) -> f32 {
        self.offsets();
        self.cached_avg_height.get()
    }

    fn page_at_y(&self, y: f32) -> usize {
        if self.page_count == 0 {
            return 0;
        }
        let offsets = self.offsets();
        match offsets[..self.page_count]
            .binary_search_by(|offset| offset.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal))
        {
            Ok(index) => index,
            Err(0) => 0,
            Err(index) => index - 1,
        }
    }

    fn all_heights_up_to(&self, i: usize) -> bool {
        (0..=i.min(self.page_count.saturating_sub(1)))
            .all(|k| self.heights.get(k).copied().flatten().is_some())
    }

    fn exact_offset_of(&self, i: usize) -> f32 {
        let offsets = self.offsets();
        offsets.get(i.min(self.page_count)).copied().unwrap_or(0.0)
    }

    fn estimated_offset_of(&self, i: usize) -> f32 {
        self.exact_offset_of(i)
    }

    fn content_height(&self) -> f32 {
        self.exact_offset_of(self.page_count) + PAD_BOTTOM * self.zoom
    }

    fn scroll_target(&self, y: f32) -> Option<f32> {
        if self.handle.is_none() || self.page_count == 0 || self.viewport_visible <= 0.0 {
            return None;
        }
        let max = (self.content_height() - self.viewport_visible).max(0.0);
        Some(y.clamp(0.0, max))
    }

    fn scroll_to_y(&self, y: f32) -> Option<Task<crate::app::Message>> {
        let y = self.scroll_target(y)?;
        Some(operation::scroll_to(
            self.scroll_id.clone(),
            scrollable::AbsoluteOffset { x: 0.0, y },
        ))
    }

    fn jump_to(&mut self, page: usize, offset_within_page: f32) -> Task<crate::app::Message> {
        if self.page_count == 0 || self.handle.is_none() {
            return Task::none();
        }
        let page = page.min(self.page_count - 1);
        if page + 1 > self.render_limit {
            self.render_limit = (page + 1).min(self.page_count);
        }
        if self.render_cursor < page {
            self.render_cursor = page;
        }

        let mut tasks: Vec<Task<crate::app::Message>> = Vec::new();
        if self.pages.contains_key(&page) && self.all_heights_up_to(page) {
            let y = self.exact_offset_of(page) + offset_within_page;
            tasks.push(operation::scroll_to(
                self.scroll_id.clone(),
                scrollable::AbsoluteOffset { x: 0.0, y },
            ));
        } else {
            let missing_count = (0..page)
                .filter(|&k| self.heights.get(k).copied().flatten().is_none())
                .count();
            if missing_count <= MEASURE_LIMIT && !self.measuring {
                self.measuring = true;
                self.pending_jump = Some(JumpTarget {
                    page,
                    offset_within_page,
                });
                let handle = self.handle.clone().expect("handle present");
                tasks.push(Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            handle
                                .page_heights(page as i32, BASE_WIDTH as i32)
                                .map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    |res| crate::app::Message::Viewer(Message::MeasureDone(res)),
                ));
            } else {
                let y = self.estimated_offset_of(page) + offset_within_page;
                tasks.push(operation::scroll_to(
                    self.scroll_id.clone(),
                    scrollable::AbsoluteOffset { x: 0.0, y },
                ));
            }
        }
        if let Some(t) = self.next_render_task() {
            tasks.push(t);
        }
        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
    }

    /// Task that loads the document outline when the contents panel is open
    /// but the outline has not been loaded yet.
    fn outline_load_task(&self) -> Option<Task<crate::app::Message>> {
        if !self.outline_open || !self.outline.is_empty() {
            return None;
        }
        let handle = self.handle.clone()?;
        Some(Task::perform(
            async move {
                tokio::task::spawn_blocking(move || handle.outline().map_err(|e| e.to_string()))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()))
            },
            |res| crate::app::Message::Viewer(Message::OutlineLoaded(res)),
        ))
    }

    fn set_zoom(&mut self, index: usize) -> Task<crate::app::Message> {
        let idx = index.min(ZOOM_STEPS.len() - 1);
        self.set_zoom_value(ZOOM_STEPS[idx])
    }

    fn set_zoom_value(&mut self, new_zoom: f32) -> Task<crate::app::Message> {
        let new_zoom = new_zoom.clamp(0.25, 3.0);
        if (new_zoom - self.zoom).abs() < f32::EPSILON {
            return Task::none();
        }
        let old_zoom = self.zoom;
        let ratio = new_zoom / old_zoom;
        let center = self.viewport_y + self.viewport_visible / 2.0;
        let anchor = self.page_at_y(center);
        let offset_old = (center - self.exact_offset_of(anchor)).max(0.0);
        self.zoom = new_zoom;
        for h in self.heights.iter_mut().flatten() {
            *h *= ratio;
        }
        self.mark_geometry_dirty();
        // Keep the previous page images: they are stretched to the new width
        // until the visible pages are re-rendered at the new zoom.
        self.render_cursor = 0;
        self.render_limit = self.page_count.min(MAX_PRELOAD_PAGES);
        if self.viewport_visible <= 0.0 {
            return self.next_render_task().unwrap_or_else(Task::none);
        }
        let target = zoom_center_target(
            self.exact_offset_of(anchor),
            offset_old,
            ratio,
            self.viewport_visible,
        );
        let mut tasks = vec![operation::scroll_to(
            self.scroll_id.clone(),
            scrollable::AbsoluteOffset {
                x: 0.0,
                y: target.max(0.0),
            },
        )];
        if let Some(t) = self.next_render_task() {
            tasks.push(t);
        }
        tasks.push(Task::done(crate::app::Message::ReaderZoomChanged(
            self.zoom,
        )));
        Task::batch(tasks)
    }

    /// Whether a saved reading position will be restored on load.
    pub fn has_saved_position(&self) -> bool {
        self.restore.is_some()
    }

    /// Apply the remembered zoom before the document has rendered.
    pub fn set_initial_zoom(&mut self, zoom: f32) {
        if self.handle.is_none() && zoom.is_finite() && zoom > 0.0 {
            self.zoom = zoom.clamp(0.25, 3.0);
        }
    }

    fn zoom_index(&self) -> usize {
        ZOOM_STEPS
            .iter()
            .position(|z| (*z - self.zoom).abs() < 1e-5)
            .unwrap_or(ZOOM_STEPS.len() / 2)
    }

    fn default_zoom_index(&self) -> usize {
        ZOOM_STEPS
            .iter()
            .position(|&z| (z - 1.0).abs() < 1e-5)
            .unwrap_or(ZOOM_STEPS.len() / 2)
    }

    fn run_search(&mut self) -> Task<crate::app::Message> {
        let query = self.search_query.trim().to_lowercase();
        if query.is_empty() {
            self.search_status = None;
            return Task::none();
        }
        if self.searching {
            return Task::none();
        }
        let Some(handle) = self.handle.clone() else {
            return Task::none();
        };
        self.searching = true;
        self.search_status = Some("Searching…".to_string());
        let page_count = self.page_count;
        let q = query.clone();
        Task::perform(
            async move {
                tokio::task::spawn_blocking(move || search_document(&handle, page_count, &q))
                    .await
                    .map_err(|e| e.to_string())
            },
            |res| crate::app::Message::Viewer(Message::SearchDone(res)),
        )
    }

    fn step_search(&mut self, delta: i64) -> Task<crate::app::Message> {
        if self.search_results.is_empty() {
            return Task::none();
        }
        let n = self.search_results.len() as i64;
        self.search_index = ((self.search_index as i64 + delta).rem_euclid(n)) as usize;
        let page = self.search_results[self.search_index];
        self.jump_to(page, 0.0)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let navbar = common::navbar(
            &self.doc.title,
            self.header_subtitle.clone(),
            Some(Message::Back),
        );

        let body: Element<'_, Message> = if self.loading {
            container(text("Opening document…").size(16))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else if let Some(e) = &self.error {
            container(
                column![
                    text(e).size(14).style(|theme: &iced::Theme| text::Style {
                        color: Some(tokens(theme).danger),
                    }),
                    button("Back").on_press(Message::Back),
                ]
                .spacing(12),
            )
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            self.viewer()
        };

        if self.reading_mode {
            // Reading mode hides the navbar as well.
            return body;
        }

        column![navbar, body]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn viewer(&self) -> Element<'_, Message> {
        if self.reading_mode {
            return self.reading_view();
        }
        let zoom_pct = (self.zoom * 100.0).round() as i64;
        let top_page = (self.page_at_y(self.viewport_y) + 1).min(self.page_count);
        let has_results = !self.search_results.is_empty();

        let zoom_pill = container(text(format!("{zoom_pct}%")).size(typography::SECONDARY))
            .padding(iced::Padding::new(6.0).horizontal(12.0))
            .style(|theme| {
                let t = tokens(theme);
                container::Style {
                    background: Some(Background::Color(t.surface_raised)),
                    border: Border {
                        color: t.border,
                        width: 1.0,
                        radius: radius::SM.into(),
                    },
                    ..Default::default()
                }
            });

        let search_field: Element<'_, Message> = {
            let input = text_input("Search in this document…", &self.search_query)
                .id(iced::widget::Id::new(SEARCH_INPUT_ID))
                .on_input(Message::SearchChanged)
                .on_submit(Message::SearchSubmit)
                .padding(iced::Padding {
                    top: 5.0,
                    right: if self.search_query.is_empty() {
                        10.0
                    } else {
                        34.0
                    },
                    bottom: 5.0,
                    left: 10.0,
                })
                .width(Length::Fixed(220.0))
                .style(common::text_input_style);
            if self.search_query.is_empty() {
                input.into()
            } else {
                let clear = container(common::icon_button(
                    "Clear search",
                    "×",
                    14.0,
                    None,
                    Message::SearchClear,
                ))
                .width(Length::Fixed(220.0))
                .height(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right)
                .align_y(iced::alignment::Vertical::Center)
                .padding(iced::Padding::new(0.0).right(4.0));
                iced::widget::stack![input, clear].into()
            }
        };

        // Grouped toolbar: each row is a labelled cluster of related controls.
        let toolbar = column![
            row![
                common::section_label("Zoom"),
                common::icon_button("Zoom out", "-", 14.0, None, Message::ZoomOut),
                zoom_pill,
                common::icon_button("Zoom in", "+", 14.0, None, Message::ZoomIn),
                common::subtle_button("Reset").on_press(Message::ResetZoom),
                common::subtle_button("Fit width").on_press(Message::FitWidth),
                common::subtle_button("Fit page").on_press(Message::FitPage),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            row![
                common::section_label("Navigate"),
                text(format!("Page {top_page}/{count}", count = self.page_count))
                    .size(typography::SECONDARY)
                    .style(|theme: &iced::Theme| text::Style {
                        color: Some(tokens(theme).text_muted),
                    }),
                text_input("Page", &self.page_input)
                    .on_input(Message::PageInputChanged)
                    .on_submit(Message::PageInputSubmit)
                    .width(Length::Fixed(60.0))
                    .style(common::text_input_style),
                common::subtle_button("Go").on_press(Message::PageInputSubmit),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            row![
                common::section_label("Search"),
                search_field,
                common::subtle_button("Search").on_press(Message::SearchSubmit),
                common::subtle_button("↑")
                    .on_press_maybe(has_results.then_some(Message::SearchPrev)),
                common::subtle_button("↓")
                    .on_press_maybe(has_results.then_some(Message::SearchNext)),
                Space::new().width(Length::Fill),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            row![
                common::section_label("Panels"),
                common::subtle_button("Contents").on_press(Message::ToggleOutline),
                common::subtle_button("Thumbnails").on_press(Message::ToggleThumbnails),
                common::subtle_button("Fullscreen").on_press(Message::ToggleFullscreen),
                common::subtle_button("Open externally").on_press(Message::OpenExternally),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(8);

        let toolbar_bar =
            common::elevated_bar(toolbar.padding(iced::Padding::new(8.0).left(16.0).right(16.0)));

        let status: Element<'_, Message> = {
            let status_text = if self.searching {
                text("Searching…").size(12)
            } else if let Some(s) = &self.search_status {
                text(s).size(12)
            } else if !self.search_results.is_empty() {
                text(format!(
                    "Result {}/{}",
                    self.search_index + 1,
                    self.search_results.len()
                ))
                .size(12)
            } else {
                text("").size(12)
            };
            status_text
                .style(|theme: &iced::Theme| text::Style {
                    color: Some(tokens(theme).text_muted),
                })
                .into()
        };

        let scroll = self.document_scroll();

        let mut content_row = Row::new().height(Length::Fill);
        if self.outline_open {
            content_row = content_row.push(self.outline_panel());
        }
        if self.thumbnails_open {
            content_row = content_row.push(self.thumbnail_panel());
        }
        if self.search_results_open && !self.search_results.is_empty() {
            content_row = content_row.push(self.search_panel());
        }
        content_row = content_row.push(
            container(scroll)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style {
                    background: Some(iced::Background::Color(iced::Color::WHITE)),
                    ..Default::default()
                }),
        );

        column![
            toolbar_bar,
            row![status].padding(iced::Padding::new(0.0).left(16.0).right(16.0)),
            content_row,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn document_scroll(&self) -> Element<'_, Message> {
        Scrollable::new(self.pages_view())
            .id(self.scroll_id.clone())
            .on_scroll(|vp| {
                let abs = vp.absolute_offset();
                Message::ViewportChanged(abs.y, vp.bounds().height)
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(scrollable::Direction::Both {
                vertical: scrollable::Scrollbar::default(),
                horizontal: scrollable::Scrollbar::default(),
            })
            .into()
    }

    /// Immersive reading view: document only, plus an auto-hiding HUD.
    fn reading_view(&self) -> Element<'_, Message> {
        let top_page = (self.page_at_y(self.viewport_y) + 1).min(self.page_count);
        let zoom_pct = (self.zoom * 100.0).round() as i64;

        let document = container(self.document_scroll())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::WHITE)),
                ..Default::default()
            });

        // When hidden, show only the document (no reserved gap / no overlay).
        if !self.reading_controls_visible {
            return document.into();
        }

        let hud = container(
            row![
                text(format!("Page {top_page}/{}", self.page_count))
                    .size(13)
                    .style(|theme: &iced::Theme| text::Style {
                        color: Some(tokens(theme).text),
                    }),
                Space::new().width(Length::Fill),
                common::subtle_button("-").on_press(Message::ZoomOut),
                text(format!("{zoom_pct}%"))
                    .size(12)
                    .style(|theme: &iced::Theme| text::Style {
                        color: Some(tokens(theme).text_muted),
                    }),
                common::subtle_button("+").on_press(Message::ZoomIn),
                common::subtle_button("Exit fullscreen").on_press(Message::ExitReadingMode),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        )
        .width(Length::Fill)
        .padding(iced::Padding::new(6.0).horizontal(16.0))
        .style(|theme: &iced::Theme| {
            let t = tokens(theme);
            container::Style {
                background: Some(Background::Color(t.surface)),
                border: Border {
                    color: t.border,
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            }
        });

        column![hud, document]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn search_panel(&self) -> Element<'_, Message> {
        let header = container(
            row![
                text("Results").size(12),
                text("").width(Length::Fill),
                common::subtle_button("×").on_press(Message::ToggleSearchResults),
            ]
            .align_y(iced::Alignment::Center),
        )
        .padding(iced::Padding::new(10.0).left(10.0).right(10.0).bottom(6.0));

        let mut list = Column::new()
            .spacing(4)
            .padding(iced::Padding::new(0.0).left(10.0).right(10.0).bottom(10.0));
        for (index, page) in self.search_results.iter().enumerate() {
            let active = index == self.search_index;
            let snippet = self.search_snippets.get(page).cloned().unwrap_or_default();
            list = list.push(
                button(
                    column![
                        text(format!("Page {}", page + 1)).size(12),
                        text(snippet).size(10),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                )
                .width(Length::Fill)
                .padding(iced::Padding::new(4.0).horizontal(6.0))
                .style(common::nav_item_style(active))
                .on_press(Message::JumpToSearchResult(index)),
            );
        }

        container(column![header, scrollable(list).height(Length::Fill)])
            .width(Length::Fixed(220.0))
            .height(Length::Fill)
            .style(common::sidebar_style())
            .into()
    }

    fn thumbnail_panel(&self) -> Element<'_, Message> {
        let mut list = Column::new().spacing(10).padding(10);
        if self.thumbnails_loading && self.thumbnail_pages.is_empty() {
            list = list.push(text("Rendering thumbnails…").size(11));
        }
        for index in 0..self.page_count.min(THUMBNAIL_LIMIT) {
            let current = index == self.current_page;
            let page_preview: Element<'_, Message> = match self.thumbnail_pages.get(&index) {
                Some(handle) => container(
                    image::Image::new(handle.clone())
                        .content_fit(iced::ContentFit::Contain)
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .width(Length::Fixed(120.0))
                .height(Length::Fixed(160.0))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(|theme: &iced::Theme| {
                    let t = tokens(theme);
                    container::Style {
                        background: Some(iced::Background::Color(t.card)),
                        border: iced::Border {
                            color: t.border,
                            width: 1.0,
                            radius: crate::theme::radius::SM.into(),
                        },
                        ..Default::default()
                    }
                })
                .into(),
                None => container(text(format!("{}", index + 1)).size(12))
                    .width(Length::Fixed(120.0))
                    .height(Length::Fixed(160.0))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .style(common::card_style())
                    .into(),
            };

            let label =
                text(format!("{}", index + 1))
                    .size(11)
                    .style(move |theme: &iced::Theme| iced::widget::text::Style {
                        color: Some(if current {
                            tokens(theme).accent
                        } else {
                            tokens(theme).text_muted
                        }),
                    });

            list = list.push(
                button(
                    column![page_preview, label]
                        .spacing(6)
                        .align_x(iced::Alignment::Center),
                )
                .padding(6)
                .style(move |theme: &iced::Theme, status| {
                    let t = tokens(theme);
                    let border_color = if current {
                        t.accent
                    } else if matches!(status, button::Status::Hovered) {
                        t.border_strong
                    } else {
                        iced::Color::TRANSPARENT
                    };
                    button::Style {
                        background: if current {
                            Some(iced::Background::Color(iced::Color {
                                a: 0.12,
                                ..t.accent
                            }))
                        } else if matches!(status, button::Status::Hovered) {
                            Some(iced::Background::Color(t.surface_raised))
                        } else {
                            None
                        },
                        text_color: t.text_muted,
                        border: iced::Border {
                            color: border_color,
                            width: if current { 2.0 } else { 1.0 },
                            radius: crate::theme::radius::SM.into(),
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::JumpToOutlinePage(index)),
            );
        }

        container(scrollable(list))
            .width(Length::Fixed(170.0))
            .height(Length::Fill)
            .style(common::sidebar_style())
            .into()
    }

    fn outline_panel(&self) -> Element<'_, Message> {
        let entries =
            self.outline
                .iter()
                .fold(Column::new().spacing(2).padding(10), |col, entry| {
                    let indent = 8.0 + entry.depth.max(0) as f32 * 12.0;
                    col.push(
                        button(text(&entry.title).size(12))
                            .width(Length::Fill)
                            .padding(iced::Padding::new(4.0).left(indent).right(8.0))
                            .style(common::nav_item_style(false))
                            .on_press_maybe(
                                (entry.page >= 0)
                                    .then_some(Message::JumpToOutlinePage(entry.page as usize)),
                            ),
                    )
                });

        container(scrollable(entries))
            .width(Length::Fixed(240.0))
            .height(Length::Fill)
            .style(common::sidebar_style())
            .into()
    }

    /// Page window to build, plus spacer heights for pages outside it.
    fn visible_page_window(&self) -> (usize, usize, f32, f32) {
        if self.page_count == 0 {
            return (0, 0, 0.0, 0.0);
        }
        const BUFFER: usize = 3;
        let (first, last) = if self.viewport_visible <= 0.0 {
            (0, 10.min(self.page_count - 1))
        } else {
            (
                self.page_at_y(self.viewport_y),
                self.page_at_y(self.viewport_y + self.viewport_visible),
            )
        };
        let start = first.saturating_sub(BUFFER);
        let end = (last + BUFFER + 1).min(self.page_count);

        let zoom = self.zoom;
        let gap = PAGE_GAP * zoom;
        let top_space = if start > 0 {
            (self.exact_offset_of(start) - PAD_TOP * zoom - gap).max(0.0)
        } else {
            0.0
        };
        let bottom_space = if end < self.page_count {
            (self.content_height() - PAD_BOTTOM * zoom - self.exact_offset_of(end) - gap).max(0.0)
        } else {
            0.0
        };
        (start, end, top_space, bottom_space)
    }

    fn pages_view(&self) -> Element<'_, Message> {
        let page_width = target_width(self.zoom) as f32;
        let current = self.search_results.get(self.search_index).copied();
        let (start, end, top_space, bottom_space) = self.visible_page_window();

        let mut col = Column::new()
            .spacing(PAGE_GAP * self.zoom)
            .padding(
                iced::Padding::new(0.0)
                    .top(PAD_TOP * self.zoom)
                    .bottom(PAD_BOTTOM * self.zoom),
            )
            .width(Length::Fixed(page_width));

        if top_space > 0.0 {
            col = col.push(
                Space::new()
                    .width(Length::Fill)
                    .height(Length::Fixed(top_space)),
            );
        }

        let avg_h = self.avg_page_height();

        for i in start..end {
            let page_width = Length::Fixed(page_width);
            let Some(handle) = self.pages.get(&i) else {
                let h = self.heights.get(i).copied().flatten().unwrap_or(avg_h);
                col = col.push(
                    container(Column::new())
                        .width(page_width)
                        .height(Length::Fixed(h)),
                );
                continue;
            };
            let h = self.heights.get(i).copied().flatten().unwrap_or(avg_h);
            let mut page_layer: Element<'_, Message> =
                image::Image::new(handle.clone()).width(page_width).into();
            if let Some(rects) = self.search_highlights.get(&i) {
                if !rects.is_empty() {
                    page_layer = iced::widget::stack([
                        page_layer,
                        canvas::Canvas::new(HighlightProgram {
                            rects: rects.clone(),
                        })
                        .width(page_width)
                        .height(Length::Fixed(h))
                        .into(),
                    ])
                    .into();
                }
            }
            col = col.push(if current == Some(i) {
                container(page_layer).style(|_| container::Style {
                    border: iced::Border {
                        color: iced::Color::from_rgb(0.3, 0.6, 1.0),
                        width: 2.0,
                        ..Default::default()
                    },
                    ..Default::default()
                })
            } else {
                container(page_layer)
            });
        }

        if bottom_space > 0.0 {
            col = col.push(
                Space::new()
                    .width(Length::Fill)
                    .height(Length::Fixed(bottom_space)),
            );
        }

        col.into()
    }
}

#[cfg(test)]
mod tests;
