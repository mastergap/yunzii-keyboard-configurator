//! Application entry point: the iced window and its top-level state.
//!
//! The shell (sidebar, inspector, banner) is built up step by step, see ADR-0006.

use iced::widget::{button, column, container, text};
use iced::{Element, Fill, Theme};
use yunzii_device::SUPPORTED_DEVICE_NAME;

/// Window and application title.
const APP_TITLE: &str = "B75 Configurator";

/// Top-level application state.
#[derive(Debug, Default)]
struct App {
    dark: bool,
}

/// Everything that can happen in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Message {
    ThemeToggled,
}

impl App {
    fn update(&mut self, message: Message) {
        match message {
            Message::ThemeToggled => self.dark = !self.dark,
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
        container(
            column![
                text(format!("{APP_TITLE} for {SUPPORTED_DEVICE_NAME}")).size(24),
                text("Unofficial, offline."),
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
    iced::application(App::default, App::update, App::view)
        .title(APP_TITLE)
        .theme(App::theme)
        .run()
}

#[cfg(test)]
mod tests {
    use super::{App, Message};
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
}
