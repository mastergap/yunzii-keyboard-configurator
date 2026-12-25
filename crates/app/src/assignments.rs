//! What each key does right now: the keymap read from the keyboard when it is connected
//! (ADR-0009). Reading only; nothing here writes to the device.

use std::fmt;

use yunzii_device::{
    Effect, HidApiTransport, KeyAction, KeyTable, KeymapError, LightingError, LightingState,
    ProfileError, TableId, Transport, WriteLayer, enumerate_hid_devices, read_active_profile,
    read_lighting, read_table, select_config_interface,
};

use crate::catalogue::name_of;
use crate::keyboard::{Key, KeyKind};

/// What the keyboard holds: the base layer of the profile it is using, the Fn layer (ADR-0010)
/// and the lighting state (ADR-0012).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    profile: u8,
    base: KeyTable,
    fn_layer: KeyTable,
    lighting: LightingState,
}

impl Keymap {
    /// The profile (`0..`) the keyboard was using when the keymap was read.
    pub const fn profile(&self) -> u8 {
        self.profile
    }

    /// The table as it was read: the base layer of [`Keymap::profile`], or the Fn layer.
    pub fn table(&self, id: TableId) -> Option<&KeyTable> {
        match id {
            TableId::Base(profile) if profile == self.profile => Some(&self.base),
            TableId::Fn => Some(&self.fn_layer),
            TableId::Base(_) => None,
        }
    }

    /// The lighting state as it was read, all seven bytes.
    pub const fn lighting(&self) -> LightingState {
        self.lighting
    }

    /// Whether the app may stage edits on `layer`. The Fn layer can only be read back, and so
    /// only be changed, on Profile 1 (ADR-0008).
    pub const fn can_edit(&self, layer: WriteLayer) -> bool {
        matches!(layer, WriteLayer::Base) || self.profile == 0
    }

    /// What `key` does on `layer`.
    pub fn action(&self, layer: WriteLayer, key: &Key) -> Option<KeyAction> {
        match layer {
            WriteLayer::Base => self.base_action(key),
            WriteLayer::Fn => self.fn_action(key),
        }
    }

    /// What `key` does on the base layer.
    pub fn base_action(&self, key: &Key) -> Option<KeyAction> {
        self.base
            .action(usize::from(key.column), usize::from(key.row))
    }

    /// What `key` does while Fn is held.
    pub fn fn_action(&self, key: &Key) -> Option<KeyAction> {
        self.fn_layer
            .action(usize::from(key.column), usize::from(key.row))
    }
}

/// Where the keymap read stands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum KeymapState {
    /// Not read yet (no keyboard, or not asked).
    #[default]
    NotRead,
    Reading,
    Loaded(Box<Keymap>),
    /// The read failed; the message says why.
    Failed(String),
}

impl KeymapState {
    /// The profile the loaded keymap belongs to.
    pub fn profile(&self) -> Option<u8> {
        match self {
            Self::Loaded(keymap) => Some(keymap.profile),
            _ => None,
        }
    }

    /// The state after a read finished.
    pub fn from_result(result: Result<Box<Keymap>, String>) -> Self {
        match result {
            Ok(keymap) => Self::Loaded(keymap),
            Err(reason) => Self::Failed(reason),
        }
    }
}

/// Why the keymap could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// The active profile could not be read.
    Profile(ProfileError),
    /// A table could not be read.
    Table(KeymapError),
    /// The lighting state could not be read.
    Lighting(LightingError),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Profile(error) => write!(f, "reading the active profile failed: {error}"),
            Self::Table(error) => error.fmt(f),
            Self::Lighting(error) => write!(f, "reading the lighting failed: {error}"),
        }
    }
}

impl From<KeymapError> for ReadError {
    fn from(error: KeymapError) -> Self {
        Self::Table(error)
    }
}

/// Reads the active profile, then its base table, the Fn table and the lighting state, over
/// `transport`. Any failed
/// or malformed reply fails the whole read, so a half-read keymap is never shown and Profile 1
/// is never assumed.
///
/// # Errors
///
/// The first [`ReadError`] met.
pub fn read_keymap<T: Transport + ?Sized>(transport: &mut T) -> Result<Keymap, ReadError> {
    let profile = read_active_profile(transport).map_err(ReadError::Profile)?;
    Ok(Keymap {
        profile,
        base: read_table(transport, TableId::Base(profile))?,
        fn_layer: read_table(transport, TableId::Fn)?,
        lighting: read_lighting(transport).map_err(ReadError::Lighting)?,
    })
}

