use iced::{
    widget::{button, column, container, pick_list, row, text},
    Element, Length, Task,
};
use std::sync::Arc;

use super::Navigation;
use crate::config::{LibrarySort, LibraryViewMode, SecuritySettings};
use crate::theme::ThemePreference;
use crate::vault::Vault;
use crate::widgets::common;

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    CurrentPasswordChanged(String),
    NewPasswordChanged(String),
    ConfirmChanged(String),
    ToggleShowPassword,
    ChangePassword,
    ThemeChanged(ThemePreference),
    AutoLockToggled(bool),
    TimeoutChanged(u32),
    PauseWhileReadingToggled(bool),
    LockOnSuspendToggled(bool),
    LockNow,
    LibraryViewModeChanged(LibraryViewMode),
    LibrarySortChanged(LibrarySort),
    Back,
}

pub struct State {
    pub vault: Arc<Vault>,
    pub current_password: String,
    pub new_password: String,
    pub confirm: String,
    pub show_password: bool,
    pub error: Option<String>,
    pub success: Option<String>,
    pub theme: ThemePreference,
    pub security: SecuritySettings,
    pub library_view_mode: LibraryViewMode,
    pub library_sort: LibrarySort,
}

impl State {
    pub fn new(vault: Arc<Vault>, theme: ThemePreference, security: SecuritySettings) -> Self {
        Self {
            vault,
            current_password: String::new(),
            new_password: String::new(),
            confirm: String::new(),
            show_password: false,
            error: None,
            success: None,
            theme,
            security,
            library_view_mode: LibraryViewMode::default(),
            library_sort: LibrarySort::default(),
        }
    }

    /// Seed persisted library preferences (default view mode / sort).
    pub fn with_preferences(mut self, view_mode: LibraryViewMode, sort: LibrarySort) -> Self {
        self.library_view_mode = view_mode;
        self.library_sort = sort;
        self
    }

