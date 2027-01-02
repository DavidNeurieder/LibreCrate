use iced::{Element, Subscription, Task, Theme};
use std::collections::VecDeque;
#[cfg(target_os = "linux")]
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::config::Config;
use crate::dnd;
use crate::screens::{self, Navigation};
use crate::theme::ThemePreference;
use crate::widgets::{app_shell, sidebar};

#[cfg(target_os = "linux")]
struct DndPending(Arc<Mutex<VecDeque<PathBuf>>>);

#[cfg(target_os = "linux")]
impl Clone for DndPending {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

#[cfg(target_os = "linux")]
impl Hash for DndPending {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.0).hash(state);
    }
}

#[allow(clippy::large_enum_variant)]
pub enum Screen {
    FirstRun(screens::first_run::State),
    Unlock(screens::unlock::State),
    Library(screens::library::State),
    Settings(screens::settings::State),
    Export(screens::export::State),
    ExportDocs(screens::export_docs::State),
    Viewer(screens::viewer::State),
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum Message {
    FirstRun(screens::first_run::Message),
    Unlock(screens::unlock::Message),
    Library(screens::library::Message),
    Settings(screens::settings::Message),
    Export(screens::export::Message),
    ExportDocs(screens::export_docs::Message),
    Viewer(screens::viewer::Message),
    Navigate(Navigation),
    FileDropped(PathBuf),
    FilesHovered,
    FilesHoveredLeft,
    #[cfg(target_os = "linux")]
    WindowReady(Option<u32>),
    ThemeChanged(ThemePreference),
    ToggleFullscreen,
    PreviousWindowMode(iced::window::Mode),
    WindowCloseRequested(iced::window::Id),
    ReaderZoomChanged(f32),
    SavedSearchesChanged(Vec<crate::config::SavedSearch>),
    IdleTick,
    UserActivity,
    WindowFocused,
    WindowUnfocused,
    SecuritySettingsChanged(crate::config::SecuritySettings),
    LockNow,
    IdleWarningDismiss,
    Sidebar(sidebar::SidebarAction),
    WindowResized(f32),
    SidebarCompactToggled,
}

pub struct App {
    pub screen: Screen,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub dnd: dnd::Dnd,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub dnd_pending: Arc<Mutex<VecDeque<PathBuf>>>,
    pub viewer_cache: VecDeque<screens::viewer::CachedViewer>,
    pub config: Config,
    pub theme: ThemePreference,
    pub fullscreen: bool,
    /// Window mode captured just before entering fullscreen reading mode.
    pub previous_window_mode: Option<iced::window::Mode>,
    /// File passed on the command line, opened once the vault is unlocked.
    pub pending_open: Option<PathBuf>,
    pub idle_lock: vault_native::security::idle_lock::IdleLockState,
    pub idle_warning: Option<u64>,
    /// Cached sidebar data so the shell renders consistently on every screen.
    pub sidebar_snapshot: sidebar::SidebarSnapshot,
    /// Last active library filter (kept across settings/export screens).
    pub library_filter: screens::library::LibraryFilter,
    /// Latest known window width, used for automatic compact sidebar mode.
    pub window_width: f32,
}

const VIEWER_CACHE_MAX: usize = 2;
const VIEWER_SCROLL_STEP: f32 = 50.0;

fn now_ms() -> u64 {
    // Monotonic clock anchored at process start.
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let start = START.get_or_init(std::time::Instant::now);
    start.elapsed().as_millis() as u64
}

/// Detects a desktop sleep/resume gap between periodic ticks (best-effort on
/// platforms without a portable suspend event).
fn check_resume_gap(app: &mut App, now: u64) -> Task<Message> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST_TICK_MS: AtomicU64 = AtomicU64::new(0);
    let previous = LAST_TICK_MS.swap(now, Ordering::Relaxed);
    if previous > 0
        && now.saturating_sub(previous) > 60_000
        && app.idle_lock.config().lock_on_suspend
    {
        use vault_native::security::idle_lock::{IdleLockEvent, LifecycleEvent};
        let _ = app.idle_lock.handle_event(
            IdleLockEvent::Lifecycle(LifecycleEvent::SystemSuspended),
            previous,
        );
        let action = app
            .idle_lock
            .handle_event(IdleLockEvent::Lifecycle(LifecycleEvent::SystemResumed), now);
        return apply_idle_action(app, action);
    }
    Task::none()
}

fn is_unlocked_screen(app: &App) -> bool {
    matches!(
        app.screen,
        Screen::Library(_)
            | Screen::Settings(_)
            | Screen::Export(_)
            | Screen::ExportDocs(_)
            | Screen::Viewer(_)
    )
}

impl App {
    pub fn vault(&self) -> Option<std::sync::Arc<crate::vault::Vault>> {
        match &self.screen {
            Screen::Library(s) => Some(s.vault.clone()),
            Screen::Settings(s) => Some(s.vault.clone()),
            Screen::Export(s) => Some(s.vault.clone()),
            Screen::ExportDocs(s) => Some(s.vault.clone()),
            Screen::Viewer(s) => Some(s.vault_arc()),
            _ => None,
        }
    }

    pub fn sync_sidebar(&mut self) {
        if let Screen::Library(state) = &self.screen {
            self.sidebar_snapshot = sidebar::SidebarSnapshot::from_library(state);
            self.library_filter = state.filter.clone();
        }
    }

    pub fn compact_sidebar(&self) -> bool {
        self.config.sidebar_compact || (self.window_width > 0.0 && self.window_width < 860.0)
    }

    pub fn vault_name(&self) -> String {
        self.config
            .vault_dir
            .as_ref()
            .and_then(|dir| dir.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "Vault".to_string())
    }

    pub fn security_status(&self) -> String {
        let security = &self.config.security;
        let mut status = if security.auto_lock_enabled {
            format!("Auto-lock {} min", security.timeout_minutes.unwrap_or(15))
        } else {
            "Auto-lock off".to_string()
        };
        if security.lock_on_suspend {
            status.push_str(" · suspend");
        }
        status
    }
}

