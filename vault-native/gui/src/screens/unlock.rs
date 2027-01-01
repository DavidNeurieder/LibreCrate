use iced::{
    widget::{button, column, container, text},
    Element, Length, Task,
};
use std::sync::Arc;

use super::Navigation;
use crate::config::Config;
use crate::vault::Vault;
use crate::widgets::common;

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    PasswordChanged(String),
    ToggleShowPassword,
    Submit,
    VaultOpened(Result<Vault, String>),
    CreateNewVault,
}

pub struct State {
    pub password: String,
    pub show_password: bool,
    pub error: Option<String>,
    pub loading: bool,
    pub vault_exists: bool,
}

impl State {
    const PASSWORD_INPUT_ID: &'static str = "unlock-password";

    pub fn new() -> Self {
        let config = Config::load();
        let vault_exists = config
            .vault_dir
            .as_ref()
            .map(|d| {
                let enc = d.join("encryption");
                enc.join("wrapped_master_key").exists() || enc.join("master_key").exists()
            })
            .unwrap_or(false);

        Self {
            password: String::new(),
            show_password: false,
            error: None,
            loading: false,
            vault_exists,
        }
    }

    pub fn focus_password() -> Task<crate::app::Message> {
        iced::widget::operation::focus(iced::widget::Id::new(Self::PASSWORD_INPUT_ID))
    }

