//! Application entry point: the iced window and its top-level state.
//!
//! The shell (sidebar, inspector, banner) is built up step by step, see ADR-0006.

mod access;
mod apply_banner;
mod assignments;
mod catalogue;
mod connection;
mod inspector;
mod keyboard;
mod overview;
mod pending;
mod shell;
mod switching;
#[cfg(test)]
mod testdata;
mod theme;
mod writing;

use access::{AccessSetup, Drawer, Drawers, SetupOutcome};
use assignments::{Keymap, KeymapState, is_locked};
use catalogue::{Tab, name_of};
use connection::Connection;
use iced::theme::Mode;
use iced::{Element, Subscription, Task, Theme, window};
use inspector::Picker;
use keyboard::{KeyId, KeyMarks};
use pending::{KeyEdit, LightingEdit, Pending};
use shell::Section;
use switching::Switch;
use theme::ThemeState;
use writing::{Apply, LightingRestore, NotWritten, WriteOutcome};
use yunzii_device::{BASE_LAYERS, KeyAction, KeyChange, KeyTarget, SwitchOutcome};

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
    apply: Apply,
    switch: Switch,
    /// The next thing to run on the keyboard, picked up by `update`.
    job: Option<Job>,
    /// The edits of the write or restore that is running.
    in_flight: Vec<KeyEdit>,
    /// The lighting edit of the write or restore that is running.
    in_flight_lighting: Option<LightingEdit>,
}