/// Finds the keyboard, opens it and reads its keymap.
fn read_connected_keymap() -> Result<Box<Keymap>, String> {
    let devices = enumerate_hid_devices().map_err(|error| error.to_string())?;
    let info = select_config_interface(&devices).map_err(|error| error.to_string())?;
    let mut transport = HidApiTransport::open(info).map_err(|error| error.to_string())?;
    read_keymap(&mut transport)
        .map(Box::new)
        .map_err(|error| error.to_string())
}

/// [`read_connected_keymap`] on its own thread, so the window stays responsive.
pub async fn read_in_background() -> Result<Box<Keymap>, String> {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        // The receiver is only gone if the app is closing, and then nobody needs the keymap.
        let _ = sender.send(read_connected_keymap());
    });
    receiver
        .await
        .unwrap_or_else(|_| Err("the keymap reader stopped unexpectedly".to_owned()))
}

/// Whether the app must leave a key alone: built-in functions, entries it has no name for, and
/// the keys the firmware reserves on the base layer. An empty position can be assigned.
pub fn is_locked(key: &Key, layer: WriteLayer, read: KeyAction) -> bool {
    if read == KeyAction::Unassigned {
        return false;
    }
    let reserved = layer == WriteLayer::Base && key.kind != KeyKind::Normal;
    reserved || name_of(read).is_none()
}

fn named_or(action: KeyAction, raw: impl FnOnce() -> String) -> String {
    name_of(action).map_or_else(raw, str::to_owned)
}

/// The name of an entry from the catalogue, or its raw meaning when it has no name.
pub fn describe(action: KeyAction) -> String {
    match action {
        KeyAction::Unassigned => "Nothing".to_owned(),
        KeyAction::Keyboard(usage) => named_or(action, || format!("Keyboard usage {usage:#04x}")),
        KeyAction::Consumer(usage) => named_or(action, || format!("Media usage {usage:#06x}")),
        KeyAction::Function(function) => format!("Firmware function: {function:?}"),
        KeyAction::Special { kind, data } => {
            format!(
                "Firmware function {kind:02X} {:02X} {:02X} {:02X}",
                data[0], data[1], data[2]
            )
        }
        KeyAction::Unknown(raw) => format!(
            "Unrecognised entry {:02X} {:02X} {:02X} {:02X}",
            raw[0], raw[1], raw[2], raw[3]
        ),
    }
}

/// The fields that differ between two lighting states, as the Details table shows them: what
/// the keyboard had and what was written, for example `("brightness 4", "brightness 3")`.
pub fn describe_lighting_change(was: LightingState, now: LightingState) -> (String, String) {
    let mut before = Vec::new();
    let mut after = Vec::new();
    let mut note = |changed: bool, old: String, new: String| {
        if changed {
            before.push(old);
            after.push(new);
        }
    };
    let effect = |state: &LightingState| match state.effect() {
        Effect::Wave => "Wave".to_owned(),
        Effect::ColorSpring => "Color Spring".to_owned(),
        Effect::Other(byte) => format!("effect {byte:#04x}"),
    };
    note(was.effect() != now.effect(), effect(&was), effect(&now));
    note(
        was.speed() != now.speed(),
        format!("speed {}", was.speed()),
        format!("speed {}", now.speed()),
    );
    note(
        was.brightness() != now.brightness(),
        format!("brightness {}", was.brightness()),
        format!("brightness {}", now.brightness()),
    );
    let direction = |state: &LightingState| format!("{:?}", state.direction()).to_lowercase();
    note(
        was.direction() != now.direction(),
        direction(&was),
        direction(&now),
    );
    let hex = |[r, g, b]: [u8; 3]| format!("#{r:02X}{g:02X}{b:02X}");
    note(
        was.colour() != now.colour(),
        hex(was.colour()),
        hex(now.colour()),
    );
    (before.join(", "), after.join(", "))
}