    pub fn update(&mut self, message: Message) -> Task<crate::app::Message> {
        match message {
            Message::PasswordChanged(pw) => {
                self.password = pw;
                self.error = None;
                Task::none()
            }
            Message::ToggleShowPassword => {
                self.show_password = !self.show_password;
                Task::none()
            }
            Message::Submit => {
                if self.password.is_empty() {
                    self.error = Some("Password is required".into());
                    return Task::none();
                }
                self.loading = true;
                self.error = None;
                let password = self.password.clone();
                let dir = Config::load()
                    .vault_dir
                    .unwrap_or_else(Config::vault_data_dir);
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || -> Result<Vault, String> {
                            Vault::open(&dir, &password).map_err(|e| e.to_string())
                        })
                        .await
                        .map_err(|e| e.to_string())?
                    },
                    |result| match result {
                        Ok(vault) => {
                            crate::app::Message::Navigate(Navigation::Library(Arc::new(vault)))
                        }
                        Err(e) => crate::app::Message::Unlock(Message::VaultOpened(Err(e))),
                    },
                )
            }
            Message::VaultOpened(Ok(vault)) => {
                self.loading = false;
                Task::done(crate::app::Message::Navigate(Navigation::Library(
                    Arc::new(vault),
                )))
            }
            Message::VaultOpened(Err(e)) => {
                self.loading = false;
                self.error = Some(e);
                Task::none()
            }
            Message::CreateNewVault => {
                Task::done(crate::app::Message::Navigate(Navigation::FirstRun))
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let content: Element<'_, Message> = if self.vault_exists {
            container(
                column![
                    text("LibreCrate").size(32),
                    text("Enter your master password to unlock.").size(14),
                    common::secure_field_id(
                        "Master password",
                        &self.password,
                        self.show_password,
                        Message::PasswordChanged,
                        Message::ToggleShowPassword,
                        Some(Message::Submit),
                        Some(iced::widget::Id::new(Self::PASSWORD_INPUT_ID)),
                    ),
                    if let Some(ref err) = self.error {
                        text(err)
                            .color(iced::Color::from_rgb(1.0, 0.3, 0.3))
                            .size(13)
                    } else {
                        text("")
                    },
                    button("Unlock").on_press(Message::Submit),
                ]
                .spacing(12)
                .align_x(iced::Alignment::Center)
                .padding(32)
                .width(360),
            )
            .style(common::card_style())
            .into()
        } else {
            container(
                column![
                    text("LibreCrate").size(32),
                    text("No vault found. Create one to get started.").size(14),
                    button("Create New Vault").on_press(Message::CreateNewVault),
                ]
                .spacing(12)
                .align_x(iced::Alignment::Center)
                .padding(32)
                .width(360),
            )
            .style(common::card_style())
            .into()
        };

        container(content)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state_no_vault() {
        let state = State::new();
        assert!(state.password.is_empty());
        assert!(!state.show_password);
        assert!(state.error.is_none());
        assert!(!state.loading);
    }

    #[test]
    fn test_password_changed() {
        let mut state = State::new();
        let _ = state.update(Message::PasswordChanged("p4ss".into()));
        assert_eq!(state.password, "p4ss");
        assert!(state.error.is_none());
    }

    #[test]
    fn test_toggle_show_password() {
        let mut state = State::new();
        assert!(!state.show_password);
        let _ = state.update(Message::ToggleShowPassword);
        assert!(state.show_password);
        let _ = state.update(Message::ToggleShowPassword);
        assert!(!state.show_password);
    }

    #[test]
    fn test_submit_empty_password() {
        let mut state = State::new();
        let _ = state.update(Message::Submit);
        assert_eq!(state.error, Some("Password is required".into()));
    }

    #[test]
    fn test_vault_opened_error() {
        let mut state = State::new();
        state.loading = true;
        let _ = state.update(Message::VaultOpened(Err("bad key".into())));
        assert!(!state.loading);
        assert_eq!(state.error, Some("bad key".into()));
    }

    #[test]
    fn test_view_no_vault() {
        let state = State::new();
        let _view = state.view();
    }

    #[test]
    fn test_view_with_password_input() {
        let mut state = State::new();
        state.vault_exists = true;
        state.password = "mypassword".into();
        let _view = state.view();
    }

    #[test]
    fn test_view_with_error() {
        let mut state = State::new();
        state.vault_exists = true;
        state.error = Some("Invalid password".into());
        let _view = state.view();
    }

    #[test]
    fn test_view_show_password_button() {
        let mut state = State::new();
        state.vault_exists = true;
        let mut ui = iced_test::simulator(state.view());
        assert!(ui.find("Show").is_ok());
    }

    #[test]
    fn test_ui_no_vault_found() {
        let mut state = State::new();
        state.vault_exists = false;
        let mut ui = iced_test::simulator(state.view());
        assert!(ui.find("LibreCrate").is_ok());
        assert!(ui
            .find("No vault found. Create one to get started.")
            .is_ok());
        assert!(ui.find("Create New Vault").is_ok());
    }

    #[test]
    fn test_ui_create_new_vault_produces_message() {
        let mut state = State::new();
        state.vault_exists = false;
        let mut ui = iced_test::simulator(state.view());
        ui.click("Create New Vault").unwrap();
        let msgs: Vec<Message> = ui.into_messages().collect();
        assert!(msgs.contains(&Message::CreateNewVault));
    }

    #[test]
    fn test_ui_error_displayed() {
        let mut state = State::new();
        state.vault_exists = true;
        state.error = Some("Invalid password".into());
        let mut ui = iced_test::simulator(state.view());
        assert!(ui.find("Invalid password").is_ok());
    }

    #[test]
    fn test_ui_toggle_show_password() {
        let mut state = State::new();
        state.vault_exists = true;
        let mut ui = iced_test::simulator(state.view());
        ui.click("Show").unwrap();
        let msgs: Vec<Message> = ui.into_messages().collect();
        assert!(msgs.contains(&Message::ToggleShowPassword));
    }

    #[test]
    fn test_ui_enter_in_password_field_submits() {
        let mut state = State::new();
        state.vault_exists = true;
        let mut ui = iced_test::simulator(state.view());
        ui.click("Master password").unwrap();
        ui.tap_key(iced::keyboard::Key::Named(
            iced::keyboard::key::Named::Enter,
        ));
        let msgs: Vec<Message> = ui.into_messages().collect();
        assert!(msgs.contains(&Message::Submit));
    }
}