/// Work for the keyboard that `update` starts in the background.
#[derive(Debug)]
enum Job {
    Write(Vec<KeyEdit>, Option<LightingEdit>, Box<Keymap>),
    Restore(Vec<KeyChange>, Option<LightingRestore>),
    Switch(u8),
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
    WriteFinished(Box<WriteOutcome>),
    RestoreAsked,
    RestoreConfirmed,
    RestoreCancelled,
    RestoreFinished(Result<(), String>),
    DetailsToggled,
    ApplyDismissed,
    RereadRequested,
    ProfileSelected(u8),
    SwitchFinished(u8, Result<SwitchOutcome, String>),
    SwitchDismissed,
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
            apply: Apply::default(),
            switch: Switch::default(),
            job: None,
            in_flight: Vec::new(),
            in_flight_lighting: None,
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
        let job = match self.job.take() {
            Some(Job::Write(edits, lighting, keymap)) => Task::perform(
                async move { writing::write_in_background(edits, lighting, keymap).await },
                |outcome| Message::WriteFinished(Box::new(outcome)),
            ),
            Some(Job::Restore(changes, lighting)) => Task::perform(
                writing::restore_in_background(changes, lighting),
                Message::RestoreFinished,
            ),
            Some(Job::Switch(profile)) => {
                Task::perform(switching::switch_in_background(profile), move |result| {
                    Message::SwitchFinished(profile, result)
                })
            }
            None => Task::none(),
        };
        Task::batch([job, self.start_reading()])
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
            // Edits are frozen while a write or restore runs.
            Message::DiscardRequested if !self.busy() => {
                self.pending.clear_all();
                self.key_marks.clear_modified();
            }
            Message::DiscardRequested => {}
            Message::ApplyAllRequested => {
                self.apply_pending();
                self.begin_write();
            }
            Message::SectionSelected(section) => self.section = section,
            Message::ThemeToggled => self.theme.toggle(),
            Message::SystemThemeChanged(mode) => self.theme.set_system(mode),
            // The keyboard is busy with a switch; reading it now would interleave with it.
            Message::RescanRequested => {
                if !self.switch.is_running() {
                    self.rescan();
                }
            }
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
            message @ (Message::KeymapRead(_)
            | Message::KeyAssigned(_)
            | Message::ResetKeyRequested
            | Message::WriteFinished(_)
            | Message::RestoreAsked
            | Message::RestoreConfirmed
            | Message::RestoreCancelled
            | Message::RestoreFinished(_)
            | Message::DetailsToggled
            | Message::ApplyDismissed
            | Message::RereadRequested
            | Message::ProfileSelected(_)
            | Message::SwitchFinished(..)
            | Message::SwitchDismissed
            | Message::TabSelected(_)
            | Message::SearchChanged(_)) => return self.keys_and_writing(message),
            Message::CloseRequested(id) => {
                if self.pending.total() == 0 {
                    return Some(id);
                }
                self.closing = Some(id);
            }
            Message::CloseApplyRequested => {
                self.apply_pending();
                self.begin_write();
                return self.closing.take_if(|_| self.pending.total() == 0);
            }
            Message::CloseDiscardRequested if self.busy() => {}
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
        if !keymap.can_edit(layer) {
            return None;
        }
        let read = keymap.action(layer, key)?;
        (!is_locked(key, layer, read))
            .then(|| (inspector::target(key, layer, keymap.profile()), read))
    }

    /// The messages of the key picker and of writing to the keyboard.
    fn keys_and_writing(&mut self, message: Message) -> Option<window::Id> {
        match message {
            Message::KeymapRead(result) => self.keymap = KeymapState::from_result(result),
            Message::KeyAssigned(action) if !self.busy() => {
                if let (Some((target, read)), Some(_)) = (self.editable_key(), name_of(action)) {
                    self.pending.set_key(target, action, read);
                }
            }
            Message::ResetKeyRequested if !self.busy() => {
                if let Some((target, _)) = self.editable_key() {
                    self.pending.reset_key(target);
                }
            }
            Message::WriteFinished(outcome) => return self.write_finished(*outcome),
            Message::RestoreAsked => {
                if let Apply::Done(report) = &mut self.apply {
                    report.confirming = true;
                }
            }
            Message::RestoreCancelled => {
                if let Apply::Done(report) = &mut self.apply {
                    report.confirming = false;
                }
            }
            Message::RestoreConfirmed => self.begin_restore(),
            Message::RestoreFinished(result) => {
                let targets: Vec<KeyTarget> = self.in_flight.drain(..).map(|e| e.target).collect();
                let lighting = self.in_flight_lighting.take();
                self.apply = match result {
                    Ok(()) => {
                        self.pending.settle(&targets);
                        if lighting.is_some() {
                            self.pending.settle_lighting();
                        }
                        Apply::Restored(targets.len() + usize::from(lighting.is_some()))
                    }
                    Err(reason) => Apply::RestoreFailed(reason),
                };
                self.keymap = KeymapState::NotRead;
            }
            Message::DetailsToggled => {
                if let Apply::Done(report) = &mut self.apply {
                    report.details = !report.details;
                }
            }
            Message::ApplyDismissed => self.apply = Apply::Idle,
            Message::RereadRequested => {
                self.apply = Apply::Idle;
                self.keymap = KeymapState::NotRead;
            }
            Message::ProfileSelected(profile) => self.begin_switch(profile),
            Message::SwitchFinished(wanted, result) => {
                self.switch = Switch::finished(wanted, result);
                self.keymap = KeymapState::NotRead;
            }
            Message::SwitchDismissed => {
                if !self.switch.is_running() {
                    self.switch = Switch::Idle;
                }
            }
            Message::TabSelected(tab) => self.picker.tab = tab,
            Message::SearchChanged(search) => self.picker.search = search,
            // Edits are frozen while a write or restore runs.
            _ => {}
        }
        None
    }

    /// Whether a write, restore or profile switch is running: edits are frozen until it ends.
    const fn busy(&self) -> bool {
        matches!(self.apply, Apply::Writing(_) | Apply::Restoring) || self.switch.is_running()
    }

    /// Starts switching the keyboard to `profile`, when there is a keyboard, a read keymap and
    /// nothing else is running. A switch is written at once and is not an unsaved change.
    fn begin_switch(&mut self, profile: u8) {
        let Some(shown) = self.keymap.profile() else {
            return;
        };
        if self.busy() || !self.connection.is_detected() || profile >= BASE_LAYERS {
            return;
        }
        if profile == shown {
            return;
        }
        self.switch = Switch::Switching(profile);
        self.job = Some(Job::Switch(profile));
    }

    /// Starts writing the pending key edits, when there is a keyboard, a read keymap and
    /// something to write.
    fn begin_write(&mut self) {
        let KeymapState::Loaded(keymap) = &self.keymap else {
            return;
        };
        if self.busy() || !self.connection.is_detected() {
            return;
        }
        let shown = keymap.profile();
        let edits: Vec<KeyEdit> = self
            .pending
            .key_edits()
            .iter()
            .filter(|edit| edit.target.profile == shown)
            .copied()
            .collect();
        let lighting = self.pending.lighting_edit();
        if edits.is_empty() && lighting.is_none() {
            if self.pending.total() > 0 {
                self.apply = Apply::NotWritten(NotWritten::Failed(format!(
                    "Your unsaved changes belong to another profile; switch back to it to apply them (the keyboard is on {}).",
                    switching::name(shown)
                )));
            }
            return;
        }
        self.apply = Apply::Writing(edits.len() + usize::from(lighting.is_some()));
        self.in_flight.clone_from(&edits);
        self.in_flight_lighting = lighting;
        self.job = Some(Job::Write(edits, lighting, keymap.clone()));
    }

    /// Keeps what a write did: verified edits leave the pending list, the rest stay.
    fn write_finished(&mut self, outcome: WriteOutcome) -> Option<window::Id> {
        let edits = std::mem::take(&mut self.in_flight);
        let lighting_edit = self.in_flight_lighting.take();
        match outcome {
            WriteOutcome::NotWritten(reason) => {
                self.apply = Apply::NotWritten(reason);
                None
            }
            WriteOutcome::Done {
                results,
                lighting,
                restore_point,
            } => {
                let lighting = lighting_edit.zip(lighting);
                let report = writing::Report::new(edits, results, lighting, restore_point);
                let settled: Vec<KeyTarget> = report.settled().map(|edit| edit.target).collect();
                self.pending.settle(&settled);
                if report
                    .lighting
                    .as_ref()
                    .is_some_and(|(_, result)| result.is_done())
                {
                    self.pending.settle_lighting();
                }
                let verified = report.verdict() == writing::Verdict::Verified;
                self.apply = Apply::Done(Box::new(report));
                self.keymap = KeymapState::NotRead;
                if verified && self.pending.total() == 0 {
                    return self.closing.take();
                }
                None
            }
        }
    }

    /// Starts putting the keys of the finished apply back.
    fn begin_restore(&mut self) {
        let Apply::Done(report) = &self.apply else {
            return;
        };
        if !report.confirming || !self.connection.is_detected() {
            return;
        }
        let changes = report.undo();
        let lighting = report.undo_lighting();
        self.in_flight.clone_from(&report.edits);
        self.in_flight_lighting = report.lighting.as_ref().map(|(edit, _)| *edit);
        self.apply = Apply::Restoring;
        self.job = Some(Job::Restore(changes, lighting));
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
            apply: &self.apply,
            apply_actions: apply_banner::Actions {
                retry: Message::ApplyAllRequested,
                restore: Message::RestoreAsked,
                confirm: Message::RestoreConfirmed,
                cancel: Message::RestoreCancelled,
                details: Message::DetailsToggled,
                dismiss: Message::ApplyDismissed,
                reread: Message::RereadRequested,
            },
            switch: &self.switch,
            switch_actions: switching::Actions {
                retry: Message::ProfileSelected,
                dismiss: Message::SwitchDismissed,
            },
            on_profile: Message::ProfileSelected,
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
        AccessSetup, App, Connection, Drawer, Job, KeyAction, KeymapState, Message, Mode, Section,
        SetupOutcome, Switch, SwitchOutcome, Tab,
    };
    use crate::theme::Appearance;
    use crate::writing::{Apply, LightingResult, NotWritten, Verdict, WriteOutcome};
    use iced::window;
    use yunzii_device::{ChangeResult, FirmwareFunction, KeyTarget, Mismatch, WriteLayer};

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

    fn app_on_profile_two() -> App {
        let replies = std::iter::once(crate::testdata::state_reply(0x85, 1))
            .chain(crate::testdata::captured_pages(0x89, 0))
            .chain(crate::testdata::captured_pages(0x90, 0))
            .chain([crate::testdata::lighting_reply()])
            .map(Ok);
        let keymap = crate::assignments::read_keymap(
            &mut yunzii_device::MockTransport::with_replies(replies),
        )
        .unwrap();
        App {
            connection: Connection::Detected,
            keymap: KeymapState::Loaded(Box::new(keymap)),
            ..App::default()
        }
    }

    #[test]
    fn an_edit_targets_the_profile_the_keyboard_is_using() {
        let mut app = app_on_profile_two();
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::KeyAssigned(KEY_A));
        assert_eq!(app.pending.key_edits()[0].target.profile, 1);
    }

    #[test]
    fn choosing_another_profile_starts_a_switch_and_freezes_edits() {
        let mut app = app_with_keymap();
        app.apply(Message::ProfileSelected(1));
        assert_eq!(app.switch, Switch::Switching(1));
        assert!(matches!(app.job, Some(Job::Switch(1))));
        assert!(app.busy());
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::KeyAssigned(KEY_A));
        assert_eq!(app.pending.total(), 0);
    }

    #[test]
    fn nothing_is_switched_to_the_shown_profile_a_missing_profile_or_without_a_keyboard() {
        let mut app = app_with_keymap();
        app.apply(Message::ProfileSelected(0));
        app.apply(Message::ProfileSelected(3));
        assert_eq!((&app.switch, app.job.is_none()), (&Switch::Idle, true));
        let mut app = App::default();
        app.apply(Message::ProfileSelected(1));
        assert_eq!((&app.switch, app.job.is_none()), (&Switch::Idle, true));
        let mut app = app_with_keymap();
        app.connection = Connection::NotFound;
        app.apply(Message::ProfileSelected(1));
        assert_eq!(app.switch, Switch::Idle);
    }

    #[test]
    fn a_second_switch_waits_for_the_first_and_rescan_is_ignored_meanwhile() {
        let mut app = app_with_keymap();
        app.apply(Message::ProfileSelected(1));
        app.job = None;
        app.apply(Message::ProfileSelected(2));
        assert_eq!(app.switch, Switch::Switching(1));
        assert!(app.job.is_none());
        app.apply(Message::RescanRequested);
        assert_eq!(app.switch, Switch::Switching(1));
        assert!(matches!(app.keymap, KeymapState::Loaded(_)));
    }

    #[test]
    fn a_finished_switch_reports_and_reads_the_keyboard_again_keeping_unsaved_edits() {
        let mut app = app_with_keymap();
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::KeyAssigned(KEY_A));
        app.apply(Message::ProfileSelected(1));
        app.apply(Message::SwitchFinished(1, Ok(SwitchOutcome::Verified)));
        assert_eq!(app.switch, Switch::Verified(1));
        assert_eq!(app.keymap, KeymapState::NotRead);
        assert_eq!(app.pending.total(), 1);
        assert!(!app.busy());
    }

    #[test]
    fn a_switch_that_did_not_take_or_failed_is_reported_and_can_be_dismissed() {
        let mut app = app_with_keymap();
        app.apply(Message::ProfileSelected(1));
        app.apply(Message::SwitchFinished(
            1,
            Ok(SwitchOutcome::DidNotTake { actual: 0 }),
        ));
        assert_eq!(
            app.switch,
            Switch::DidNotTake {
                wanted: 1,
                actual: 0
            }
        );
        app.apply(Message::SwitchDismissed);
        assert_eq!(app.switch, Switch::Idle);
        app.apply(Message::SwitchFinished(1, Err("gone".to_owned())));
        assert_eq!(app.switch, Switch::Failed("gone".to_owned()));
    }

    #[test]
    fn apply_all_only_writes_edits_of_the_profile_in_use() {
        let mut app = app_on_profile_two();
        app.pending.set_key(
            KeyTarget {
                layer: WriteLayer::Base,
                profile: 0,
                column: 1,
                row: 2,
            },
            KEY_A,
            KeyAction::Keyboard(0x14),
        );
        app.apply(Message::ApplyAllRequested);
        assert!(app.job.is_none());
        assert!(matches!(
            app.apply,
            Apply::NotWritten(NotWritten::Failed(_))
        ));
        assert_eq!(app.pending.total(), 1);
    }

    #[test]
    fn the_fn_layer_is_not_staged_unless_profile_one_is_active() {
        let mut app = app_on_profile_two();
        app.apply(Message::SectionSelected(Section::FnLayer));
        app.apply(Message::KeySelected("F1"));
        app.apply(Message::KeyAssigned(KEY_A));
        assert_eq!(app.pending.total(), 0);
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
    fn key_edits_stay_pending_until_written_and_discard_forgets_them() {
        let mut app = app_with_keymap();
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::KeyAssigned(KEY_A));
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

    fn staged_app() -> App {
        let mut app = app_with_keymap();
        app.apply(Message::KeySelected("Q"));
        app.apply(Message::KeyAssigned(KEY_A));
        app.apply(Message::KeySelected("W"));
        app.apply(Message::KeyAssigned(KEY_A));
        app
    }

    fn finished(app: &mut App, results: Vec<ChangeResult>) -> Option<window::Id> {
        app.job = None;
        app.apply(Message::WriteFinished(Box::new(WriteOutcome::Done {
            results,
            lighting: None,
            restore_point: "snapshot-1-0.txt".to_owned(),
        })))
    }

    #[test]
    fn apply_all_starts_one_write_of_the_pending_key_edits_and_freezes_them() {
        let mut app = staged_app();
        app.apply(Message::ApplyAllRequested);
        assert_eq!(app.apply, Apply::Writing(2));
        assert!(matches!(&app.job, Some(Job::Write(edits, _, _)) if edits.len() == 2));
        app.apply(Message::KeySelected("E"));
        app.apply(Message::KeyAssigned(KEY_A));
        app.apply(Message::DiscardRequested);
        assert_eq!(app.pending.total(), 2);
    }

    #[test]
    fn nothing_is_written_without_a_keyboard_a_read_keymap_or_edits() {
        let mut app = staged_app();
        app.connection = Connection::NotFound;
        app.apply(Message::ApplyAllRequested);
        assert_eq!(app.apply, Apply::Idle);
        let mut app = App::default();
        app.apply(Message::ApplyAllRequested);
        assert!(app.job.is_none());
        let mut app = app_with_keymap();
        app.apply(Message::ApplyAllRequested);
        assert!(app.job.is_none());
    }

    #[test]
    fn a_verified_apply_clears_the_edits_and_asks_for_a_fresh_read() {
        let mut app = staged_app();
        app.apply(Message::ApplyAllRequested);
        finished(&mut app, vec![ChangeResult::Verified; 2]);
        assert_eq!(app.pending.total(), 0);
        assert_eq!(app.keymap, KeymapState::NotRead);
        assert!(matches!(&app.apply, Apply::Done(report) if report.verdict() == Verdict::Verified));
    }

    #[test]
    fn a_key_that_did_not_take_stays_pending_with_the_ones_not_tried() {
        let mut app = staged_app();
        app.apply(Message::ApplyAllRequested);
        let mismatch = Mismatch {
            expected: [0, 0, 4, 0],
            actual: [0, 0, 0x14, 0],
            other_entries_changed: false,
        };
        finished(
            &mut app,
            vec![
                ChangeResult::DidNotTake(mismatch),
                ChangeResult::NotAttempted,
            ],
        );
        assert_eq!(app.pending.total(), 2);
        app.apply(Message::DetailsToggled);
        assert!(matches!(&app.apply, Apply::Done(report) if report.details));
    }

    #[test]
    fn nothing_written_leaves_every_edit_and_reread_clears_the_notice() {
        let mut app = staged_app();
        app.apply(Message::ApplyAllRequested);
        app.apply(Message::WriteFinished(Box::new(WriteOutcome::NotWritten(
            NotWritten::Stale,
        ))));
        assert_eq!(app.apply, Apply::NotWritten(NotWritten::Stale));
        assert_eq!(app.pending.total(), 2);
        app.apply(Message::RereadRequested);
        assert_eq!(app.apply, Apply::Idle);
        assert_eq!(app.keymap, KeymapState::NotRead);
    }

    #[test]
    fn restore_asks_first_then_puts_back_every_key_that_may_have_changed() {
        let mut app = staged_app();
        app.apply(Message::ApplyAllRequested);
        finished(&mut app, vec![ChangeResult::Verified; 2]);
        app.apply(Message::RestoreConfirmed);
        assert!(app.job.is_none(), "no restore without confirmation");
        app.apply(Message::RestoreAsked);
        app.apply(Message::RestoreCancelled);
        app.apply(Message::RestoreConfirmed);
        assert!(app.job.is_none());
        app.apply(Message::RestoreAsked);
        app.apply(Message::RestoreConfirmed);
        assert_eq!(app.apply, Apply::Restoring);
        assert!(matches!(&app.job, Some(Job::Restore(changes, _)) if changes.len() == 2));
        app.apply(Message::RestoreFinished(Ok(())));
        assert_eq!(app.apply, Apply::Restored(2));
        assert_eq!(app.keymap, KeymapState::NotRead);
    }

    #[test]
    fn a_failed_restore_is_reported_and_the_keyboard_is_read_again() {
        let mut app = staged_app();
        app.apply(Message::ApplyAllRequested);
        finished(&mut app, vec![ChangeResult::Verified; 2]);
        app.apply(Message::RestoreAsked);
        app.apply(Message::RestoreConfirmed);
        app.apply(Message::RestoreFinished(Err("unplugged".to_owned())));
        assert_eq!(app.apply, Apply::RestoreFailed("unplugged".to_owned()));
        assert_eq!(app.keymap, KeymapState::NotRead);
    }

    #[test]
    fn apply_and_close_closes_only_after_everything_was_written_and_checked() {
        let mut app = staged_app();
        let id = window::Id::unique();
        app.apply(Message::CloseRequested(id));
        assert_eq!(app.apply(Message::CloseApplyRequested), None);
        assert_eq!(app.apply, Apply::Writing(2));
        assert_eq!(app.apply(Message::CloseDiscardRequested), None);
        assert_eq!(app.pending.total(), 2);
        assert_eq!(
            finished(&mut app, vec![ChangeResult::Verified; 2]),
            Some(id)
        );

        let mut app = staged_app();
        app.apply(Message::CloseRequested(id));
        app.apply(Message::CloseApplyRequested);
        let failed = vec![ChangeResult::NotAttempted; 2];
        assert_eq!(finished(&mut app, failed), None);
        assert_eq!(app.closing, Some(id));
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

    fn app_with_lighting_edit() -> App {
        let mut app = app_with_keymap();
        let KeymapState::Loaded(keymap) = &app.keymap else {
            panic!("a keymap is loaded");
        };
        let read = keymap.lighting();
        app.pending
            .set_lighting(read.with_brightness(2).unwrap(), read);
        app
    }

    fn lighting_done(app: &mut App, result: LightingResult) {
        app.job = None;
        app.apply(Message::WriteFinished(Box::new(WriteOutcome::Done {
            results: Vec::new(),
            lighting: Some(result),
            restore_point: "snapshot-1-0.txt".to_owned(),
        })));
    }

    #[test]
    fn apply_all_writes_a_lighting_edit_on_its_own_and_freezes_it() {
        let mut app = app_with_lighting_edit();
        assert_eq!(
            app.pending.banner_text().as_deref(),
            Some("1 unsaved change in Lighting")
        );
        app.apply(Message::ApplyAllRequested);
        assert_eq!(app.apply, Apply::Writing(1));
        assert!(matches!(
            &app.job,
            Some(Job::Write(edits, Some(_), _)) if edits.is_empty()
        ));
        app.apply(Message::DiscardRequested);
        assert_eq!(app.pending.total(), 1);
    }

    #[test]
    fn keys_and_lighting_are_one_write() {
        let mut app = staged_app();
        let KeymapState::Loaded(keymap) = &app.keymap else {
            panic!("a keymap is loaded");
        };
        let read = keymap.lighting();
        app.pending
            .set_lighting(read.with_brightness(2).unwrap(), read);
        app.apply(Message::ApplyAllRequested);
        assert_eq!(app.apply, Apply::Writing(3));
        assert!(matches!(
            &app.job,
            Some(Job::Write(edits, Some(_), _)) if edits.len() == 2
        ));
    }

    #[test]
    fn a_verified_lighting_write_clears_the_edit() {
        let mut app = app_with_lighting_edit();
        app.apply(Message::ApplyAllRequested);
        lighting_done(&mut app, LightingResult::Verified);
        assert_eq!(app.pending.total(), 0);
        assert!(matches!(&app.apply, Apply::Done(report) if report.verdict() == Verdict::Verified));
    }

    #[test]
    fn lighting_that_did_not_take_stays_pending_and_can_be_restored() {
        let mut app = app_with_lighting_edit();
        app.apply(Message::ApplyAllRequested);
        lighting_done(&mut app, LightingResult::DidNotTake);
        assert_eq!(app.pending.total(), 1);
        app.apply(Message::RestoreAsked);
        app.apply(Message::RestoreConfirmed);
        assert_eq!(app.apply, Apply::Restoring);
        assert!(matches!(
            &app.job,
            Some(Job::Restore(changes, Some(_))) if changes.is_empty()
        ));
        app.apply(Message::RestoreFinished(Ok(())));
        assert_eq!(app.apply, Apply::Restored(1));
        assert_eq!(app.pending.total(), 0);
    }

    #[test]
    fn a_failed_lighting_restore_keeps_the_edit() {
        let mut app = app_with_lighting_edit();
        app.apply(Message::ApplyAllRequested);
        lighting_done(&mut app, LightingResult::Verified);
        app.pending.set_lighting(
            captured_lighting().with_brightness(1).unwrap(),
            captured_lighting(),
        );
        app.apply(Message::RestoreAsked);
        app.apply(Message::RestoreConfirmed);
        app.apply(Message::RestoreFinished(Err("no".to_owned())));
        assert_eq!(app.apply, Apply::RestoreFailed("no".to_owned()));
        assert_eq!(app.pending.total(), 1);
    }

    fn captured_lighting() -> yunzii_device::LightingState {
        crate::testdata::captured_keymap().lighting()
    }
}