#[cfg(test)]
mod tests {
    use yunzii_device::{
        FirmwareFunction, KeyAction, KeymapError, MockTransport, ProfileError, TableId,
        TransportError, WriteLayer,
    };

    use super::{KeymapState, ReadError, describe, read_keymap};
    use crate::testdata::{captured_pages, lighting_reply, state_reply};

    fn captured_transport() -> MockTransport {
        MockTransport::with_replies(
            std::iter::once(state_reply(0x85, 0))
                .chain(captured_pages(0x89, 0))
                .chain(captured_pages(0x90, 0))
                .chain([lighting_reply()])
                .map(Ok),
        )
    }

    fn key(id: &'static str) -> &'static crate::keyboard::Key {
        crate::keyboard::key(id).unwrap()
    }

    #[test]
    fn reads_both_tables_and_answers_per_drawn_key() {
        let mut transport = captured_transport();
        let keymap = read_keymap(&mut transport).unwrap();
        assert_eq!(
            keymap.base_action(key("Esc")),
            Some(KeyAction::Keyboard(0x29))
        );
        assert_eq!(
            keymap.base_action(key("Fn")),
            Some(KeyAction::Function(FirmwareFunction::Fn))
        );
        assert!(keymap.fn_action(key("Q")).is_some());
        assert_eq!(keymap.profile(), 0);
        assert_eq!(transport.sent().len(), 14);
    }

    #[test]
    fn the_base_table_read_is_the_one_of_the_active_profile() {
        let replies = std::iter::once(state_reply(0x85, 1))
            .chain(captured_pages(0x89, 1))
            .chain(captured_pages(0x90, 0))
            .chain([lighting_reply()])
            .map(Ok);
        let mut transport = MockTransport::with_replies(replies);
        let keymap = read_keymap(&mut transport).unwrap();
        assert_eq!(keymap.profile(), 1);
        assert!(keymap.table(TableId::Base(1)).is_some());
        assert!(keymap.table(TableId::Base(0)).is_none());
        assert_eq!(transport.sent()[1].as_bytes()[..3], [0x89, 1, 0]);
    }

    #[test]
    fn the_fn_layer_is_editable_on_profile_one_only() {
        let profile_one = crate::testdata::captured_keymap();
        assert!(profile_one.can_edit(WriteLayer::Fn));
        let replies = std::iter::once(state_reply(0x85, 1))
            .chain(captured_pages(0x89, 0))
            .chain(captured_pages(0x90, 0))
            .chain([lighting_reply()])
            .map(Ok);
        let profile_two = read_keymap(&mut MockTransport::with_replies(replies)).unwrap();
        assert!(profile_two.can_edit(WriteLayer::Base));
        assert!(!profile_two.can_edit(WriteLayer::Fn));
    }

    #[test]
    fn an_unreadable_active_profile_fails_the_read_before_any_table() {
        let mut transport = MockTransport::with_replies([state_reply(0x86, 0)].map(Ok));
        assert_eq!(
            read_keymap(&mut transport),
            Err(ReadError::Profile(ProfileError::UnexpectedReply))
        );
        assert_eq!(transport.sent().len(), 1);
    }

    #[test]
    fn a_failed_page_fails_the_whole_read() {
        let mut replies: Vec<_> = std::iter::once(state_reply(0x85, 0))
            .chain(captured_pages(0x89, 0))
            .map(Ok)
            .collect();
        replies.truncate(4);
        replies.push(Err(TransportError::Disconnected));
        let mut transport = MockTransport::with_replies(replies);
        assert_eq!(
            read_keymap(&mut transport),
            Err(ReadError::Table(KeymapError::Transport(
                TransportError::Disconnected
            )))
        );
    }

    #[test]
    fn the_state_follows_the_result_of_a_read() {
        assert_eq!(KeymapState::default(), KeymapState::NotRead);
        let failed = KeymapState::from_result(Err("no".to_owned()));
        assert_eq!(failed, KeymapState::Failed("no".to_owned()));
        let mut transport = captured_transport();
        let keymap = read_keymap(&mut transport).unwrap();
        assert!(matches!(
            KeymapState::from_result(Ok(Box::new(keymap))),
            KeymapState::Loaded(_)
        ));
    }

    #[test]
    fn built_in_functions_unknown_entries_and_reserved_keys_are_locked() {
        use super::is_locked;
        use yunzii_device::WriteLayer::{Base, Fn};
        let q = key("Q");
        assert!(!is_locked(q, Base, KeyAction::Keyboard(0x14)));
        assert!(!is_locked(q, Fn, KeyAction::Unassigned));
        assert!(!is_locked(q, Fn, KeyAction::Consumer(0xE9)));
        assert!(is_locked(q, Fn, KeyAction::Function(FirmwareFunction::Fn)));
        assert!(is_locked(q, Base, KeyAction::Keyboard(0xF0)));
        assert!(is_locked(q, Base, KeyAction::Unknown([1, 2, 3, 4])));
        assert!(is_locked(key("Space"), Base, KeyAction::Keyboard(0x2C)));
        assert!(is_locked(key("Knob"), Base, KeyAction::Keyboard(0x14)));
        assert!(!is_locked(key("Space"), Fn, KeyAction::Keyboard(0x2C)));
    }

    #[test]
    fn a_single_key_written_by_the_combo_screen_is_not_locked() {
        use super::is_locked;
        use yunzii_device::WriteLayer::Fn;
        let read = KeyAction::decode([0, 0x46, 0, 0]);
        assert_eq!(describe(read), "PrtSc");
        assert!(!is_locked(key("P"), Fn, read));
    }

    #[test]
    fn every_entry_shape_has_a_readable_description() {
        assert_eq!(describe(KeyAction::Unassigned), "Nothing");
        assert_eq!(describe(KeyAction::Keyboard(0x29)), "Esc");
        assert_eq!(describe(KeyAction::Consumer(0xE9)), "Volume up");
        assert_eq!(describe(KeyAction::Keyboard(0xF0)), "Keyboard usage 0xf0");
        assert_eq!(describe(KeyAction::Consumer(0x1234)), "Media usage 0x1234");
        assert_eq!(
            describe(KeyAction::Function(FirmwareFunction::Fn)),
            "Firmware function: Fn"
        );
        assert_eq!(
            describe(KeyAction::Special {
                kind: 0x0A,
                data: [0x18, 0, 0]
            }),
            "Firmware function 0A 18 00 00"
        );
        assert_eq!(
            describe(KeyAction::Unknown([1, 2, 3, 4])),
            "Unrecognised entry 01 02 03 04"
        );
    }

    #[test]
    fn the_lighting_state_is_read_after_the_tables_with_every_byte() {
        let mut transport = captured_transport();
        let keymap = read_keymap(&mut transport).unwrap();
        let lighting = keymap.lighting();
        assert_eq!(lighting.brightness(), 4);
        assert_eq!(lighting.colour(), [0xB0, 0x56, 0x03]);
        assert_eq!(transport.sent()[13].as_bytes()[0], 0x87);
    }

    #[test]
    fn a_lighting_read_that_fails_fails_the_whole_read() {
        let mut replies: Vec<_> = std::iter::once(state_reply(0x85, 0))
            .chain(captured_pages(0x89, 0))
            .chain(captured_pages(0x90, 0))
            .map(Ok)
            .collect();
        replies.push(Err(TransportError::Disconnected));
        let result = read_keymap(&mut MockTransport::with_replies(replies));
        assert!(matches!(result, Err(ReadError::Lighting(_))));
    }

    #[test]
    fn a_lighting_change_is_described_by_the_fields_that_differ() {
        use super::describe_lighting_change;
        use yunzii_device::Effect;
        let read = crate::testdata::captured_keymap().lighting();
        let dimmer = read.with_brightness(2).unwrap();
        assert_eq!(
            describe_lighting_change(read, dimmer),
            ("brightness 4".to_owned(), "brightness 2".to_owned())
        );
        let other = read
            .with_effect(Effect::Wave)
            .unwrap()
            .with_colour([1, 2, 3]);
        assert_eq!(
            describe_lighting_change(read, other),
            (
                "Color Spring, #B05603".to_owned(),
                "Wave, #010203".to_owned()
            )
        );
    }
}