fn lock_vault(
    app: &mut App,
    reason: vault_native::security::idle_lock::LockReason,
) -> Task<Message> {
    use vault_native::security::idle_lock::LockReason;
    let message = match reason {
        LockReason::Manual => "Vault locked.",
        LockReason::Timeout => "Vault locked due to inactivity.",
        LockReason::BackgroundTimeout => "Vault locked after inactivity in background.",
        LockReason::SuspendResume => "Vault locked after system resume.",
    };
    // Persist viewer position best-effort before dropping state.
    if let Screen::Viewer(state) = &mut app.screen {
        state.persist_now();
    }
    // Drop cached viewer state (holds PdfHandle/temp dirs).
    app.viewer_cache.clear();
    app.pending_open = None;
    app.idle_warning = None;
    app.idle_lock.mark_locked();

    // Best-effort close DB and clear in-memory vault state.
    let vault = match &app.screen {
        Screen::Library(s) => Some(s.vault.clone()),
        Screen::Settings(s) => Some(s.vault.clone()),
        Screen::Export(s) => Some(s.vault.clone()),
        Screen::ExportDocs(s) => Some(s.vault.clone()),
        Screen::Viewer(s) => Some(s.vault_arc()),
        _ => None,
    };
    if let Some(vault) = vault {
        // lock() closes DB and zeroizes key; also drop decrypted temp files handled by drop paths.
        let _ = vault.db.lock();
    }

    // Leave fullscreen reading mode if active.
    let mut tasks: Vec<Task<Message>> = Vec::new();
    if app.fullscreen {
        app.fullscreen = false;
        let mode = app
            .previous_window_mode
            .take()
            .unwrap_or(iced::window::Mode::Windowed);
        tasks.push(iced::window::latest().and_then(move |id| iced::window::set_mode(id, mode)));
    }

    let mut unlock = screens::unlock::State::new();
    unlock.error = Some(message.to_string());
    app.screen = Screen::Unlock(unlock);
    tasks.push(screens::unlock::State::focus_password());
    Task::batch(tasks)
}

fn apply_idle_action(
    app: &mut App,
    action: vault_native::security::idle_lock::IdleLockAction,
) -> Task<Message> {
    match action {
        vault_native::security::idle_lock::IdleLockAction::None => Task::none(),
        vault_native::security::idle_lock::IdleLockAction::ShowWarning { seconds_remaining } => {
            app.idle_warning = Some(seconds_remaining);
            Task::none()
        }
        vault_native::security::idle_lock::IdleLockAction::HideWarning => {
            app.idle_warning = None;
            Task::none()
        }
        vault_native::security::idle_lock::IdleLockAction::LockNow { reason } => {
            lock_vault(app, reason)
        }
    }
}

fn note_idle_event(
    app: &mut App,
    event: vault_native::security::idle_lock::IdleLockEvent,
) -> Task<Message> {
    if !is_unlocked_screen(app) {
        // Keep state coherent when locked.
        if matches!(
            event,
            vault_native::security::idle_lock::IdleLockEvent::ManualLock
        ) {
            // already locked-ish; just show unlock
            let unlock = screens::unlock::State::new();
            app.screen = Screen::Unlock(unlock);
        }
        return Task::none();
    }
    let action = app.idle_lock.handle_event(event, now_ms());
    apply_idle_action(app, action)
}

/// First non-flag command-line argument that points at an existing path.
fn pending_open_from_args(args: impl Iterator<Item = String>) -> Option<PathBuf> {
    args.filter(|arg| !arg.starts_with('-'))
        .map(PathBuf::from)
        .find(|path| path.exists())
}

pub fn boot() -> (App, Task<Message>) {
    let config = Config::load();
    let initial_window_width = config.window_width as f32;
    let theme = ThemePreference::from_config(&config.theme);
    let pending_open = pending_open_from_args(std::env::args().skip(1));

    let dnd = dnd::Dnd::new();
    let dnd_pending = dnd.pending();
    let idle_lock = vault_native::security::idle_lock::IdleLockState::new(
        config.security.to_idle_lock_config(),
        now_ms(),
    );

    let vault_exists = config
        .vault_dir
        .as_ref()
        .map(|d| {
            let enc = d.join("encryption");
            enc.join("wrapped_master_key").exists() || enc.join("master_key").exists()
        })
        .unwrap_or(false);

    // Request the X11 window XID after the window is created (Linux only;
    // other platforms use winit FileDropped events via drop_event_handler).
    #[cfg(target_os = "linux")]
    let xid_task: Task<Option<u32>> = iced::window::latest().then(|maybe_id| match maybe_id {
        Some(id) => iced::window::run(id, |window| match window.window_handle().ok() {
            Some(handle) => match handle.as_raw() {
                iced::window::raw_window_handle::RawWindowHandle::Xlib(h) => Some(h.window as u32),
                iced::window::raw_window_handle::RawWindowHandle::Xcb(h) => Some(h.window.get()),
                _ => None,
            },
            None => None,
        }),
        None => Task::done(None),
    });
    #[cfg(not(target_os = "linux"))]
    let xid_task: Task<Option<u32>> = Task::none();

    if vault_exists {
        let unlock = screens::unlock::State::new();
        let focus_task = screens::unlock::State::focus_password();
        (
            App {
                screen: Screen::Unlock(unlock),
                dnd,
                dnd_pending,
                viewer_cache: VecDeque::new(),
                config,
                theme,
                fullscreen: false,
                previous_window_mode: None,
                pending_open,
                idle_lock,
                idle_warning: None,
                sidebar_snapshot: sidebar::SidebarSnapshot::default(),
                library_filter: screens::library::LibraryFilter::All,
                window_width: initial_window_width,
            },
            {
                #[cfg(target_os = "linux")]
                {
                    Task::batch([xid_task.map(Message::WindowReady), focus_task])
                }
                #[cfg(not(target_os = "linux"))]
                {
                    let _ = xid_task;
                    focus_task
                }
            },
        )
    } else {
        let first_run = screens::first_run::State::new();
        (
            App {
                screen: Screen::FirstRun(first_run),
                dnd,
                dnd_pending,
                viewer_cache: VecDeque::new(),
                config,
                theme,
                fullscreen: false,
                previous_window_mode: None,
                pending_open,
                idle_lock,
                idle_warning: None,
                sidebar_snapshot: sidebar::SidebarSnapshot::default(),
                library_filter: screens::library::LibraryFilter::All,
                window_width: initial_window_width,
            },
            {
                #[cfg(target_os = "linux")]
                {
                    xid_task.map(Message::WindowReady)
                }
                #[cfg(not(target_os = "linux"))]
                {
                    xid_task.discard()
                }
            },
        )
    }
}

