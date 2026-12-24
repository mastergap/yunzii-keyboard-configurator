//! Application entry point: the iced window and its top-level state.
//!
//! The shell (sidebar, inspector, banner) is built up step by step, see ADR-0006.

mod connection;
mod pending;
mod shell;
mod theme;

use connection::Connection;
use iced::theme::Mode;
use iced::{Element, Subscription, Task, Theme};
use pending::Pending;
use shell::Section;
use theme::ThemeState;

/// Window and application title.
const APP_TITLE: &str = "B75 Configurator";

/// Top-level application state.
#[derive(Debug, Default)]
struct App {
    theme: ThemeState,
    connection: Connection,
    section: Section,
    pending: Pending,
}

/// Everything that can happen in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Message {
    SampleEditMade,
    DiscardRequested,
    ApplyAllRequested,
    SectionSelected(Section),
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
            section: Section::default(),
            pending: Pending::default(),
        };
        (app, iced::system::theme().map(Message::SystemThemeChanged))
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::SampleEditMade => self.pending.record_edit(self.section),
            // No section writes to the keyboard yet, so applying only forgets the pending edits.
            Message::DiscardRequested | Message::ApplyAllRequested => self.pending.clear_all(),
            Message::SectionSelected(section) => self.section = section,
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
        shell::View {
            section: self.section,
            connection: &self.connection,
            appearance: self.theme.appearance(),
            pending: &self.pending,
            on_select: Message::SectionSelected,
            on_theme_toggle: Message::ThemeToggled,
            on_rescan: Message::RescanRequested,
            on_discard: Message::DiscardRequested,
            on_apply_all: Message::ApplyAllRequested,
            on_sample_edit: Message::SampleEditMade,
        }
        .build()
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
    use super::{App, Connection, Message, Mode, Section};
    use crate::theme::Appearance;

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

    #[test]
    fn selecting_a_section_switches_the_content_and_keeps_the_theme() {
        let mut app = App::default();
        assert_eq!(app.section, Section::Keys);
        app.update(Message::ThemeToggled);
        app.update(Message::SectionSelected(Section::Macros));
        assert_eq!(app.section, Section::Macros);
        assert_eq!(app.theme.appearance(), Appearance::Dark);
    }

    #[test]
    fn switching_sections_keeps_pending_edits() {
        let mut app = App::default();
        app.update(Message::SampleEditMade);
        app.update(Message::SectionSelected(Section::Lighting));
        app.update(Message::SampleEditMade);
        app.update(Message::SectionSelected(Section::Keys));
        assert_eq!(app.pending.count(Section::Keys), 1);
        assert_eq!(app.pending.count(Section::Lighting), 1);
    }

    #[test]
    fn discard_and_apply_all_clear_the_pending_edits() {
        for message in [Message::DiscardRequested, Message::ApplyAllRequested] {
            let mut app = App::default();
            app.update(Message::SampleEditMade);
            app.update(Message::SectionSelected(Section::Settings));
            app.update(Message::SampleEditMade);
            assert_eq!(app.pending.total(), 2);
            app.update(message);
            assert_eq!(app.pending.total(), 0);
        }
    }
}