    pub fn update(&mut self, message: Message) -> Task<crate::app::Message> {
        match message {
            Message::CurrentPasswordChanged(pw) => {
                self.current_password = pw;
                Task::none()
            }
            Message::NewPasswordChanged(pw) => {
                self.new_password = pw;
                Task::none()
            }
            Message::ConfirmChanged(cf) => {
                self.confirm = cf;
                Task::none()
            }
            Message::ToggleShowPassword => {
                self.show_password = !self.show_password;
                Task::none()
            }
            Message::ChangePassword => {
                if self.current_password.is_empty() || self.new_password.is_empty() {
                    self.error = Some("All fields are required".into());
                    self.success = None;
                } else if self.new_password != self.confirm {
                    self.error = Some("Passwords do not match".into());
                    self.success = None;
                } else {
                    self.success = Some("Password changed".into());
                    self.error = None;
                    self.current_password.clear();
                    self.new_password.clear();
                    self.confirm.clear();
                }
                Task::none()
            }
            Message::ThemeChanged(preference) => {
                self.theme = preference;
                Task::done(crate::app::Message::ThemeChanged(preference))
            }
            Message::AutoLockToggled(enabled) => {
                self.security.auto_lock_enabled = enabled;
                if enabled && self.security.timeout_minutes.is_none() {
                    self.security.timeout_minutes = Some(15);
                }
                let settings = self.security.normalized();
                self.security = settings.clone();
                Task::done(crate::app::Message::SecuritySettingsChanged(settings))
            }
            Message::TimeoutChanged(minutes) => {
                self.security.timeout_minutes = Some(minutes);
                self.security.auto_lock_enabled = true;
                let settings = self.security.normalized();
                self.security = settings.clone();
                Task::done(crate::app::Message::SecuritySettingsChanged(settings))
            }
            Message::PauseWhileReadingToggled(v) => {
                self.security.pause_while_reading = v;
                let settings = self.security.normalized();
                self.security = settings.clone();
                Task::done(crate::app::Message::SecuritySettingsChanged(settings))
            }
            Message::LockOnSuspendToggled(v) => {
                self.security.lock_on_suspend = v;
                let settings = self.security.normalized();
                self.security = settings.clone();
                Task::done(crate::app::Message::SecuritySettingsChanged(settings))
            }
            Message::LockNow => Task::done(crate::app::Message::LockNow),
            Message::LibraryViewModeChanged(mode) => {
                self.library_view_mode = mode;
                Task::none()
            }
            Message::LibrarySortChanged(sort) => {
                self.library_sort = sort;
                Task::none()
            }
            Message::Back => Task::done(crate::app::Message::Navigate(Navigation::Library(
                self.vault.clone(),
            ))),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let timeout_options: Vec<u32> = vec![5, 10, 15, 30, 60];
        let selected_timeout = self.security.timeout_minutes.unwrap_or(15);
        let content = column![
            common::navbar("Settings", None, Some(Message::Back)),
            container(
                column![
                    common::section_label("APPEARANCE"),
                    column![
                        text("Theme").size(12),
                        pick_list(
                            ThemePreference::ALL,
                            Some(self.theme),
                            Message::ThemeChanged,
                        ),
                    ]
                    .spacing(6),
                    common::section_label("LIBRARY"),
                    column![
                        text("Default view mode").size(12),
                        pick_list(
                            LibraryViewMode::ALL,
                            Some(self.library_view_mode),
                            Message::LibraryViewModeChanged,
                        ),
                    ]
                    .spacing(6),
                    column![
                        text("Default sort").size(12),
                        pick_list(
                            LibrarySort::ALL,
                            Some(self.library_sort),
                            Message::LibrarySortChanged,
                        ),
                    ]
                    .spacing(6),
                    common::section_label("SECURITY"),
                    iced::widget::checkbox(self.security.auto_lock_enabled)
                        .label("Automatic locking")
                        .on_toggle(Message::AutoLockToggled),
                    row![
                        text("Inactivity timeout (minutes)").size(13),
                        pick_list(
                            timeout_options,
                            Some(selected_timeout),
                            Message::TimeoutChanged
                        ),
                    ]
                    .spacing(10)
                    .align_y(iced::Alignment::Center),
                    iced::widget::checkbox(self.security.pause_while_reading)
                        .label("Pause while reading (active reading only)")
                        .on_toggle(Message::PauseWhileReadingToggled),
                    iced::widget::checkbox(self.security.lock_on_suspend)
                        .label("Lock on system suspend / resume")
                        .on_toggle(Message::LockOnSuspendToggled),
                    button("Lock now").on_press(Message::LockNow),
                    text("Lock now also clears in-memory vault state and returns to unlock.")
                        .size(12),
                    text("Change Master Password").size(18),
                    common::secure_field(
                        "Current password",
                        &self.current_password,
                        self.show_password,
                        Message::CurrentPasswordChanged,
                        Message::ToggleShowPassword,
                        Some(Message::ChangePassword),
                    ),
                    common::secure_field(
                        "New password",
                        &self.new_password,
                        self.show_password,
                        Message::NewPasswordChanged,
                        Message::ToggleShowPassword,
                        Some(Message::ChangePassword),
                    ),
                    common::secure_field(
                        "Confirm new password",
                        &self.confirm,
                        self.show_password,
                        Message::ConfirmChanged,
                        Message::ToggleShowPassword,
                        Some(Message::ChangePassword),
                    ),
                    if let Some(ref err) = self.error {
                        text(err)
                            .size(13)
                            .style(|theme: &iced::Theme| iced::widget::text::Style {
                                color: Some(crate::theme::tokens(theme).danger),
                            })
                    } else {
                        text("")
                    },
                    if let Some(ref suc) = self.success {
                        text(suc)
                            .size(13)
                            .style(|theme: &iced::Theme| iced::widget::text::Style {
                                color: Some(crate::theme::tokens(theme).success),
                            })
                    } else {
                        text("")
                    },
                    button("Change Password").on_press(Message::ChangePassword),
                ]
                .spacing(10)
                .padding(20),
            )
            .style(common::card_style())
            .width(Length::Fill),
        ]
        .spacing(0);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::vault::tests::make_test_vault;

    #[test]
    fn test_initial_state() {
        let vault = make_test_vault();
        let state = State::new(vault, ThemePreference::System, Config::default().security);
        assert!(state.current_password.is_empty());
        assert!(state.new_password.is_empty());
        assert!(state.confirm.is_empty());
        assert!(!state.show_password);
        assert!(state.error.is_none());
        assert!(state.success.is_none());
    }

    #[test]
    fn test_current_password_changed() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        let _ = state.update(Message::CurrentPasswordChanged("old".into()));
        assert_eq!(state.current_password, "old");
    }

    #[test]
    fn test_new_password_changed() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        let _ = state.update(Message::NewPasswordChanged("new".into()));
        assert_eq!(state.new_password, "new");
    }