pub fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::FirstRun(msg) => {
            if let Screen::FirstRun(ref mut state) = app.screen {
                let task = state.update(msg);
                return task;
            }
            Task::none()
        }
        Message::Unlock(msg) => {
            if let Screen::Unlock(ref mut state) = app.screen {
                let task = state.update(msg);
                return task;
            }
            Task::none()
        }
        Message::Library(msg) => {
            if let Screen::Library(ref mut state) = app.screen {
                let persist = matches!(
                    msg,
                    screens::library::Message::ViewModeChanged(_)
                        | screens::library::Message::SortChanged(_)
                        | screens::library::Message::ToggleDetailsPanel
                        | screens::library::Message::SaveSearch
                        | screens::library::Message::RemoveSavedSearch(_)
                );
                let task = state.update(msg);
                if persist {
                    app.config.library_view_mode = match state.view_mode {
                        screens::library::ViewMode::Grid => crate::config::LibraryViewMode::Grid,
                        screens::library::ViewMode::List => crate::config::LibraryViewMode::List,
                    };
                    app.config.library_sort = state.sort_option.to_config();
                    app.config.details_panel_open = state.details_panel_open;
                    app.config.saved_searches = state.saved_searches.clone();
                    app.config.save_preferences_quietly();
                }
                app.sync_sidebar();
                return task;
            }
            Task::none()
        }
        Message::Settings(msg) => {
            if let Screen::Settings(ref mut state) = app.screen {
                let persist = matches!(
                    &msg,
                    screens::settings::Message::LibraryViewModeChanged(_)
                        | screens::settings::Message::LibrarySortChanged(_)
                );
                let task = state.update(msg);
                if persist {
                    app.config.library_view_mode = state.library_view_mode;
                    app.config.library_sort = state.library_sort;
                    app.config.save_preferences_quietly();
                }
                return task;
            }
            Task::none()
        }
        Message::Export(msg) => {
            if let Screen::Export(ref mut state) = app.screen {
                let task = state.update(msg);
                return task;
            }
            Task::none()
        }
        Message::ExportDocs(msg) => {
            if let Screen::ExportDocs(ref mut state) = app.screen {
                let task = state.update(msg);
                return task;
            }
            Task::none()
        }
        Message::Viewer(msg) => {
            if let Screen::Viewer(ref mut state) = app.screen {
                // Escape in fullscreen reading mode leaves reading mode first;
                // only a second Escape exits the viewer back to the library.
                if matches!(msg, screens::viewer::Message::Back) && state.is_reading_mode() {
                    return update(app, Message::ToggleFullscreen);
                }
                let task = state.update(msg);
                return task;
            }
            Task::none()
        }
        Message::Navigate(nav) => {
            let was_unlocked = is_unlocked_screen(app);
            let task = handle_navigation(app, nav);
            if !was_unlocked && is_unlocked_screen(app) {
                app.idle_lock.mark_unlocked(now_ms());
                app.idle_warning = None;
            }
            // Opening viewer counts as activity / reading session.
            if is_unlocked_screen(app) {
                let _ = app.idle_lock.handle_event(
                    vault_native::security::idle_lock::IdleLockEvent::Activity(
                        vault_native::security::idle_lock::ActivityKind::Navigation,
                    ),
                    now_ms(),
                );
                if matches!(app.screen, Screen::Viewer(_)) {
                    let _ = app.idle_lock.handle_event(
                        vault_native::security::idle_lock::IdleLockEvent::Reading(
                            vault_native::security::idle_lock::ReadingEvent::Started,
                        ),
                        now_ms(),
                    );
                } else {
                    let _ = app.idle_lock.handle_event(
                        vault_native::security::idle_lock::IdleLockEvent::Reading(
                            vault_native::security::idle_lock::ReadingEvent::Stopped,
                        ),
                        now_ms(),
                    );
                }
            }
            task
        }
        Message::WindowCloseRequested(id) => {
            if let Screen::Viewer(state) = &mut app.screen {
                state.persist_now();
            }
            iced::window::close(id)
        }
        Message::ToggleFullscreen => {
            app.fullscreen = !app.fullscreen;
            let mut tasks: Vec<Task<Message>> = Vec::new();
            if let Screen::Viewer(ref mut state) = app.screen {
                tasks.push(state.toggle_reading_mode());
            }
            if app.fullscreen {
                // Capture the current mode before requesting fullscreen so the
                // exact previous mode can be restored on exit.
                let query = iced::window::latest()
                    .and_then(iced::window::mode)
                    .map(Message::PreviousWindowMode);
                let set = iced::window::latest()
                    .and_then(|id| iced::window::set_mode(id, iced::window::Mode::Fullscreen));
                tasks.push(query.chain(set));
            } else {
                let mode = app
                    .previous_window_mode
                    .take()
                    .unwrap_or(iced::window::Mode::Windowed);
                tasks.push(
                    iced::window::latest().and_then(move |id| iced::window::set_mode(id, mode)),
                );
            }
            Task::batch(tasks)
        }
        Message::PreviousWindowMode(mode) => {
            app.previous_window_mode = Some(mode);
            Task::none()
        }
        Message::SavedSearchesChanged(saved) => {
            app.config.saved_searches = saved;
            if let Err(error) = app.config.save() {
                tracing::warn!("Could not persist saved searches: {error}");
            }
            Task::none()
        }
        Message::IdleTick => {
            if !is_unlocked_screen(app) {
                return Task::none();
            }
            let now = now_ms();
            let resume_task = check_resume_gap(app, now);
            if app.idle_lock.is_locked() {
                return resume_task;
            }
            let action = app.idle_lock.evaluate(now);
            Task::batch([resume_task, apply_idle_action(app, action)])
        }
        Message::UserActivity => {
            let kind = if matches!(app.screen, Screen::Viewer(_)) {
                vault_native::security::idle_lock::ActivityKind::ReadingInteraction
            } else {
                vault_native::security::idle_lock::ActivityKind::PointerClick
            };
            note_idle_event(
                app,
                vault_native::security::idle_lock::IdleLockEvent::Activity(kind),
            )
        }
        Message::WindowFocused => note_idle_event(
            app,
            vault_native::security::idle_lock::IdleLockEvent::Lifecycle(
                vault_native::security::idle_lock::LifecycleEvent::WindowFocused,
            ),
        ),
        Message::WindowUnfocused => note_idle_event(
            app,
            vault_native::security::idle_lock::IdleLockEvent::Lifecycle(
                vault_native::security::idle_lock::LifecycleEvent::WindowUnfocused,
            ),
        ),
        Message::SecuritySettingsChanged(settings) => {
            app.config.security = settings.normalized();
            if let Err(error) = app.config.save() {
                tracing::warn!("Could not persist security settings: {error}");
            }
            let action = app.idle_lock.handle_event(
                vault_native::security::idle_lock::IdleLockEvent::ConfigChanged(
                    app.config.security.to_idle_lock_config(),
                ),
                now_ms(),
            );
            apply_idle_action(app, action)
        }
        Message::LockNow => note_idle_event(
            app,
            vault_native::security::idle_lock::IdleLockEvent::ManualLock,
        ),
        Message::IdleWarningDismiss => note_idle_event(
            app,
            vault_native::security::idle_lock::IdleLockEvent::Activity(
                vault_native::security::idle_lock::ActivityKind::PointerClick,
            ),
        ),
        Message::Sidebar(action) => handle_sidebar(app, action),
        Message::WindowResized(width) => {
            app.window_width = width;
            if let Screen::Library(state) = &mut app.screen {
                state.set_window_width(width);
            }
            Task::none()
        }
        Message::SidebarCompactToggled => {
            app.config.sidebar_compact = !app.config.sidebar_compact;
            app.config.save_preferences_quietly();
            Task::none()
        }
        Message::ReaderZoomChanged(zoom) => {
            app.config.viewer_zoom = zoom;
            if let Err(error) = app.config.save() {
                tracing::warn!("Could not persist reader zoom: {error}");
            }
            Task::none()
        }
        Message::ThemeChanged(preference) => {
            app.theme = preference;
            app.config.theme = preference.as_str().to_string();
            if let Err(error) = app.config.save() {
                tracing::warn!("Could not persist theme preference: {error}");
            }
            Task::none()
        }
        #[cfg(target_os = "linux")]
        Message::WindowReady(Some(xid)) => {
            app.dnd.start(xid);
            Task::none()
        }
        #[cfg(target_os = "linux")]
        Message::WindowReady(None) => {
            tracing::warn!("Could not extract X11 window ID for DnD");
            Task::none()
        }
        Message::FileDropped(path) => {
            if let Screen::Library(ref mut state) = app.screen {
                state.drag_hovering = false;
                state.import_status = Some(screens::library::ImportStatus::Importing);
                state.error = None;
                let vault = state.vault.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(
                            move || -> Result<screens::library::ImportReport, String> {
                                let paths = screens::library::collect_import_paths(path)?;
                                Ok(screens::library::import_paths(&vault, paths))
                            },
                        )
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    |result| Message::Library(screens::library::Message::DropResult(result)),
                );
            }
            Task::none()
        }
        Message::FilesHovered => {
            if let Screen::Library(ref mut state) = app.screen {
                state.drag_hovering = true;
            }
            Task::none()
        }
        Message::FilesHoveredLeft => {
            if let Screen::Library(ref mut state) = app.screen {
                state.drag_hovering = false;
            }
            Task::none()
        }
    }
}

