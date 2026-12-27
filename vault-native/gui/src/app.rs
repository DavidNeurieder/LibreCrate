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

#[derive(Debug)]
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
    #[cfg(target_os = "linux")]
    WindowReady(Option<u32>),
    ThemeChanged(ThemePreference),
    ToggleFullscreen,
    PreviousWindowMode(iced::window::Mode),
    WindowCloseRequested(iced::window::Id),
    ReaderZoomChanged(f32),
    SavedSearchesChanged(Vec<crate::config::SavedSearch>),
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
}

const VIEWER_CACHE_MAX: usize = 2;
const VIEWER_SCROLL_STEP: f32 = 50.0;

/// First non-flag command-line argument that points at an existing path.
fn pending_open_from_args(args: impl Iterator<Item = String>) -> Option<PathBuf> {
    args.filter(|arg| !arg.starts_with('-'))
        .map(PathBuf::from)
        .find(|path| path.exists())
}

pub fn boot() -> (App, Task<Message>) {
    let config = Config::load();
    let theme = ThemePreference::from_config(&config.theme);
    let pending_open = pending_open_from_args(std::env::args().skip(1));

    let dnd = dnd::Dnd::new();
    let dnd_pending = dnd.pending();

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
                let task = state.update(msg);
                return task;
            }
            Task::none()
        }
        Message::Settings(msg) => {
            if let Screen::Settings(ref mut state) = app.screen {
                let task = state.update(msg);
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
        Message::Navigate(nav) => handle_navigation(app, nav),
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
                let vault = state.vault.clone();
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || -> Result<usize, String> {
                            if path.is_dir() {
                                let mut count = 0;
                                for entry in std::fs::read_dir(&path).map_err(|e| e.to_string())? {
                                    let entry = entry.map_err(|e| e.to_string())?;
                                    let child = entry.path();
                                    if child.is_file() {
                                        vault.import_file(&child).map_err(|e| e.to_string())?;
                                        count += 1;
                                    }
                                }
                                Ok(count)
                            } else {
                                vault
                                    .import_file(&path)
                                    .map(|_| 1)
                                    .map_err(|e| e.to_string())
                            }
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    |result| Message::Library(screens::library::Message::DropResult(result)),
                );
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

fn handle_navigation(app: &mut App, nav: Navigation) -> Task<Message> {
    match nav {
        Navigation::FirstRun => {
            let state = screens::first_run::State::new();
            app.screen = Screen::FirstRun(state);
            Task::none()
        }
        Navigation::Library(vault) => {
            let (mut state, task) = screens::library::State::new(Arc::clone(&vault));
            state.set_saved_searches(app.config.saved_searches.clone());
            app.screen = Screen::Library(state);
            match app.pending_open.take() {
                Some(path) => Task::batch([task, update(app, Message::FileDropped(path))]),
                None => task,
            }
        }
        Navigation::Settings(vault) => {
            let state = screens::settings::State::new(vault, app.theme);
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
    match &app.screen {
        Screen::FirstRun(state) => state.view().map(Message::FirstRun),
        Screen::Unlock(state) => state.view().map(Message::Unlock),
        Screen::Library(state) => state.view().map(Message::Library),
        Screen::Settings(state) => state.view().map(Message::Settings),
        Screen::Export(state) => state.view().map(Message::Export),
        Screen::ExportDocs(state) => state.view().map(Message::ExportDocs),
        Screen::Viewer(state) => state.view().map(Message::Viewer),
    }
}

pub fn subscription(state: &App) -> Subscription<Message> {
    let mut subs: Vec<Subscription<Message>> = Vec::new();
    subs.push(iced::event::listen_with(drop_event_handler));
    subs.push(iced::window::close_requests().map(Message::WindowCloseRequested));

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
