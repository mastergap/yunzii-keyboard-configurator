//! Application entry point: the iced window and its top-level state.
//!
//! The shell (sidebar, inspector, banner) is built up step by step, see ADR-0006.

mod access;
mod assignments;
mod catalogue;
mod connection;
mod inspector;
mod keyboard;
mod pending;
mod shell;
#[cfg(test)]
mod testdata;
mod theme;

use access::{AccessSetup, Drawer, Drawers, SetupOutcome};
use assignments::{Keymap, KeymapState, is_locked};
use catalogue::{Tab, name_of};
use connection::Connection;
use iced::theme::Mode;
use iced::{Element, Subscription, Task, Theme, window};
use inspector::Picker;
use keyboard::{KeyId, KeyMarks};
use pending::Pending;
use shell::Section;
use theme::ThemeState;
use yunzii_device::{KeyAction, KeyTarget};

/// Window and application title.
const APP_TITLE: &str = "B75 Configurator";

/// Top-level application state.
#[derive(Debug, Default)]
struct App {
    theme: ThemeState,
    connection: Connection,
    access: AccessSetup,
    drawers: Drawers,
    section: Section,
    pending: Pending,
    /// The window that was asked to close while edits were unsaved; the user is being asked.
    closing: Option<window::Id>,
    selected_key: Option<KeyId>,
    key_marks: KeyMarks,
    keymap: KeymapState,
    picker: Picker,
}

/// Everything that can happen in the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Message {
    KeySelected(KeyId),
    CloseRequested(window::Id),
    CloseApplyRequested,
    CloseDiscardRequested,
    CloseCancelled,
    SampleEditMade,
    DiscardRequested,
    ApplyAllRequested,
    SectionSelected(Section),
    ThemeToggled,
    SystemThemeChanged(Mode),
    RescanRequested,
    SetupRequested,
    SetupDeclined,
    SetupConfirmed,
    SetupFinished(SetupOutcome),
    SetupDismissed,
    DrawerToggled(Drawer),
    CopyCommandsRequested,
    KeymapRead(Result<Box<Keymap>, String>),
    KeyAssigned(KeyAction),
    ResetKeyRequested,
    TabSelected(Tab),
    SearchChanged(String),
}

impl App {
    /// Starts the app with a first scan for the keyboard.
    fn new() -> (Self, Task<Message>) {
        let mut app = Self {
            theme: ThemeState::default(),
            connection: Connection::scan(),
            access: AccessSetup::default(),
            drawers: Drawers::default(),
            section: Section::default(),
            pending: Pending::default(),
            closing: None,
            selected_key: None,
            key_marks: KeyMarks::default(),
            keymap: KeymapState::default(),
            picker: Picker::default(),
        };
        let read = app.start_reading();
        let theme = iced::system::theme().map(Message::SystemThemeChanged);
        (app, Task::batch([theme, read]))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let starts_setup =
            message == Message::SetupConfirmed && self.access == AccessSetup::Confirming;
        let copies = message == Message::CopyCommandsRequested;
        if let Some(id) = self.apply(message) {
            return window::close(id);
        }
        if copies {
            return iced::clipboard::write(access::manual_commands());
        }
        if starts_setup {
            return Task::perform(access::run_setup_in_background(), Message::SetupFinished);
        }
        self.start_reading()
    }

    /// Reads the keymap once a keyboard is connected and nothing was read yet.
    fn start_reading(&mut self) -> Task<Message> {
        if !self.connection.is_detected() || self.keymap != KeymapState::NotRead {
            return Task::none();
        }
        self.keymap = KeymapState::Reading;
        Task::perform(assignments::read_in_background(), Message::KeymapRead)
    }