fn viewer_window_size_task() -> Task<Message> {
    iced::window::latest()
        .and_then(iced::window::size)
        .map(|size| {
            Message::Viewer(screens::viewer::Message::ViewportSize(
                size.width,
                size.height,
            ))
        })
}

fn handle_sidebar(app: &mut App, action: sidebar::SidebarAction) -> Task<Message> {
    use sidebar::SidebarAction;
    match action {
        SidebarAction::SelectFilter(filter) => {
            if matches!(app.screen, Screen::Library(_)) {
                update(
                    app,
                    Message::Library(screens::library::Message::FilterSelected(filter)),
                )
            } else if let Some(vault) = app.vault() {
                let task = handle_navigation(app, Navigation::Library(vault));
                let select = update(
                    app,
                    Message::Library(screens::library::Message::FilterSelected(filter)),
                );
                Task::batch([task, select])
            } else {
                Task::none()
            }
        }
        SidebarAction::RunSavedSearch(query) => {
            if matches!(app.screen, Screen::Library(_)) {
                update(
                    app,
                    Message::Library(screens::library::Message::RunSavedSearch(query)),
                )
            } else {
                app.library_filter = screens::library::LibraryFilter::All;
                if let Some(vault) = app.vault() {
                    handle_navigation(app, Navigation::Library(vault))
                } else {
                    Task::none()
                }
            }
        }
        SidebarAction::RemoveSavedSearch(query) => update(
            app,
            Message::Library(screens::library::Message::RemoveSavedSearch(query)),
        ),
        SidebarAction::SearchChanged(query) => {
            if matches!(app.screen, Screen::Library(_)) {
                update(
                    app,
                    Message::Library(screens::library::Message::SearchChanged(query)),
                )
            } else if let Some(vault) = app.vault() {
                let task = handle_navigation(app, Navigation::Library(vault));
                let apply = update(
                    app,
                    Message::Library(screens::library::Message::SearchChanged(query)),
                );
                Task::batch([task, apply])
            } else {
                Task::none()
            }
        }
        SidebarAction::SearchSubmit => {
            if matches!(app.screen, Screen::Library(_)) {
                update(app, Message::Library(screens::library::Message::Search))
            } else if let Some(vault) = app.vault() {
                let task = handle_navigation(app, Navigation::Library(vault));
                let apply = update(app, Message::Library(screens::library::Message::Search));
                Task::batch([task, apply])
            } else {
                Task::none()
            }
        }
        SidebarAction::SearchClear => {
            if matches!(app.screen, Screen::Library(_)) {
                update(
                    app,
                    Message::Library(screens::library::Message::ClearSearch),
                )
            } else if let Some(vault) = app.vault() {
                let task = handle_navigation(app, Navigation::Library(vault));
                let apply = update(
                    app,
                    Message::Library(screens::library::Message::ClearSearch),
                );
                Task::batch([task, apply])
            } else {
                Task::none()
            }
        }
        SidebarAction::Import => {
            if matches!(app.screen, Screen::Library(_)) {
                update(app, Message::Library(screens::library::Message::Import))
            } else if let Some(vault) = app.vault() {
                let task = handle_navigation(app, Navigation::Library(vault));
                Task::batch([
                    task,
                    update(app, Message::Library(screens::library::Message::Import)),
                ])
            } else {
                Task::none()
            }
        }
        SidebarAction::BackupAndRestore => match app.vault() {
            Some(vault) => handle_navigation(app, Navigation::Export(vault)),
            None => Task::none(),
        },
        SidebarAction::ExportDocuments => match app.vault() {
            Some(vault) => handle_navigation(app, Navigation::ExportDocs(vault)),
            None => Task::none(),
        },
        SidebarAction::Settings => match app.vault() {
            Some(vault) => handle_navigation(app, Navigation::Settings(vault)),
            None => Task::none(),
        },
        SidebarAction::LockNow => note_idle_event(
            app,
            vault_native::security::idle_lock::IdleLockEvent::ManualLock,
        ),
        SidebarAction::ToggleCompact => update(app, Message::SidebarCompactToggled),
        SidebarAction::CreateCollection => update(
            app,
            Message::Library(screens::library::Message::StartNameEdit(
                screens::library::NameEdit::NewCollection,
            )),
        ),
        SidebarAction::RenameCollection(id) => update(
            app,
            Message::Library(screens::library::Message::StartNameEdit(
                screens::library::NameEdit::RenameCollection(id),
            )),
        ),
        SidebarAction::DeleteCollection(id) => update(
            app,
            Message::Library(screens::library::Message::StartDeleteTarget(
                screens::library::DeleteTarget::Collection(id),
            )),
        ),
        SidebarAction::CreateTag => update(
            app,
            Message::Library(screens::library::Message::StartNameEdit(
                screens::library::NameEdit::NewTag,
            )),
        ),
        SidebarAction::RenameTag(id) => update(
            app,
            Message::Library(screens::library::Message::StartNameEdit(
                screens::library::NameEdit::RenameTag(id),
            )),
        ),
        SidebarAction::DeleteTag(id) => update(
            app,
            Message::Library(screens::library::Message::StartDeleteTarget(
                screens::library::DeleteTarget::Tag(id),
            )),
        ),
    }
}