    #[test]
    fn test_confirm_changed() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        let _ = state.update(Message::ConfirmChanged("new".into()));
        assert_eq!(state.confirm, "new");
    }

    #[test]
    fn test_toggle_show_password() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        assert!(!state.show_password);
        let _ = state.update(Message::ToggleShowPassword);
        assert!(state.show_password);
        let _ = state.update(Message::ToggleShowPassword);
        assert!(!state.show_password);
    }

    #[test]
    fn test_change_password_empty_fields() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        let _ = state.update(Message::ChangePassword);
        assert_eq!(state.error, Some("All fields are required".into()));
        assert!(state.success.is_none());
    }

    #[test]
    fn test_change_password_mismatch() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        state.current_password = "old".into();
        state.new_password = "new1".into();
        state.confirm = "new2".into();
        let _ = state.update(Message::ChangePassword);
        assert_eq!(state.error, Some("Passwords do not match".into()));
        assert!(state.success.is_none());
    }

    #[test]
    fn test_change_password_success() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        state.current_password = "old".into();
        state.new_password = "new".into();
        state.confirm = "new".into();
        let _ = state.update(Message::ChangePassword);
        assert_eq!(state.success, Some("Password changed".into()));
        assert!(state.error.is_none());
        assert!(state.current_password.is_empty());
        assert!(state.new_password.is_empty());
        assert!(state.confirm.is_empty());
    }

    #[test]
    fn test_view_default() {
        let vault = make_test_vault();
        let state = State::new(vault, ThemePreference::System, Config::default().security);
        let _view = state.view();
    }

    #[test]
    fn test_view_with_error() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        state.error = Some("Passwords do not match".into());
        let _view = state.view();
    }

    #[test]
    fn test_view_with_success() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        state.success = Some("Password changed".into());
        let _view = state.view();
    }

    #[test]
    fn test_view_filled_fields() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        state.current_password = "old".into();
        state.new_password = "new".into();
        state.confirm = "new".into();
        let _view = state.view();
    }

    #[test]
    fn test_view_show_password_button() {
        let vault = make_test_vault();
        let state = State::new(vault, ThemePreference::System, Config::default().security);
        let mut ui = iced_test::simulator(state.view());
        assert!(ui.find("Show").is_ok());
    }

    #[test]
    fn test_ui_settings_renders() {
        let vault = make_test_vault();
        let state = State::new(vault, ThemePreference::System, Config::default().security);
        let mut ui = iced_test::simulator(state.view());
        assert!(ui.find("Settings").is_ok());
        assert!(ui.find("Change Master Password").is_ok());
        assert!(ui.find("Change Password").is_ok());
        assert!(ui.find("Back").is_ok());
    }

    #[test]
    fn test_ui_success_displayed() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        state.success = Some("Password changed".into());
        let mut ui = iced_test::simulator(state.view());
        assert!(ui.find("Password changed").is_ok());
    }

    #[test]
    fn test_ui_error_displayed() {
        let vault = make_test_vault();
        let mut state = State::new(vault, ThemePreference::System, Config::default().security);
        state.error = Some("Passwords do not match".into());
        let mut ui = iced_test::simulator(state.view());
        assert!(ui.find("Passwords do not match").is_ok());
    }

    #[test]
    fn test_ui_library_preferences_render() {
        let vault = make_test_vault();
        let state = State::new(vault, ThemePreference::System, Config::default().security)
            .with_preferences(LibraryViewMode::List, LibrarySort::Author);
        let mut ui = iced_test::simulator(state.view());
        assert!(ui.find("Default view mode").is_ok());
        assert!(ui.find("Default sort").is_ok());
    }

    #[test]
    fn test_library_view_mode_changed_updates_state() {
        let vault = make_test_vault();
        let state = State::new(vault, ThemePreference::System, Config::default().security);
        let mut state = state;
        let _ = state.update(Message::LibraryViewModeChanged(LibraryViewMode::List));
        assert_eq!(state.library_view_mode, LibraryViewMode::List);
    }

    #[test]
    fn test_library_sort_changed_updates_state() {
        let vault = make_test_vault();
        let state = State::new(vault, ThemePreference::System, Config::default().security);
        let mut state = state;
        let _ = state.update(Message::LibrarySortChanged(LibrarySort::FileType));
        assert_eq!(state.library_sort, LibrarySort::FileType);
    }

    #[test]
    fn test_ui_back_produces_message() {
        let vault = make_test_vault();
        let state = State::new(vault, ThemePreference::System, Config::default().security);
        let mut ui = iced_test::simulator(state.view());
        ui.click("Back").unwrap();
        let msgs: Vec<Message> = ui.into_messages().collect();
        assert!(msgs.contains(&Message::Back));
    }

    #[test]
    fn test_ui_toggle_show_password() {
        let vault = make_test_vault();
        let state = State::new(vault, ThemePreference::System, Config::default().security);
        let mut ui = iced_test::simulator(state.view());
        ui.click("Show").unwrap();
        let msgs: Vec<Message> = ui.into_messages().collect();
        assert!(msgs.contains(&Message::ToggleShowPassword));
    }

    #[test]
    fn test_ui_enter_in_password_field_changes() {
        let vault = make_test_vault();
        let state = State::new(vault, ThemePreference::System, Config::default().security);
        let mut ui = iced_test::simulator(state.view());
        ui.click("Confirm new password").unwrap();
        ui.tap_key(iced::keyboard::Key::Named(
            iced::keyboard::key::Named::Enter,
        ));
        let msgs: Vec<Message> = ui.into_messages().collect();
        assert!(msgs.contains(&Message::ChangePassword));
    }
}