    /// Applies a message to the state. Returns the window to close, if the message ends the app.
    ///
    /// Writing to the keyboard needs a connected keyboard: Apply is ignored without one and the
    /// edits stay pending (ADR-0006).
    fn apply(&mut self, message: Message) -> Option<window::Id> {
        match message {
            Message::KeySelected(id) => self.selected_key = Some(id),
            // Stands in for real edits until the keymap sections exist (ADR-0006): the edit
            // changes the selected key, and discarding takes the marker away again.
            Message::SampleEditMade => {
                self.pending.record_edit(self.section);
                if let Some(id) = self.selected_key {
                    self.key_marks.mark_modified(id);
                }
            }
            Message::DiscardRequested => {
                self.pending.clear_all();
                self.key_marks.clear_modified();
            }
            // No section writes to the keyboard yet, so applying only forgets the pending edits.
            Message::ApplyAllRequested => self.apply_pending(),
            Message::SectionSelected(section) => self.section = section,
            Message::ThemeToggled => self.theme.toggle(),
            Message::SystemThemeChanged(mode) => self.theme.set_system(mode),
            Message::RescanRequested => self.rescan(),
            Message::SetupRequested => {
                self.access.request();
                self.drawers.close();
            }
            Message::DrawerToggled(drawer) => self.drawers.toggle(drawer),
            // The clipboard write itself is started by `update`, which sees the same message.
            Message::CopyCommandsRequested => self.drawers.mark_copied(),
            Message::SetupDeclined => self.access.decline(),
            // The installer itself is started by `update`, which sees the same message.
            Message::SetupConfirmed => {
                self.access.confirm();
            }
            Message::SetupFinished(outcome) => {
                let installed = outcome == SetupOutcome::Installed;
                self.access.finished(outcome);
                if installed {
                    self.rescan();
                }
            }
            Message::SetupDismissed => self.access.dismiss_done(),
            Message::KeymapRead(result) => self.keymap = KeymapState::from_result(result),
            Message::KeyAssigned(action) => {
                if let (Some((target, read)), Some(_)) = (self.editable_key(), name_of(action)) {
                    self.pending.set_key(target, action, read);
                }
            }
            Message::ResetKeyRequested => {
                if let Some((target, _)) = self.editable_key() {
                    self.pending.reset_key(target);
                }
            }
            Message::TabSelected(tab) => self.picker.tab = tab,
            Message::SearchChanged(search) => self.picker.search = search,
            Message::CloseRequested(id) => {
                if self.pending.total() == 0 {
                    return Some(id);
                }
                self.closing = Some(id);
            }
            Message::CloseApplyRequested => {
                self.apply_pending();
                return self.closing.take_if(|_| self.pending.total() == 0);
            }
            Message::CloseDiscardRequested => {
                self.pending.clear_all();
                self.key_marks.clear_modified();
                return self.closing.take();
            }
            Message::CloseCancelled => self.closing = None,
        }
        None
    }

    /// The selected key as a write target with the entry read from the keyboard, when the
    /// section edits a layer, the keymap is read and the key is not locked.
    fn editable_key(&self) -> Option<(KeyTarget, KeyAction)> {
        let layer = self.section.layer()?;
        let key = keyboard::key(self.selected_key?)?;
        let KeymapState::Loaded(keymap) = &self.keymap else {
            return None;
        };
        let read = keymap.action(layer, key)?;
        (!is_locked(key, layer, read)).then(|| (inspector::target(key, layer), read))
    }

    /// Looks for the keyboard again and lets the access banner react to the result.
    fn rescan(&mut self) {
        self.connection = Connection::scan();
        self.keymap = KeymapState::NotRead;
        self.connection_changed();
    }

    /// Lets the access banner react to the current connection state.
    fn connection_changed(&mut self) {
        self.access.connection_changed(&self.connection);
        if self.connection != Connection::NoPermission {
            self.drawers.close();
        }
    }

    /// Writes the pending edits when the keyboard is there; otherwise keeps them.
    ///
    /// Key edits are never written yet (ADR-0009, the Apply step), so they stay pending.
    fn apply_pending(&mut self) {
        if self.connection.is_detected() {
            self.pending.clear_counters();
        }
    }

    fn theme(&self) -> Theme {
        theme::theme(self.theme.appearance())
    }

    fn subscription(_state: &Self) -> Subscription<Message> {
        Subscription::batch([
            iced::system::theme_changes().map(Message::SystemThemeChanged),
            window::close_requests().map(Message::CloseRequested),
        ])
    }

