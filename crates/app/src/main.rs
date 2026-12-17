//! Application entry point: the iced window and its top-level state.
//!
//! The shell (sidebar, inspector, banner) is built up step by step, see ADR-0006.

mod connection;
mod theme;

use connection::Connection;
use iced::theme::Mode;
use iced::widget::{button, column, container, row, text};
use iced::{Element, Fill, Subscription, Task, Theme};
use theme::{Appearance, ThemeState};
use yunzii_device::SUPPORTED_DEVICE_NAME;

/// Window and application title.
const APP_TITLE: &str = "B75 Configurator";

/// Top-level application state.
#[derive(Debug, Default)]
struct App {
    theme: ThemeState,
    connection: Connection,
}

/// Everything that can happen in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Message {
    ThemeToggled,
    SystemThemeChanged(Mode),
    RescanRequested,
}

impl App {
    /// Starts the app with a first scan for the keyboard.
    fn new() -> (Self, Task<Message>) {
        let app = Self {
            theme: ThemeState::default(),
            connection: Connection::scan(),
        };
        (app, iced::system::theme().map(Message::SystemThemeChanged))
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::ThemeToggled => self.theme.toggle(),
            Message::SystemThemeChanged(mode) => self.theme.set_system(mode),
            Message::RescanRequested => self.connection = Connection::scan(),
        }
    }

    fn theme(&self) -> Theme {
        theme::theme(self.theme.appearance())
    }

    fn subscription(_state: &Self) -> Subscription<Message> {
        iced::system::theme_changes().map(Message::SystemThemeChanged)
    }

    fn view(&self) -> Element<'_, Message> {
        let toggle = button(match self.theme.appearance() {
            Appearance::Light => "Dark theme",
            Appearance::Dark => "Light theme",
        })
        .on_press(Message::ThemeToggled);
        let status = row![
            text(if self.connection.is_detected() {
                "●"
            } else {
                "○"
            }),
            text(self.connection.label()),
            button("Rescan").on_press(Message::RescanRequested),
        ]
        .spacing(8);
        container(
            column![
                text(format!("{APP_TITLE} for {SUPPORTED_DEVICE_NAME}")).size(24),
                text("Unofficial, offline."),
                status,
                toggle,
            ]
            .spacing(12),
        )
        .padding(24)
        .width(Fill)
        .height(Fill)
        .into()
    }
}

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title(APP_TITLE)
        .theme(App::theme)
        .subscription(App::subscription)
        .run()
}

#[cfg(test)]
mod tests {
    use super::{App, Appearance, Connection, Message, Mode};

    #[test]
    fn theme_toggle_switches_between_light_and_dark() {
        let mut app = App::default();
        assert_eq!(app.theme.appearance(), Appearance::Light);
        app.update(Message::ThemeToggled);
        assert_eq!(app.theme.appearance(), Appearance::Dark);
        app.update(Message::ThemeToggled);
        assert_eq!(app.theme.appearance(), Appearance::Light);
    }

    #[test]
    fn os_theme_changes_are_followed_until_the_user_toggles() {
        let mut app = App::default();
        app.update(Message::SystemThemeChanged(Mode::Dark));
        assert_eq!(app.theme.appearance(), Appearance::Dark);
        app.update(Message::ThemeToggled);
        app.update(Message::SystemThemeChanged(Mode::Dark));
        assert_eq!(app.theme.appearance(), Appearance::Light);
    }

    #[test]
    fn rescan_replaces_the_connection_state_without_touching_the_theme() {
        let mut app = App::default();
        app.update(Message::ThemeToggled);
        app.connection = Connection::Multiple;
        app.update(Message::RescanRequested);
        assert_ne!(app.connection, Connection::Multiple);
        assert_eq!(app.theme.appearance(), Appearance::Dark);
    }
}