fn handle_navigation(app: &mut App, nav: Navigation) -> Task<Message> {
    app.sync_sidebar();
    match nav {
        Navigation::FirstRun => {
            let state = screens::first_run::State::new();
            app.screen = Screen::FirstRun(state);
            Task::none()
        }
        Navigation::Library(vault) => {
            let (mut state, task) = screens::library::State::new(Arc::clone(&vault));
            state.set_saved_searches(app.config.saved_searches.clone());
            state.set_preferences(
                app.config.library_view_mode,
                app.config.library_sort,
                app.config.details_panel_open,
            );
            app.screen = Screen::Library(state);
            match app.pending_open.take() {
                Some(path) => Task::batch([task, update(app, Message::FileDropped(path))]),
                None => task,
            }
        }
        Navigation::Settings(vault) => {
            let state =
                screens::settings::State::new(vault, app.theme, app.config.security.clone())
                    .with_preferences(app.config.library_view_mode, app.config.library_sort);
            app.screen = Screen::Settings(state);
            Task::none()
        }
        Navigation::Export(vault) => {
            let state = screens::export::State::new(vault);
            app.screen = Screen::Export(state);
            Task::none()
        }
        Navigation::ExportDocs(vault) => {
            let (state, task) = screens::export_docs::State::new(vault);
            app.screen = Screen::ExportDocs(state);
            task
        }
        Navigation::OpenDocument(doc, vault) => {
            if let Err(e) = vault.open_document(&doc) {
                tracing::error!("Failed to open document: {e}");
            }
            Task::none()
        }
        Navigation::OpenViewer(doc, vault) => {
            if let Some(cached) = app.viewer_cache.iter().position(|c| c.doc_id == doc.id) {
                let cached = app.viewer_cache.remove(cached).expect("just located");
                let (state, task) = screens::viewer::State::from_cached(doc, vault, cached);
                app.screen = Screen::Viewer(state);
                task
            } else {
                let (state, task) =
                    screens::viewer::State::new(doc, vault, Some(app.config.viewer_zoom));
                app.screen = Screen::Viewer(state);
                Task::batch([task, viewer_window_size_task()])
            }
        }
        Navigation::OpenViewerAt(doc, vault, page) => {
            if let Some(cached) = app.viewer_cache.iter().position(|c| c.doc_id == doc.id) {
                let cached = app.viewer_cache.remove(cached).expect("just located");
                let (state, task) =
                    screens::viewer::State::from_cached_at(doc, vault, cached, Some(page));
                app.screen = Screen::Viewer(state);
                task
            } else {
                let (mut state, task) = screens::viewer::State::new_at(doc, vault, page);
                if !state.has_saved_position() {
                    state.set_initial_zoom(app.config.viewer_zoom);
                }
                app.screen = Screen::Viewer(state);
                Task::batch([task, viewer_window_size_task()])
            }
        }
        Navigation::ViewerExit(vault) => {
            if let Screen::Viewer(state) = &mut app.screen {
                if let Some(cached) = state.leaving() {
                    app.viewer_cache.retain(|c| c.doc_id != cached.doc_id);
                    app.viewer_cache.push_back(cached);
                    while app.viewer_cache.len() > VIEWER_CACHE_MAX {
                        app.viewer_cache.pop_front();
                    }
                }
            }
            let (state, task) = screens::library::State::new(vault);
            app.screen = Screen::Library(state);
            task
        }
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    use iced::widget::{column, container, row, text};
    use iced::Length;

    let base = match &app.screen {
        Screen::FirstRun(state) => state.view().map(Message::FirstRun),
        Screen::Unlock(state) => state.view().map(Message::Unlock),
        Screen::Viewer(state) => state.view().map(Message::Viewer),
        Screen::Library(state) => app_shell::view(
            sidebar::view(
                &app.sidebar_snapshot,
                &state.filter,
                sidebar::ShellScreen::Library,
                app.compact_sidebar(),
                &app.vault_name(),
                &app.security_status(),
                &state.search_query,
            ),
            None,
            state.view_content().map(Message::Library),
            Message::Sidebar,
        ),
        Screen::Settings(state) => app_shell::view(
            sidebar::view(
                &app.sidebar_snapshot,
                &app.library_filter,
                sidebar::ShellScreen::Settings,
                app.compact_sidebar(),
                &app.vault_name(),
                &app.security_status(),
                "",
            ),
            None,
            state.view().map(Message::Settings),
            Message::Sidebar,
        ),
        Screen::Export(state) => app_shell::view(
            sidebar::view(
                &app.sidebar_snapshot,
                &app.library_filter,
                sidebar::ShellScreen::Export,
                app.compact_sidebar(),
                &app.vault_name(),
                &app.security_status(),
                "",
            ),
            None,
            state.view().map(Message::Export),
            Message::Sidebar,
        ),
        Screen::ExportDocs(state) => app_shell::view(
            sidebar::view(
                &app.sidebar_snapshot,
                &app.library_filter,
                sidebar::ShellScreen::ExportDocs,
                app.compact_sidebar(),
                &app.vault_name(),
                &app.security_status(),
                "",
            ),
            None,
            state.view().map(Message::ExportDocs),
            Message::Sidebar,
        ),
    };
    let Some(seconds) = app.idle_warning else {
        return base;
    };
    let banner = container(
        row![
            text(format!("Vault will lock in {seconds} seconds."))
                .size(crate::theme::typography::BODY)
                .width(Length::Fill),
            crate::widgets::common::subtle_button("Stay unlocked")
                .on_press(Message::IdleWarningDismiss),
            crate::widgets::common::subtle_button("Lock now").on_press(Message::LockNow),
        ]
        .spacing(crate::theme::spacing::SM)
        .align_y(iced::Alignment::Center),
    )
    .padding(crate::theme::spacing::XS)
    .width(Length::Fill)
    .style(|theme: &iced::Theme| container::Style {
        background: Some(iced::Background::Color(
            crate::theme::tokens(theme).warning_soft,
        )),
        ..Default::default()
    });
    column![banner, base].into()
}

pub fn subscription(state: &App) -> Subscription<Message> {
    let mut subs: Vec<Subscription<Message>> = vec![
        iced::event::listen_with(drop_event_handler),
        iced::window::close_requests().map(Message::WindowCloseRequested),
        iced::event::listen_with(activity_event_handler),
        iced::window::resize_events().map(|(_id, size)| Message::WindowResized(size.width)),
    ];
    if is_unlocked_screen(state) {
        subs.push(iced::time::every(std::time::Duration::from_secs(10)).map(|_| Message::IdleTick));
    }

    if matches!(&state.screen, Screen::Library(_)) {
        subs.push(iced::event::listen_with(library_keyboard_handler));
    }

    if let Screen::Viewer(viewer) = &state.screen {
        subs.push(iced::event::listen_with(viewer_keyboard_handler));
        subs.push(iced::window::resize_events().map(|(_id, size)| {
            Message::Viewer(screens::viewer::Message::ViewportSize(
                size.width,
                size.height,
            ))
        }));
        if viewer.is_reading_mode() {
            subs.push(iced::event::listen_with(reading_activity_handler));
            if viewer.reading_controls_visible() {
                subs.push(
                    iced::time::every(screens::viewer::READING_TICK_INTERVAL)
                        .map(|_| Message::Viewer(screens::viewer::Message::ReadingInactivityTick)),
                );
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        use iced::futures::stream::unfold;

        let pending = DndPending(state.dnd_pending.clone());
        let dnd_sub = Subscription::run_with(pending, |p| {
            let queue = p.0.clone();
            unfold(queue, |queue| async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    let path = queue.lock().unwrap().pop_front();
                    if let Some(path) = path {
                        return Some((Message::FileDropped(path), queue));
                    }
                }
            })
        });
        subs.push(dnd_sub);
    }

    Subscription::batch(subs)
}

fn drop_event_handler(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Window(iced::window::Event::FileDropped(path)) => {
            Some(Message::FileDropped(path))
        }
        iced::Event::Window(iced::window::Event::FileHovered(_)) => Some(Message::FilesHovered),
        iced::Event::Window(iced::window::Event::FilesHoveredLeft) => {
            Some(Message::FilesHoveredLeft)
        }
        _ => None,
    }
}