    fn view(&self) -> Element<'_, Message> {
        shell::View {
            section: self.section,
            connection: &self.connection,
            access: &self.access,
            drawers: self.drawers,
            appearance: self.theme.appearance(),
            pending: &self.pending,
            closing: self.closing.is_some(),
            selected_key: self.selected_key,
            marks: &self.key_marks,
            keymap: &self.keymap,
            picker: &self.picker,
            on_assign: Message::KeyAssigned,
            on_reset_key: Message::ResetKeyRequested,
            on_tab: Message::TabSelected,
            on_search: Message::SearchChanged,
            on_key_select: Message::KeySelected,
            on_select: Message::SectionSelected,
            on_theme_toggle: Message::ThemeToggled,
            on_rescan: Message::RescanRequested,
            on_setup: Message::SetupRequested,
            on_drawer: Message::DrawerToggled,
            on_copy: Message::CopyCommandsRequested,
            on_setup_decline: Message::SetupDeclined,
            on_setup_confirm: Message::SetupConfirmed,
            on_setup_dismiss: Message::SetupDismissed,
            on_discard: Message::DiscardRequested,
            on_apply_all: Message::ApplyAllRequested,
            on_sample_edit: Message::SampleEditMade,
            on_close_apply: Message::CloseApplyRequested,
            on_close_discard: Message::CloseDiscardRequested,
            on_close_cancel: Message::CloseCancelled,
        }
        .build()
    }
}

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title(APP_TITLE)
        .theme(App::theme)
        .subscription(App::subscription)
        .exit_on_close_request(false)
        .run()
}

#[cfg(test)]
mod tests {
    use super::{
        AccessSetup, App, Connection, Drawer, KeyAction, KeymapState, Message, Mode, Section,
        SetupOutcome, Tab,
    };
    use crate::theme::Appearance;
    use iced::window;
    use yunzii_device::{FirmwareFunction, WriteLayer};

    fn connected_app() -> App {
        App {
            connection: Connection::Detected,
            ..App::default()
        }
    }

    #[test]
    fn theme_toggle_switches_between_light_and_dark() {
        let mut app = App::default();
        assert_eq!(app.theme.appearance(), Appearance::Light);
        app.apply(Message::ThemeToggled);
        assert_eq!(app.theme.appearance(), Appearance::Dark);
        app.apply(Message::ThemeToggled);
        assert_eq!(app.theme.appearance(), Appearance::Light);
    }

    #[test]
    fn os_theme_changes_are_followed_until_the_user_toggles() {
        let mut app = App::default();
        app.apply(Message::SystemThemeChanged(Mode::Dark));
        assert_eq!(app.theme.appearance(), Appearance::Dark);
        app.apply(Message::ThemeToggled);
        app.apply(Message::SystemThemeChanged(Mode::Dark));
        assert_eq!(app.theme.appearance(), Appearance::Light);
    }

    #[test]
    fn rescan_replaces_the_connection_state_without_touching_the_theme() {
        let mut app = App::default();
        app.apply(Message::ThemeToggled);
        app.connection = Connection::Multiple;
        app.apply(Message::RescanRequested);
        assert_ne!(app.connection, Connection::Multiple);
        assert_eq!(app.theme.appearance(), Appearance::Dark);
    }

    #[test]
    fn selecting_a_section_switches_the_content_and_keeps_the_theme() {
        let mut app = App::default();
        assert_eq!(app.section, Section::Keys);
        app.apply(Message::ThemeToggled);
        app.apply(Message::SectionSelected(Section::Macros));
        assert_eq!(app.section, Section::Macros);
        assert_eq!(app.theme.appearance(), Appearance::Dark);
    }

    #[test]
    fn switching_sections_keeps_pending_edits() {
        let mut app = App::default();
        app.apply(Message::SampleEditMade);
        app.apply(Message::SectionSelected(Section::Lighting));
        app.apply(Message::SampleEditMade);
        app.apply(Message::SectionSelected(Section::Keys));
        assert_eq!(app.pending.count(Section::Keys), 1);
        assert_eq!(app.pending.count(Section::Lighting), 1);
    }

    #[test]
    fn discard_and_apply_all_clear_the_pending_edits() {
        for message in [Message::DiscardRequested, Message::ApplyAllRequested] {
            let mut app = connected_app();
            app.apply(Message::SampleEditMade);
            app.apply(Message::SectionSelected(Section::Settings));
            app.apply(Message::SampleEditMade);
            assert_eq!(app.pending.total(), 2);
            app.apply(message);
            assert_eq!(app.pending.total(), 0);
        }
    }

    #[test]
    fn a_finished_read_is_kept_and_a_rescan_asks_for_a_new_one() {
        let mut app = App::default();
        app.apply(Message::KeymapRead(Err("unplugged".to_owned())));
        assert_eq!(app.keymap, KeymapState::Failed("unplugged".to_owned()));
        app.apply(Message::RescanRequested);
        assert_eq!(app.keymap, KeymapState::NotRead);
    }

