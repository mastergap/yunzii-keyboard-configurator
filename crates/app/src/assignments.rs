//! What each key does right now: the keymap read from the keyboard when it is connected
//! (ADR-0009). Reading only; nothing here writes to the device.

use yunzii_device::{
    HidApiTransport, KeyAction, KeyTable, KeymapError, TableId, Transport, WriteLayer,
    enumerate_hid_devices, read_table, select_config_interface,
};

use crate::catalogue::name_of;
use crate::keyboard::{Key, KeyKind};

/// The tables the Keys section shows: base layer 0 (Profile 1) and the Fn layer.
///
/// The active profile cannot be read yet (ADR-0008, `0x05`), so Profile 1 is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    base: KeyTable,
    fn_layer: KeyTable,
}

impl Keymap {
    /// The table as it was read: base layer 0 (Profile 1) or the Fn layer.
    pub fn table(&self, id: TableId) -> Option<&KeyTable> {
        match id {
            TableId::Base(0) => Some(&self.base),
            TableId::Fn => Some(&self.fn_layer),
            TableId::Base(_) => None,
        }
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
    /// The state after a read finished.
    pub fn from_result(result: Result<Box<Keymap>, String>) -> Self {
        match result {
            Ok(keymap) => Self::Loaded(keymap),
            Err(reason) => Self::Failed(reason),
        }
    }
}

/// Reads both tables over `transport`. Any failed or malformed page fails the whole read, so a
/// half-read keymap is never shown.
///
/// # Errors
///
/// The first [`KeymapError`] met.
pub fn read_keymap<T: Transport + ?Sized>(transport: &mut T) -> Result<Keymap, KeymapError> {
    Ok(Keymap {
        base: read_table(transport, TableId::Base(0))?,
        fn_layer: read_table(transport, TableId::Fn)?,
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

#[cfg(test)]
mod tests {
    use yunzii_device::{FirmwareFunction, KeyAction, KeymapError, MockTransport, TransportError};

    use super::{KeymapState, describe, read_keymap};
    use crate::testdata::captured_pages;

    fn captured_transport() -> MockTransport {
        MockTransport::with_replies(
            captured_pages(0x89, 0)
                .into_iter()
                .chain(captured_pages(0x90, 0))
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
        assert_eq!(transport.sent().len(), 12);
    }

    #[test]
    fn a_failed_page_fails_the_whole_read() {
        let mut replies: Vec<_> = captured_pages(0x89, 0).into_iter().map(Ok).collect();
        replies.truncate(3);
        replies.push(Err(TransportError::Disconnected));
        let mut transport = MockTransport::with_replies(replies);
        assert_eq!(
            read_keymap(&mut transport),
            Err(KeymapError::Transport(TransportError::Disconnected))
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
}
