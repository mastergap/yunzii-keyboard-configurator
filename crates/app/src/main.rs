//! Application entry point: the iced window and its top-level state.
//!
//! The shell (sidebar, inspector, banner) is built up step by step, see ADR-0006.

mod connection;

use connection::Connection;
use iced::widget::{button, column, container, row, text};
use iced::{Element, Fill, Theme};
use yunzii_device::SUPPORTED_DEVICE_NAME;

/// Window and application title.
const APP_TITLE: &str = "B75 Configurator";

/// Top-level application state.
#[derive(Debug, Default)]
struct App {
    dark: bool,
    connection: Connection,
}

/// Everything that can happen in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Message {
    ThemeToggled,
    RescanRequested,
}

impl App {
    /// Starts the app with a first scan for the keyboard.
    fn new() -> Self {
        Self {
            dark: false,
            connection: Connection::scan(),
        }
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::ThemeToggled => self.dark = !self.dark,
            Message::RescanRequested => self.connection = Connection::scan(),
        }
    }

    fn theme(&self) -> Theme {
        if self.dark { Theme::Dark } else { Theme::Light }
    }

    fn view(&self) -> Element<'_, Message> {
        let toggle = button(if self.dark {
            "Light theme"
        } else {
            "Dark theme"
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
        .run()
}

#[cfg(test)]
mod tests {
    use super::{App, Connection, Message};
    use iced::Theme;

    #[test]
    fn theme_toggle_switches_between_light_and_dark() {
        let mut app = App::default();
        assert_eq!(app.theme(), Theme::Light);
        app.update(Message::ThemeToggled);
        assert_eq!(app.theme(), Theme::Dark);
        app.update(Message::ThemeToggled);
        assert_eq!(app.theme(), Theme::Light);
    }

    #[test]
    fn rescan_replaces_the_connection_state_without_touching_the_theme() {
        let mut app = App::default();
        app.update(Message::ThemeToggled);
        app.connection = Connection::Multiple;
        app.update(Message::RescanRequested);
        assert_ne!(app.connection, Connection::Multiple);
        assert_eq!(app.theme(), Theme::Dark);
    }
}
