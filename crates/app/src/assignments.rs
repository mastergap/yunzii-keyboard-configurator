//! What each key does right now: the keymap read from the keyboard when it is connected
//! (ADR-0009). Reading only; nothing here writes to the device.

use yunzii_device::{
    HidApiTransport, KeyAction, KeyTable, KeymapError, TableId, Transport, enumerate_hid_devices,
    read_table, select_config_interface,
};

use crate::keyboard::Key;

/// The tables the Keys section shows: base layer 0 (Profile 1) and the Fn layer.
///
/// The active profile cannot be read yet (ADR-0008, `0x05`), so Profile 1 is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    base: KeyTable,
    fn_layer: KeyTable,
}

impl Keymap {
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

/// The raw meaning of an entry, until the name catalogue (ADR-0009) gives it a proper name.
pub fn describe(action: KeyAction) -> String {
    match action {
        KeyAction::Unassigned => "Nothing".to_owned(),
        KeyAction::Keyboard(usage) => format!("Keyboard usage {usage:#04x}"),
        KeyAction::Consumer(usage) => format!("Media usage {usage:#06x}"),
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
    use yunzii_device::{
        FirmwareFunction, KeyAction, KeymapError, MockTransport, Report, TransportError,
    };

    use super::{KeymapState, describe, read_keymap};

    const CAPTURE: &str = include_str!(
        "../../../docs/research/protocol/captures/2026-12-17-read-device-configuration.txt"
    );

    fn decode_hex(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    /// The recorded replies of the first read of each page of `command` / `layer`.
    fn captured_pages(command: u8, layer: u8) -> Vec<Report> {
        let mut pages: Vec<Option<Report>> = vec![None; 6];
        for line in CAPTURE.lines().filter(|l| !l.starts_with('#')) {
            let mut fields = line.split_whitespace().skip(1);
            let request = decode_hex(fields.next().unwrap());
            let mut reply = decode_hex(fields.next().unwrap_or(""));
            reply.resize(64, 0);
            if request[0] == command && request[1] == layer && usize::from(request[2]) < 6 {
                pages[usize::from(request[2])]
                    .get_or_insert_with(|| Report::from_slice(&reply).unwrap());
            }
        }
        pages.into_iter().map(Option::unwrap).collect()
    }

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
    fn every_entry_shape_has_a_readable_description() {
        assert_eq!(describe(KeyAction::Unassigned), "Nothing");
        assert_eq!(describe(KeyAction::Keyboard(0x29)), "Keyboard usage 0x29");
        assert_eq!(describe(KeyAction::Consumer(0xE9)), "Media usage 0x00e9");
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