fn activity_event_handler(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { .. }) => {
            Some(Message::UserActivity)
        }
        iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)) => Some(Message::UserActivity),
        iced::Event::Mouse(iced::mouse::Event::WheelScrolled { .. }) => Some(Message::UserActivity),
        iced::Event::Window(iced::window::Event::Focused) => Some(Message::WindowFocused),
        iced::Event::Window(iced::window::Event::Unfocused) => Some(Message::WindowUnfocused),
        _ => None,
    }
}

fn library_keyboard_handler(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    let iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) = event
    else {
        return None;
    };

    use iced::keyboard::{key, Key};

    if modifiers.control() {
        match key.as_ref() {
            Key::Character(c) if c.eq_ignore_ascii_case("i") => {
                Some(Message::Library(screens::library::Message::Import))
            }
            Key::Character(c) if c.eq_ignore_ascii_case("f") => {
                Some(Message::Library(screens::library::Message::FocusSearch))
            }
            _ => None,
        }
    } else if matches!(key.as_ref(), Key::Named(key::Named::Escape)) {
        Some(Message::Library(screens::library::Message::Escape))
    } else {
        None
    }
}

fn reading_activity_handler(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Mouse(_) | iced::Event::Keyboard(_) => {
            Some(Message::Viewer(screens::viewer::Message::ReadingActivity))
        }
        _ => None,
    }
}

fn viewer_keyboard_handler(
    event: iced::Event,
    status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    // Text inputs and other focused widgets get arrow/Home/End keys first.
    if status == iced::event::Status::Captured {
        return None;
    }

    let iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key,
        modified_key,
        physical_key,
        modifiers,
        ..
    }) = event
    else {
        return None;
    };

    use iced::keyboard::{key, Key};

    let viewer_msg = if modifiers.control() {
        let key_char = match key.as_ref() {
            Key::Character(c) => Some(c),
            _ => None,
        };
        let mod_char = match modified_key.as_ref() {
            Key::Character(c) => Some(c),
            _ => None,
        };
        let is_plus = matches!(
            physical_key,
            key::Physical::Code(key::Code::Equal) | key::Physical::Code(key::Code::NumpadAdd)
        ) || matches!(key_char, Some("+") | Some("="))
            || matches!(mod_char, Some("+") | Some("="));
        let is_minus = matches!(
            physical_key,
            key::Physical::Code(key::Code::Minus) | key::Physical::Code(key::Code::NumpadSubtract)
        ) || matches!(key_char, Some("-"))
            || matches!(mod_char, Some("-"));
        if is_plus {
            screens::viewer::Message::ZoomIn
        } else if is_minus {
            screens::viewer::Message::ZoomOut
        } else if matches!(key_char, Some("f") | Some("F"))
            || matches!(mod_char, Some("f") | Some("F"))
        {
            screens::viewer::Message::FocusSearch
        } else {
            return None;
        }
    } else {
        match key.as_ref() {
            iced::keyboard::Key::Named(key::Named::ArrowDown) => {
                screens::viewer::Message::ScrollBy(VIEWER_SCROLL_STEP)
            }
            iced::keyboard::Key::Named(key::Named::ArrowUp) => {
                screens::viewer::Message::ScrollBy(-VIEWER_SCROLL_STEP)
            }
            iced::keyboard::Key::Named(key::Named::PageDown) => {
                screens::viewer::Message::ScrollPage(1)
            }
            iced::keyboard::Key::Named(key::Named::PageUp) => {
                screens::viewer::Message::ScrollPage(-1)
            }
            iced::keyboard::Key::Named(key::Named::ArrowRight) => {
                screens::viewer::Message::ScrollPage(1)
            }
            iced::keyboard::Key::Named(key::Named::ArrowLeft) => {
                screens::viewer::Message::ScrollPage(-1)
            }
            iced::keyboard::Key::Named(key::Named::Home) => {
                screens::viewer::Message::JumpToFirstPage
            }
            iced::keyboard::Key::Named(key::Named::End) => screens::viewer::Message::JumpToLastPage,
            iced::keyboard::Key::Named(key::Named::Escape) => screens::viewer::Message::Back,
            iced::keyboard::Key::Named(key::Named::F11) => {
                screens::viewer::Message::ToggleFullscreen
            }
            _ => return None,
        }
    };

    Some(Message::Viewer(viewer_msg))
}