    #[test]
    fn the_keymap_is_read_only_with_a_keyboard_and_only_once() {
        let mut app = App::default();
        let _ = app.start_reading();
        assert_eq!(app.keymap, KeymapState::NotRead);
        app.connection = Connection::Detected;
        let _ = app.start_reading();
        assert_eq!(app.keymap, KeymapState::Reading);
        app.keymap = KeymapState::Failed("x".to_owned());
        let _ = app.start_reading();
        assert_eq!(app.keymap, KeymapState::Failed("x".to_owned()));
    }

    fn app_with_keymap() -> App {
        App {
            connection: Connection::Detected,
            keymap: KeymapState::Loaded(Box::new(crate::testdata::captured_keymap())),
            ..App::default()
        }
    }

    const KEY_A: KeyAction = KeyAction::Keyboard(0x04);

    #[test]
    fn choosing_a_key_stages_an_edit_with_the_entry_that_was_read() {
        let mut app = app_with_keymap();
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::KeyAssigned(KEY_A));
        assert_eq!(app.pending.count(Section::Keys), 1);
        let edit = app.pending.key_edits()[0];
        assert_eq!((edit.action, edit.was), (KEY_A, KeyAction::Keyboard(0x14)));
        assert_eq!(
            app.pending.banner_text().as_deref(),
            Some("1 unsaved change in Keys")
        );
    }

    #[test]
    fn reset_key_takes_the_edit_back_and_a_second_choice_keeps_the_first_was() {
        let mut app = app_with_keymap();
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::KeyAssigned(KEY_A));
        app.apply(Message::KeyAssigned(KeyAction::Keyboard(0x05)));
        assert_eq!(app.pending.key_edits()[0].was, KeyAction::Keyboard(0x14));
        app.apply(Message::ResetKeyRequested);
        assert_eq!(app.pending.total(), 0);
    }

    #[test]
    fn locked_keys_and_names_outside_the_catalogue_are_never_staged() {
        let mut app = app_with_keymap();
        app.apply(Message::KeySelected("Fn"));
        app.apply(Message::KeyAssigned(KEY_A));
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::KeyAssigned(KeyAction::Keyboard(0xF0)));
        app.apply(Message::KeyAssigned(KeyAction::Function(
            FirmwareFunction::Reset,
        )));
        assert_eq!(app.pending.total(), 0);
    }

    #[test]
    fn nothing_is_staged_without_a_read_keymap_or_on_a_section_without_a_layer() {
        let mut app = App::default();
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::KeyAssigned(KEY_A));
        assert_eq!(app.pending.total(), 0);
        let mut app = app_with_keymap();
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::SectionSelected(Section::Lighting));
        app.apply(Message::KeyAssigned(KEY_A));
        assert_eq!(app.pending.total(), 0);
    }

    #[test]
    fn the_fn_layer_has_its_own_edits() {
        let mut app = app_with_keymap();
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::KeyAssigned(KEY_A));
        app.apply(Message::SectionSelected(Section::FnLayer));
        app.apply(Message::KeyAssigned(KEY_A));
        let layers: Vec<_> = app
            .pending
            .key_edits()
            .iter()
            .map(|e| e.target.layer)
            .collect();
        assert_eq!(layers, [WriteLayer::Base, WriteLayer::Fn]);
    }

    #[test]
    fn apply_all_does_not_pretend_to_write_key_edits_and_discard_forgets_them() {
        let mut app = app_with_keymap();
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::KeyAssigned(KEY_A));
        app.apply(Message::ApplyAllRequested);
        assert_eq!(app.pending.total(), 1);
        app.apply(Message::DiscardRequested);
        assert_eq!(app.pending.total(), 0);
    }

    #[test]
    fn the_picker_remembers_its_tab_and_search() {
        let mut app = App::default();
        app.apply(Message::TabSelected(Tab::Media));
        app.apply(Message::SearchChanged("vol".to_owned()));
        assert_eq!(app.picker.tab, Tab::Media);
        assert_eq!(app.picker.search, "vol");
    }

    #[test]
    fn closing_a_clean_window_closes_it() {
        let mut app = App::default();
        let id = window::Id::unique();
        assert_eq!(app.apply(Message::CloseRequested(id)), Some(id));
    }

    #[test]
    fn closing_with_unsaved_edits_asks_first_and_cancel_keeps_everything() {
        let mut app = App::default();
        let id = window::Id::unique();
        app.apply(Message::SampleEditMade);
        assert_eq!(app.apply(Message::CloseRequested(id)), None);
        assert_eq!(app.closing, Some(id));
        assert_eq!(app.apply(Message::CloseCancelled), None);
        assert_eq!(app.closing, None);
        assert_eq!(app.pending.total(), 1);
    }

    #[test]
    fn discard_and_close_forgets_the_edits_and_closes() {
        let mut app = App::default();
        let id = window::Id::unique();
        app.apply(Message::SampleEditMade);
        app.apply(Message::CloseRequested(id));
        assert_eq!(app.apply(Message::CloseDiscardRequested), Some(id));
        assert_eq!(app.pending.total(), 0);
    }

    #[test]
    fn apply_and_close_works_only_with_the_keyboard_connected() {
        let mut app = App::default();
        let id = window::Id::unique();
        app.apply(Message::SampleEditMade);
        app.apply(Message::CloseRequested(id));
        assert_eq!(app.apply(Message::CloseApplyRequested), None);
        assert_eq!(app.pending.total(), 1);
        assert_eq!(app.closing, Some(id));
        app.connection = Connection::Detected;
        assert_eq!(app.apply(Message::CloseApplyRequested), Some(id));
        assert_eq!(app.pending.total(), 0);
    }

    #[test]
    fn a_disconnected_keyboard_keeps_the_edits_and_blocks_apply() {
        let mut app = connected_app();
        app.apply(Message::SampleEditMade);
        app.connection = Connection::NotFound;
        app.apply(Message::ApplyAllRequested);
        assert_eq!(app.pending.total(), 1);
        app.connection = Connection::Detected;
        app.apply(Message::ApplyAllRequested);
        assert_eq!(app.pending.total(), 0);
    }

    #[test]
    fn selecting_a_key_marks_it_and_a_sample_edit_flags_it_until_discarded() {
        let mut app = App::default();
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::SectionSelected(Section::Lighting));
        assert_eq!(app.selected_key, Some("Q"));
        app.apply(Message::SampleEditMade);
        assert!(app.key_marks.is_modified("Q"));
        app.apply(Message::DiscardRequested);
        assert!(!app.key_marks.is_modified("Q"));
        assert_eq!(app.selected_key, Some("Q"));
    }

    #[test]
    fn edits_are_kept_while_the_keyboard_cannot_be_opened() {
        let mut app = App {
            connection: Connection::NoPermission,
            ..App::default()
        };
        app.apply(Message::SampleEditMade);
        app.apply(Message::ApplyAllRequested);
        assert_eq!(app.pending.total(), 1);
    }

    #[test]
    fn setup_needs_a_confirmation_and_ends_with_the_outcome() {
        let mut app = App {
            connection: Connection::NoPermission,
            ..App::default()
        };
        app.apply(Message::SetupConfirmed);
        assert_eq!(app.access, AccessSetup::Idle);
        app.apply(Message::SetupRequested);
        assert_eq!(app.access, AccessSetup::Confirming);
        app.apply(Message::SetupConfirmed);
        assert_eq!(app.access, AccessSetup::Waiting);
        app.apply(Message::SetupFinished(SetupOutcome::Cancelled));
        assert_eq!(app.access, AccessSetup::Cancelled);
        app.apply(Message::SetupRequested);
        app.apply(Message::SetupDeclined);
        assert_eq!(app.access, AccessSetup::Idle);
    }

    #[test]
    fn drawers_open_and_close_with_setup_and_copying_is_noted() {
        let mut app = App {
            connection: Connection::NoPermission,
            ..App::default()
        };
        app.apply(Message::DrawerToggled(Drawer::Manual));
        assert_eq!(app.drawers.open(), Some(Drawer::Manual));
        app.apply(Message::CopyCommandsRequested);
        assert!(app.drawers.copied());
        app.apply(Message::SetupRequested);
        assert_eq!(app.drawers.open(), None);
        app.apply(Message::DrawerToggled(Drawer::Details));
        app.connection = Connection::Detected;
        app.connection_changed();
        assert_eq!(app.drawers.open(), None);
    }
}