pub fn theme(app: &App) -> Theme {
    app.theme.resolve(crate::theme::system_prefers_dark())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wid() -> iced::window::Id {
        iced::window::Id::unique()
    }

    fn key_event(
        key: iced::keyboard::Key,
        code: iced::keyboard::key::Code,
        modifiers: iced::keyboard::Modifiers,
    ) -> iced::Event {
        key_event_with(key.clone(), key, code, modifiers)
    }

    fn key_event_with(
        key: iced::keyboard::Key,
        modified_key: iced::keyboard::Key,
        code: iced::keyboard::key::Code,
        modifiers: iced::keyboard::Modifiers,
    ) -> iced::Event {
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key: iced::keyboard::key::Physical::Code(code),
            location: iced::keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        })
    }

    fn named(named: iced::keyboard::key::Named) -> iced::Event {
        key_event(
            iced::keyboard::Key::Named(named),
            iced::keyboard::key::Code::KeyA,
            iced::keyboard::Modifiers::NONE,
        )
    }

    #[test]
    fn navigate_to_first_run_switches_to_first_run_screen() {
        let vault = crate::vault::tests::make_test_vault();
        let mut app = App {
            screen: Screen::Export(screens::export::State::new(vault)),
            dnd: dnd::Dnd::new(),
            dnd_pending: Arc::new(Mutex::new(VecDeque::new())),
            viewer_cache: VecDeque::new(),
            config: Config::default(),
            theme: ThemePreference::System,
            fullscreen: false,
            previous_window_mode: None,
            pending_open: None,
            idle_lock: vault_native::security::idle_lock::IdleLockState::new(
                Config::default().security.to_idle_lock_config(),
                now_ms(),
            ),
            idle_warning: None,
            sidebar_snapshot: sidebar::SidebarSnapshot::default(),
            library_filter: screens::library::LibraryFilter::All,
            window_width: 1200.0,
        };
        let task = update(&mut app, Message::Navigate(Navigation::FirstRun));
        assert!(matches!(&app.screen, Screen::FirstRun(_)));
        assert_eq!(task.units(), 0);
    }

    #[test]
    fn zoom_keys_map_to_zoom_messages() {
        use iced::keyboard::{key, Modifiers};
        let ctrl = Modifiers::CTRL;

        let plus = key_event(key::Key::Character("=".into()), key::Code::Equal, ctrl);
        assert!(matches!(
            viewer_keyboard_handler(plus, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ZoomIn))
        ));

        let shift_plus = key_event(
            key::Key::Character("+".into()),
            key::Code::Equal,
            ctrl | Modifiers::SHIFT,
        );
        assert!(matches!(
            viewer_keyboard_handler(shift_plus, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ZoomIn))
        ));

        let numpad_plus = key_event(key::Key::Character("+".into()), key::Code::NumpadAdd, ctrl);
        assert!(matches!(
            viewer_keyboard_handler(numpad_plus, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ZoomIn))
        ));

        let minus = key_event(key::Key::Character("-".into()), key::Code::Minus, ctrl);
        assert!(matches!(
            viewer_keyboard_handler(minus, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ZoomOut))
        ));

        let numpad_minus = key_event(
            key::Key::Character("-".into()),
            key::Code::NumpadSubtract,
            ctrl,
        );
        assert!(matches!(
            viewer_keyboard_handler(numpad_minus, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ZoomOut))
        ));
    }

    #[test]
    fn zoom_keys_match_characters_regardless_of_physical_code() {
        use iced::keyboard::{key, Modifiers};
        let ctrl = Modifiers::CTRL;
        let arbitrary = key::Code::KeyA;

        let plus_char = key_event(key::Key::Character("+".into()), arbitrary, ctrl);
        assert!(matches!(
            viewer_keyboard_handler(plus_char, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ZoomIn))
        ));

        let equal_char = key_event(key::Key::Character("=".into()), arbitrary, ctrl);
        assert!(matches!(
            viewer_keyboard_handler(equal_char, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ZoomIn))
        ));

        let minus_char = key_event(key::Key::Character("-".into()), arbitrary, ctrl);
        assert!(matches!(
            viewer_keyboard_handler(minus_char, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ZoomOut))
        ));

        let mod_key_plus = key_event_with(
            key::Key::Unidentified,
            key::Key::Character("+".into()),
            arbitrary,
            ctrl,
        );
        assert!(matches!(
            viewer_keyboard_handler(mod_key_plus, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ZoomIn))
        ));

        let mod_key_minus = key_event_with(
            key::Key::Unidentified,
            key::Key::Character("-".into()),
            arbitrary,
            ctrl,
        );
        assert!(matches!(
            viewer_keyboard_handler(mod_key_minus, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ZoomOut))
        ));
    }

    #[test]
    fn navigation_keys_map_to_scroll_messages() {
        use iced::keyboard::key;

        assert!(matches!(
            viewer_keyboard_handler(named(key::Named::ArrowDown), iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ScrollBy(d))) if d == VIEWER_SCROLL_STEP
        ));
        assert!(matches!(
            viewer_keyboard_handler(named(key::Named::ArrowUp), iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ScrollBy(d))) if d == -VIEWER_SCROLL_STEP
        ));
        assert!(matches!(
            viewer_keyboard_handler(
                named(key::Named::PageDown),
                iced::event::Status::Ignored,
                wid()
            ),
            Some(Message::Viewer(screens::viewer::Message::ScrollPage(1)))
        ));
        assert!(matches!(
            viewer_keyboard_handler(
                named(key::Named::PageUp),
                iced::event::Status::Ignored,
                wid()
            ),
            Some(Message::Viewer(screens::viewer::Message::ScrollPage(-1)))
        ));
        assert!(matches!(
            viewer_keyboard_handler(
                named(key::Named::ArrowRight),
                iced::event::Status::Ignored,
                wid()
            ),
            Some(Message::Viewer(screens::viewer::Message::ScrollPage(1)))
        ));
        assert!(matches!(
            viewer_keyboard_handler(
                named(key::Named::ArrowLeft),
                iced::event::Status::Ignored,
                wid()
            ),
            Some(Message::Viewer(screens::viewer::Message::ScrollPage(-1)))
        ));
        assert!(matches!(
            viewer_keyboard_handler(named(key::Named::Home), iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::JumpToFirstPage))
        ));
        assert!(matches!(
            viewer_keyboard_handler(named(key::Named::End), iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::JumpToLastPage))
        ));
    }

    #[test]
    fn captured_key_events_are_not_handled() {
        use iced::keyboard::key;

        assert!(viewer_keyboard_handler(
            named(key::Named::ArrowDown),
            iced::event::Status::Captured,
            wid()
        )
        .is_none());
    }

    #[test]
    fn unrelated_keys_are_ignored() {
        use iced::keyboard::{key, Modifiers};

        let ctrl_0 = key_event(
            key::Key::Character("0".into()),
            key::Code::Digit0,
            Modifiers::CTRL,
        );
        assert!(viewer_keyboard_handler(ctrl_0, iced::event::Status::Ignored, wid()).is_none());

        let release = iced::Event::Keyboard(iced::keyboard::Event::KeyReleased {
            key: iced::keyboard::Key::Named(key::Named::ArrowDown),
            modified_key: iced::keyboard::Key::Named(key::Named::ArrowDown),
            physical_key: key::Physical::Code(key::Code::ArrowDown),
            location: iced::keyboard::Location::Standard,
            modifiers: iced::keyboard::Modifiers::NONE,
        });
        assert!(viewer_keyboard_handler(release, iced::event::Status::Ignored, wid()).is_none());
    }

    #[test]
    fn window_close_request_returns_close_task() {
        let vault = crate::vault::tests::make_test_vault();
        let (viewer, _task) = screens::viewer::State::new(
            vault_native::db::queries::DocumentRow::default(),
            vault,
            None,
        );
        let mut app = App {
            screen: Screen::Viewer(viewer),
            dnd: dnd::Dnd::new(),
            dnd_pending: Arc::new(Mutex::new(VecDeque::new())),
            viewer_cache: VecDeque::new(),
            config: Config::default(),
            theme: ThemePreference::System,
            fullscreen: false,
            previous_window_mode: None,
            pending_open: None,
            idle_lock: vault_native::security::idle_lock::IdleLockState::new(
                Config::default().security.to_idle_lock_config(),
                now_ms(),
            ),
            idle_warning: None,
            sidebar_snapshot: sidebar::SidebarSnapshot::default(),
            library_filter: screens::library::LibraryFilter::All,
            window_width: 1200.0,
        };
        let task = update(&mut app, Message::WindowCloseRequested(wid()));
        assert!(task.units() > 0);
    }

    #[test]
    fn pending_open_uses_first_existing_path_argument() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("book.pdf");
        std::fs::write(&file, b"pdf").unwrap();
        let args = vec![
            "--verbose".to_string(),
            "/definitely/not/here.pdf".to_string(),
            file.to_string_lossy().to_string(),
        ];
        assert_eq!(pending_open_from_args(args.into_iter()), Some(file.clone()));
        assert_eq!(pending_open_from_args(std::iter::empty()), None);
    }

    #[test]
    fn library_shortcuts_map_to_messages() {
        use iced::keyboard::{key, Modifiers};

        let ctrl_i = key_event(
            key::Key::Character("i".into()),
            key::Code::KeyI,
            Modifiers::CTRL,
        );
        assert!(matches!(
            library_keyboard_handler(ctrl_i, iced::event::Status::Ignored, wid()),
            Some(Message::Library(screens::library::Message::Import))
        ));
        let ctrl_f = key_event(
            key::Key::Character("f".into()),
            key::Code::KeyF,
            Modifiers::CTRL,
        );
        assert!(matches!(
            library_keyboard_handler(ctrl_f, iced::event::Status::Ignored, wid()),
            Some(Message::Library(screens::library::Message::FocusSearch))
        ));
        assert!(matches!(
            library_keyboard_handler(
                named(key::Named::Escape),
                iced::event::Status::Ignored,
                wid()
            ),
            Some(Message::Library(screens::library::Message::Escape))
        ));
    }

    fn app_with_viewer() -> App {
        let vault = crate::vault::tests::make_test_vault();
        let (viewer, _task) = screens::viewer::State::new(
            vault_native::db::queries::DocumentRow::default(),
            vault,
            None,
        );
        App {
            screen: Screen::Viewer(viewer),
            dnd: dnd::Dnd::new(),
            dnd_pending: Arc::new(Mutex::new(VecDeque::new())),
            viewer_cache: VecDeque::new(),
            config: Config::default(),
            theme: ThemePreference::System,
            fullscreen: false,
            previous_window_mode: None,
            pending_open: None,
            idle_lock: vault_native::security::idle_lock::IdleLockState::new(
                Config::default().security.to_idle_lock_config(),
                now_ms(),
            ),
            idle_warning: None,
            sidebar_snapshot: sidebar::SidebarSnapshot::default(),
            library_filter: screens::library::LibraryFilter::All,
            window_width: 1200.0,
        }
    }

    #[test]
    fn fullscreen_toggle_enters_and_exits_reading_mode() {
        let mut app = app_with_viewer();
        let task = update(&mut app, Message::ToggleFullscreen);
        assert!(app.fullscreen);
        assert!(task.units() > 0);
        let Screen::Viewer(viewer) = &app.screen else {
            panic!("expected viewer");
        };
        assert!(viewer.is_reading_mode());

        let _ = update(
            &mut app,
            Message::PreviousWindowMode(iced::window::Mode::Windowed),
        );
        let _ = update(&mut app, Message::ToggleFullscreen);
        assert!(!app.fullscreen);
        assert!(app.previous_window_mode.is_none());
        let Screen::Viewer(viewer) = &app.screen else {
            panic!("expected viewer");
        };
        assert!(!viewer.is_reading_mode());
    }

    #[test]
    fn escape_in_reading_mode_only_exits_reading_mode() {
        let mut app = app_with_viewer();
        let _ = update(&mut app, Message::ToggleFullscreen);

        // Escape in reading mode exits reading mode (and the window mode
        // toggle is applied immediately).
        let task = update(&mut app, Message::Viewer(screens::viewer::Message::Back));
        assert!(task.units() > 0);
        assert!(!app.fullscreen);
        let Screen::Viewer(viewer) = &app.screen else {
            panic!("escape should leave the viewer open");
        };
        assert!(!viewer.is_reading_mode());

        // A second Escape emits the exit task for the library (the task is
        // applied by the runtime, so the screen has not switched yet).
        let task = update(&mut app, Message::Viewer(screens::viewer::Message::Back));
        assert!(task.units() > 0);
    }

    #[test]
    fn focus_search_in_reading_mode_exits_reading_mode() {
        let mut app = app_with_viewer();
        let _ = update(&mut app, Message::ToggleFullscreen);
        let task = update(
            &mut app,
            Message::Viewer(screens::viewer::Message::FocusSearch),
        );
        assert!(task.units() > 0);
        let _ = update(&mut app, Message::ToggleFullscreen);
        assert!(!app.fullscreen);
        let Screen::Viewer(viewer) = &app.screen else {
            panic!("expected viewer");
        };
        assert!(!viewer.is_reading_mode());
    }

    #[test]
    fn reading_activity_handler_reports_mouse_and_keyboard() {
        use iced::keyboard::key;
        let mouse = iced::Event::Mouse(iced::mouse::Event::CursorEntered);
        assert!(matches!(
            reading_activity_handler(mouse, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ReadingActivity))
        ));
        let key = key_event(
            iced::keyboard::Key::Named(key::Named::ArrowDown),
            key::Code::ArrowDown,
            iced::keyboard::Modifiers::NONE,
        );
        assert!(matches!(
            reading_activity_handler(key, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ReadingActivity))
        ));
        let window = iced::Event::Window(iced::window::Event::Closed);
        assert!(reading_activity_handler(window, iced::event::Status::Ignored, wid()).is_none());
    }

    #[test]
    fn viewer_shortcuts_map_to_messages() {
        use iced::keyboard::{key, Modifiers};

        assert!(matches!(
            viewer_keyboard_handler(
                named(key::Named::Escape),
                iced::event::Status::Ignored,
                wid()
            ),
            Some(Message::Viewer(screens::viewer::Message::Back))
        ));
        assert!(matches!(
            viewer_keyboard_handler(named(key::Named::F11), iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::ToggleFullscreen))
        ));
        let ctrl_f = key_event(
            key::Key::Character("f".into()),
            key::Code::KeyF,
            Modifiers::CTRL,
        );
        assert!(matches!(
            viewer_keyboard_handler(ctrl_f, iced::event::Status::Ignored, wid()),
            Some(Message::Viewer(screens::viewer::Message::FocusSearch))
        ));
    }
}
