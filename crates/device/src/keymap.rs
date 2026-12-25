//! Keymap tables: the base layers (command `0x89`) and the Fn layer (command `0x90`).
//!
//! Layout and meaning are documented in `docs/research/protocol/keymap-tables.md`, with the
//! capture that backs them. This module only reads and decodes; nothing here writes to the
//! keyboard. Entries that are not understood are kept as [`KeyAction::Unknown`] with their raw
//! bytes, never dropped or guessed.

use std::fmt;

use crate::protocol::build_request;
use crate::report::{FEATURE_REPORT_LEN, Report};
use crate::transport::{Transport, TransportError};

/// Matrix columns of a table.
pub const COLUMNS: usize = 16;
/// Matrix rows of a table.
pub const ROWS: usize = 6;
/// Number of base-layer tables the keyboard holds (`0x89` layer index `0..3`).
pub const BASE_LAYERS: u8 = 3;

const COMMAND_BASE: u8 = 0x89;
const COMMAND_FN: u8 = 0x90;
/// Bytes in one table entry.
pub const ENTRY_LEN: usize = 4;
const ENTRIES: usize = COLUMNS * ROWS;
/// Pages that carry entries: 96 entries of 4 bytes at 16 entries per 64-byte page. The vendor app
/// also reads two more pages; they were all zero in the capture and are not requested here.
const PAGE_COUNT: u8 = 6;
const PAGES: usize = PAGE_COUNT as usize;
const _: () = assert!(PAGES * FEATURE_REPORT_LEN == ENTRIES * ENTRY_LEN);
/// Size of a whole table in bytes: all of its entries, in matrix order.
pub const TABLE_BYTES: usize = ENTRIES * ENTRY_LEN;

const KIND_KEYBOARD: u8 = 0x00;
const KIND_CONSUMER: u8 = 0x03;
const SPECIAL_KINDS: [u8; 3] = [0x0A, 0x0D, 0x0E];

/// Which table to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableId {
    /// A base layer, `0..`[`BASE_LAYERS`].
    Base(u8),
    /// The Fn layer.
    Fn,
}

/// A function the keyboard itself performs, named as the vendor app names it. Decoded from the
/// vendor app's tooltips (see `docs/research/protocol/keymap-tables.md`); only reading is
/// supported, and [`FirmwareFunction::Reset`] must never be sent (ADR-0004).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirmwareFunction {
    /// The Fn key itself.
    Fn,
    /// "Reset" (Fn + Esc in the vendor app's default Fn layer). A reset function.
    Reset,
    /// "Win lock".
    WinLock,
    /// "Switch to Windows".
    SwitchToWindows,
    /// "Switch to macOS".
    SwitchToMacos,
    /// "Check battery".
    CheckBattery,
    /// "`KEYCODE_Powersave`" (power save).
    PowerSave,
    /// "LEDMODELOOP": next lighting effect.
    LightingModeLoop,
    /// "LEDBRIINC".
    BrightnessUp,
    /// "LEDBRIDEC".
    BrightnessDown,
    /// "Speed -".
    SpeedDown,
    /// "Speed +".
    SpeedUp,
    /// "Effect mode".
    EffectMode,
    /// "Color".
    Color,
    /// "Bluetooth 1" to "Bluetooth 3" (slot `1..=3`).
    Bluetooth(u8),
    /// "2.4G".
    Wireless24G,
}

impl FirmwareFunction {
    /// Decodes the three bytes after the kind byte; `None` for anything not seen and named.
    #[must_use]
    pub const fn decode(kind: u8, data: [u8; 3]) -> Option<Self> {
        Some(match (kind, data) {
            (0x0A, [0x01, 0, 0]) => Self::Fn,
            (0x0A, [0x02, 0, 0]) => Self::Reset,
            (0x0A, [0x03, 0, 0]) => Self::WinLock,
            (0x0A, [0x05, 0, 0]) => Self::SwitchToWindows,
            (0x0A, [0x05, 1, 0]) => Self::SwitchToMacos,
            (0x0A, [0x08, 0, 0]) => Self::CheckBattery,
            (0x0A, [0x0C, 0, 0]) => Self::PowerSave,
            (0x0D, [0x01, 0, 0]) => Self::LightingModeLoop,
            (0x0D, [0x02, 1, 0]) => Self::BrightnessUp,
            (0x0D, [0x02, 2, 0]) => Self::BrightnessDown,
            (0x0D, [0x03, 1, 0]) => Self::SpeedDown,
            (0x0D, [0x03, 2, 0]) => Self::SpeedUp,
            (0x0D, [0x05, 0, 0]) => Self::EffectMode,
            (0x0D, [0x05, 1, 0]) => Self::Color,
            (0x0E, [0, slot @ 0..=2, 0]) => Self::Bluetooth(slot + 1),
            (0x0E, [0, 5, 0]) => Self::Wireless24G,
            _ => return None,
        })
    }
}

impl FirmwareFunction {
    /// The kind byte and the three data bytes of this function; the inverse of [`Self::decode`].
    /// `None` for a Bluetooth slot outside `1..=3`, which the keyboard does not have.
    #[must_use]
    pub const fn encode(self) -> Option<(u8, [u8; 3])> {
        Some(match self {
            Self::Fn => (0x0A, [0x01, 0, 0]),
            Self::Reset => (0x0A, [0x02, 0, 0]),
            Self::WinLock => (0x0A, [0x03, 0, 0]),
            Self::SwitchToWindows => (0x0A, [0x05, 0, 0]),
            Self::SwitchToMacos => (0x0A, [0x05, 1, 0]),
            Self::CheckBattery => (0x0A, [0x08, 0, 0]),
            Self::PowerSave => (0x0A, [0x0C, 0, 0]),
            Self::LightingModeLoop => (0x0D, [0x01, 0, 0]),
            Self::BrightnessUp => (0x0D, [0x02, 1, 0]),
            Self::BrightnessDown => (0x0D, [0x02, 2, 0]),
            Self::SpeedDown => (0x0D, [0x03, 1, 0]),
            Self::SpeedUp => (0x0D, [0x03, 2, 0]),
            Self::EffectMode => (0x0D, [0x05, 0, 0]),
            Self::Color => (0x0D, [0x05, 1, 0]),
            Self::Bluetooth(slot @ 1..=3) => (0x0E, [0, slot - 1, 0]),
            Self::Bluetooth(_) => return None,
            Self::Wireless24G => (0x0E, [0, 5, 0]),
        })
    }
}

/// What one matrix position does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    /// Nothing is assigned (also the empty matrix positions).
    Unassigned,
    /// A USB HID keyboard-page usage (for example `0x29` Esc, `0xE0` Left Ctrl).
    Keyboard(u8),
    /// A USB HID consumer-page usage (for example `0xE9` volume up).
    Consumer(u16),
    /// A firmware function the vendor app names (see [`FirmwareFunction`]).
    Function(FirmwareFunction),
    /// A firmware function entry (`kind` `0x0A`, `0x0D` or `0x0E`) whose meaning is not known, for
    /// example the knob press (`0A 18`).
    Special {
        /// Function family: `0x0A`, `0x0D` or `0x0E`.
        kind: u8,
        /// The three bytes after the kind, not decoded.
        data: [u8; 3],
    },
    /// An entry shape not seen in any capture, kept verbatim.
    Unknown([u8; ENTRY_LEN]),
}

impl KeyAction {
    /// Decodes one 4-byte entry.
    #[must_use]
    pub fn decode(raw: [u8; ENTRY_LEN]) -> Self {
        match raw {
            [0, 0, 0, 0] => Self::Unassigned,
            // The keyboard's own shape, and the one the vendor app's combo screen writes for a
            // single key (`write-commands.md`): both mean the same key.
            [KIND_KEYBOARD, 0, usage, 0] | [KIND_KEYBOARD, usage, 0, 0] => Self::Keyboard(usage),
            [KIND_CONSUMER, 0, low, high] => Self::Consumer(u16::from_le_bytes([low, high])),
            [kind, a, b, c] if SPECIAL_KINDS.contains(&kind) => {
                match FirmwareFunction::decode(kind, [a, b, c]) {
                    Some(function) => Self::Function(function),
                    None => Self::Special {
                        kind,
                        data: [a, b, c],
                    },
                }
            }
            other => Self::Unknown(other),
        }
    }
}

impl KeyAction {
    /// The 4-byte table entry for this action; the inverse of [`Self::decode`].
    ///
    /// `None` for what cannot be written faithfully: entries whose meaning is not known
    /// ([`Self::Special`], [`Self::Unknown`]), the keyboard usage `0` (it would read back as
    /// [`Self::Unassigned`]) and a Bluetooth slot the keyboard does not have.
    #[must_use]
    pub const fn encode(self) -> Option<[u8; ENTRY_LEN]> {
        match self {
            Self::Unassigned => Some([0; ENTRY_LEN]),
            Self::Keyboard(0) | Self::Special { .. } | Self::Unknown(_) => None,
            Self::Keyboard(usage) => Some([KIND_KEYBOARD, 0, usage, 0]),
            Self::Consumer(usage) => {
                let [low, high] = usage.to_le_bytes();
                Some([KIND_CONSUMER, 0, low, high])
            }
            Self::Function(function) => match function.encode() {
                Some((kind, [a, b, c])) => Some([kind, a, b, c]),
                None => None,
            },
        }
    }
}

/// Why reading a table failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeymapError {
    /// The base-layer index is not `0..`[`BASE_LAYERS`].
    InvalidLayer(u8),
    /// The wrong number of pages was supplied.
    PageCount {
        /// How many pages a table has.
        expected: usize,
        /// How many were supplied.
        actual: usize,
    },
    /// The transport failed.
    Transport(TransportError),
}

impl fmt::Display for KeymapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLayer(layer) => write!(
                f,
                "layer {layer} does not exist (the keyboard has {BASE_LAYERS})"
            ),
            Self::PageCount { expected, actual } => {
                write!(f, "expected {expected} pages, got {actual}")
            }
            Self::Transport(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for KeymapError {}

impl From<TransportError> for KeymapError {
    fn from(error: TransportError) -> Self {
        Self::Transport(error)
    }
}

/// One table: [`COLUMNS`] × [`ROWS`] raw entries, as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyTable {
    entries: [[u8; ENTRY_LEN]; ENTRIES],
}

impl KeyTable {
    /// The whole table as bytes: every entry in storage order (column by column).
    #[must_use]
    pub fn to_bytes(&self) -> [u8; TABLE_BYTES] {
        let mut bytes = [0u8; TABLE_BYTES];
        let (chunks, _) = bytes.as_chunks_mut::<ENTRY_LEN>();
        for (chunk, entry) in chunks.iter_mut().zip(&self.entries) {
            *chunk = *entry;
        }
        bytes
    }

    /// Builds a table from [`Self::to_bytes`] output; `None` unless there are exactly
    /// [`TABLE_BYTES`] bytes.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != TABLE_BYTES {
            return None;
        }
        let mut entries = [[0u8; ENTRY_LEN]; ENTRIES];
        let (chunks, _) = bytes.as_chunks::<ENTRY_LEN>();
        entries.copy_from_slice(chunks);
        Some(Self { entries })
    }

    /// Builds a table from its pages, in page order.
    ///
    /// # Errors
    ///
    /// [`KeymapError::PageCount`] unless exactly the right number of pages is supplied.
    pub fn from_pages(pages: &[Report]) -> Result<Self, KeymapError> {
        if pages.len() != PAGES {
            return Err(KeymapError::PageCount {
                expected: PAGES,
                actual: pages.len(),
            });
        }
        let mut entries = [[0; ENTRY_LEN]; ENTRIES];
        let bytes = pages
            .iter()
            .flat_map(|page| page.as_bytes().iter().copied());
        for (entry, chunk) in entries
            .iter_mut()
            .zip(bytes.collect::<Vec<_>>().chunks(ENTRY_LEN))
        {
            entry.copy_from_slice(chunk);
        }
        Ok(Self { entries })
    }

    /// The raw entry at a matrix position, or `None` outside the matrix.
    ///
    /// Entries are stored column by column: position `(column, row)` is entry
    /// `column * ROWS + row`.
    #[must_use]
    pub fn raw(&self, column: usize, row: usize) -> Option<[u8; ENTRY_LEN]> {
        if column >= COLUMNS || row >= ROWS {
            return None;
        }
        self.entries.get(column * ROWS + row).copied()
    }

    /// A copy with the entry at `(column, row)` replaced, or `None` outside the matrix.
    #[must_use]
    pub fn with_raw(&self, column: usize, row: usize, raw: [u8; ENTRY_LEN]) -> Option<Self> {
        if column >= COLUMNS || row >= ROWS {
            return None;
        }
        let mut copy = self.clone();
        *copy.entries.get_mut(column * ROWS + row)? = raw;
        Some(copy)
    }

    /// The decoded action at a matrix position, or `None` outside the matrix.
    #[must_use]
    pub fn action(&self, column: usize, row: usize) -> Option<KeyAction> {
        self.raw(column, row).map(KeyAction::decode)
    }
}

/// Reads one table: sends one request per page and reads one reply each. Read-only.
///
/// The vendor app brackets its reads with `0x85` and `0x86`; whether that is needed is not
/// established, so the caller decides.
///
/// # Errors
///
/// [`KeymapError::InvalidLayer`] (nothing is sent) or [`KeymapError::Transport`].
pub fn read_table<T: Transport + ?Sized>(
    transport: &mut T,
    table: TableId,
) -> Result<KeyTable, KeymapError> {
    let (command, layer) = match table {
        TableId::Base(layer) if layer < BASE_LAYERS => (COMMAND_BASE, layer),
        TableId::Base(layer) => return Err(KeymapError::InvalidLayer(layer)),
        TableId::Fn => (COMMAND_FN, 0),
    };
    let mut pages = Vec::with_capacity(PAGES);
    for page in 0..PAGE_COUNT {
        transport.send_feature_report(&build_request(command, layer, page))?;
        pages.push(transport.get_feature_report()?);
    }
    KeyTable::from_pages(&pages)
}

#[cfg(test)]
mod tests {
    use super::{
        BASE_LAYERS, COLUMNS, FirmwareFunction, KeyAction, KeyTable, KeymapError, PAGES, ROWS,
        TableId, read_table,
    };
    use crate::protocol::build_request;
    use crate::report::Report;
    use crate::transport::{MockTransport, TransportError};

    const CAPTURE: &str = include_str!(
        "../../../docs/research/protocol/captures/2026-12-17-read-device-configuration.txt"
    );

    fn decode_hex(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    /// The recorded replies of the first read of `command` for `layer`, pages `0..PAGES`.
    fn captured_pages(command: u8, layer: u8) -> Vec<Report> {
        let mut pages: Vec<Option<Report>> = vec![None; PAGES];
        for line in CAPTURE.lines().filter(|l| !l.starts_with('#')) {
            let mut fields = line.split_whitespace().skip(1);
            let request = decode_hex(fields.next().unwrap());
            let mut reply = decode_hex(fields.next().unwrap_or(""));
            reply.resize(64, 0);
            let page = usize::from(request[2]);
            if request[0] == command && request[1] == layer && page < PAGES {
                pages[page].get_or_insert_with(|| Report::from_slice(&reply).unwrap());
            }
        }
        pages.into_iter().map(Option::unwrap).collect()
    }

    fn replies(command: u8, layer: u8) -> MockTransport {
        MockTransport::with_replies(captured_pages(command, layer).into_iter().map(Ok))
    }

    #[test]
    fn decodes_the_entry_shapes_seen_in_the_capture() {
        assert_eq!(KeyAction::decode([0, 0, 0, 0]), KeyAction::Unassigned);
        assert_eq!(
            KeyAction::decode([0, 0, 0x29, 0]),
            KeyAction::Keyboard(0x29)
        );
        assert_eq!(
            KeyAction::decode([3, 0, 0x94, 0x01]),
            KeyAction::Consumer(0x0194)
        );
        assert_eq!(
            KeyAction::decode([0x0A, 1, 0, 0]),
            KeyAction::Function(FirmwareFunction::Fn)
        );
        assert_eq!(
            KeyAction::decode([0x0A, 0x18, 0, 0]),
            KeyAction::Special {
                kind: 0x0A,
                data: [0x18, 0, 0]
            }
        );
    }

    #[test]
    fn decodes_every_firmware_function_the_vendor_app_names() {
        use FirmwareFunction as F;
        for (raw, function) in [
            ([0x0A, 1, 0, 0], F::Fn),
            ([0x0A, 2, 0, 0], F::Reset),
            ([0x0A, 3, 0, 0], F::WinLock),
            ([0x0A, 5, 0, 0], F::SwitchToWindows),
            ([0x0A, 5, 1, 0], F::SwitchToMacos),
            ([0x0A, 8, 0, 0], F::CheckBattery),
            ([0x0A, 0x0C, 0, 0], F::PowerSave),
            ([0x0D, 1, 0, 0], F::LightingModeLoop),
            ([0x0D, 2, 1, 0], F::BrightnessUp),
            ([0x0D, 2, 2, 0], F::BrightnessDown),
            ([0x0D, 3, 1, 0], F::SpeedDown),
            ([0x0D, 3, 2, 0], F::SpeedUp),
            ([0x0D, 5, 0, 0], F::EffectMode),
            ([0x0D, 5, 1, 0], F::Color),
            ([0x0E, 0, 0, 0], F::Bluetooth(1)),
            ([0x0E, 0, 1, 0], F::Bluetooth(2)),
            ([0x0E, 0, 2, 0], F::Bluetooth(3)),
            ([0x0E, 0, 5, 0], F::Wireless24G),
        ] {
            assert_eq!(
                KeyAction::decode(raw),
                KeyAction::Function(function),
                "{raw:02x?}"
            );
        }
    }

    #[test]
    fn firmware_entries_with_unseen_values_stay_special() {
        for raw in [
            [0x0A, 4, 0, 0],
            [0x0A, 5, 2, 0],
            [0x0A, 1, 0, 1],
            [0x0D, 2, 3, 0],
            [0x0E, 0, 3, 0],
            [0x0E, 1, 0, 0],
        ] {
            assert_eq!(
                KeyAction::decode(raw),
                KeyAction::Special {
                    kind: raw[0],
                    data: [raw[1], raw[2], raw[3]]
                },
                "{raw:02x?}"
            );
        }
    }

    #[test]
    fn keeps_unrecognised_entries_verbatim() {
        for raw in [
            [0, 1, 0x29, 0],
            [0, 0, 0x29, 1],
            [0, 0xE0, 0x06, 0],
            [3, 1, 0, 0],
            [7, 0, 0, 0],
        ] {
            assert_eq!(KeyAction::decode(raw), KeyAction::Unknown(raw));
        }
    }

    #[test]
    fn a_single_key_written_by_the_combo_screen_reads_as_that_key() {
        // Fn + P as the vendor app's combo screen wrote it: PrtSc in the first slot.
        assert_eq!(
            KeyAction::decode([0, 0x46, 0, 0]),
            KeyAction::Keyboard(0x46)
        );
        assert_eq!(
            KeyAction::decode([0, 0, 0x46, 0]),
            KeyAction::Keyboard(0x46)
        );
        // Writing always uses the keyboard's own shape.
        assert_eq!(KeyAction::Keyboard(0x46).encode(), Some([0, 0, 0x46, 0]));
    }

    #[test]
    fn reads_the_base_layer_requests_in_page_order() {
        let mut transport = replies(0x89, 0);
        read_table(&mut transport, TableId::Base(0)).unwrap();
        let expected: Vec<Report> = (0..6).map(|page| build_request(0x89, 0, page)).collect();
        assert_eq!(transport.sent(), expected);
    }

    #[test]
    fn base_layer_zero_matches_the_physical_keys() {
        let table = read_table(&mut replies(0x89, 0), TableId::Base(0)).unwrap();
        let at = |column, row| table.action(column, row).unwrap();
        assert_eq!(at(0, 0), KeyAction::Keyboard(0x29), "Esc");
        assert_eq!(at(1, 0), KeyAction::Keyboard(0x3A), "F1");
        assert_eq!(at(0, 1), KeyAction::Keyboard(0x35), "grave");
        assert_eq!(at(2, 2), KeyAction::Keyboard(0x1A), "W");
        assert_eq!(at(0, 4), KeyAction::Keyboard(0xE1), "left shift");
        assert_eq!(at(6, 5), KeyAction::Keyboard(0x2C), "space");
        assert_eq!(at(13, 3), KeyAction::Keyboard(0x28), "enter");
        assert_eq!(at(13, 5), KeyAction::Keyboard(0x51), "arrow down");
        assert_eq!(at(4, 5), KeyAction::Consumer(0xE9), "volume up");
        assert_eq!(at(5, 5), KeyAction::Consumer(0xEA), "volume down");
        assert_eq!(at(10, 5), KeyAction::Function(FirmwareFunction::Fn), "Fn");
        assert_eq!(
            at(14, 0),
            KeyAction::Special {
                kind: 0x0A,
                data: [0x18, 0, 0]
            },
            "knob press, not decoded"
        );
        assert_eq!(at(15, 0), KeyAction::Unassigned);
    }

    #[test]
    fn the_fn_layer_maps_f1_to_f12_to_media_and_launcher_keys() {
        let table = read_table(&mut replies(0x90, 0), TableId::Fn).unwrap();
        let consumer: Vec<_> = (1..=12)
            .map(|column| match table.action(column, 0).unwrap() {
                KeyAction::Consumer(usage) => usage,
                other => panic!("column {column}: {other:?}"),
            })
            .collect();
        assert_eq!(
            consumer,
            [
                0x0194, 0x0223, 0x0192, 0x0183, 0x00B6, 0x00B5, 0x00CD, 0x00B7, 0x00E2, 0x00EA,
                0x00E9, 0x018A
            ]
        );
    }

    #[test]
    fn the_fn_layer_functions_sit_on_the_keys_the_app_labels() {
        use FirmwareFunction as F;
        let table = read_table(&mut replies(0x90, 0), TableId::Fn).unwrap();
        let at = |column, row| table.action(column, row).unwrap();
        for (column, row, function, key) in [
            (0, 0, F::Reset, "Esc"),
            (1, 1, F::Bluetooth(1), "1"),
            (2, 1, F::Bluetooth(2), "2"),
            (3, 1, F::Bluetooth(3), "3"),
            (4, 1, F::Wireless24G, "4"),
            (9, 1, F::SwitchToWindows, "9"),
            (10, 1, F::SwitchToMacos, "0"),
            (1, 3, F::SwitchToWindows, "A"),
            (2, 3, F::SwitchToMacos, "S"),
            (2, 5, F::WinLock, "Win"),
            (11, 5, F::CheckBattery, "right Ctrl"),
            (13, 1, F::PowerSave, "Backspace"),
            (14, 1, F::LightingModeLoop, "Ins"),
            (14, 2, F::Color, "End"),
            (14, 3, F::EffectMode, "PgUp"),
            (13, 4, F::BrightnessUp, "up"),
            (13, 5, F::BrightnessDown, "down"),
            (12, 5, F::SpeedDown, "left"),
            (14, 5, F::SpeedUp, "right"),
        ] {
            assert_eq!(at(column, row), KeyAction::Function(function), "{key}");
        }
    }

    #[test]
    fn every_captured_entry_is_understood() {
        let tables = [
            read_table(&mut replies(0x89, 0), TableId::Base(0)),
            read_table(&mut replies(0x89, 1), TableId::Base(1)),
            read_table(&mut replies(0x89, 2), TableId::Base(2)),
            read_table(&mut replies(0x90, 0), TableId::Fn),
        ];
        for table in tables {
            let table = table.unwrap();
            for column in 0..COLUMNS {
                for row in 0..ROWS {
                    let action = table.action(column, row).unwrap();
                    assert!(
                        !matches!(action, KeyAction::Unknown(_)),
                        "({column}, {row}): {action:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn positions_outside_the_matrix_have_no_entry() {
        let table = read_table(&mut replies(0x89, 0), TableId::Base(0)).unwrap();
        assert_eq!(table.raw(COLUMNS, 0), None);
        assert_eq!(table.raw(0, ROWS), None);
        assert_eq!(table.action(usize::MAX, usize::MAX), None);
    }

    #[test]
    fn a_layer_that_does_not_exist_is_refused_before_anything_is_sent() {
        let mut transport = MockTransport::default();
        let result = read_table(&mut transport, TableId::Base(BASE_LAYERS));
        assert_eq!(result, Err(KeymapError::InvalidLayer(BASE_LAYERS)));
        assert_eq!(transport.sent().len(), 0);
    }

    #[test]
    fn a_transport_failure_is_reported_and_stops_the_read() {
        let mut replies: Vec<_> = captured_pages(0x89, 0).into_iter().map(Ok).collect();
        replies.truncate(2);
        replies.push(Err(TransportError::Disconnected));
        let mut transport = MockTransport::with_replies(replies);
        let result = read_table(&mut transport, TableId::Base(0));
        assert_eq!(
            result,
            Err(KeymapError::Transport(TransportError::Disconnected))
        );
        assert_eq!(transport.sent().len(), 3);
    }

    #[test]
    fn a_wrong_number_of_pages_is_refused() {
        let pages = captured_pages(0x89, 0);
        assert_eq!(
            KeyTable::from_pages(&pages[..5]),
            Err(KeymapError::PageCount {
                expected: 6,
                actual: 5
            })
        );
    }

    /// Hardware test: reads the base layers and the Fn layer inside the vendor app's `0x85` /
    /// `0x86` bracket and compares them with the capture. Read-only. Fails if the keyboard's
    /// keymap was changed since the capture. Run with `cargo test -- --ignored`.
    #[test]
    #[ignore = "hardware test: requires a connected Yunzii B75 Pro"]
    fn reads_the_keymap_from_the_keyboard() {
        use crate::{HidApiTransport, Transport, enumerate_hid_devices, select_config_interface};

        let devices = enumerate_hid_devices().unwrap();
        let mut transport =
            HidApiTransport::open(select_config_interface(&devices).unwrap()).unwrap();
        transport
            .send_feature_report(&build_request(0x85, 0, 0))
            .unwrap();
        transport.get_feature_report().unwrap();
        for (table, command, layer) in [
            (TableId::Base(0), 0x89, 0),
            (TableId::Base(1), 0x89, 1),
            (TableId::Base(2), 0x89, 2),
            (TableId::Fn, 0x90, 0),
        ] {
            let live = read_table(&mut transport, table).unwrap();
            let recorded = KeyTable::from_pages(&captured_pages(command, layer)).unwrap();
            assert_eq!(live, recorded, "{table:?}");
        }
        transport
            .send_feature_report(&build_request(0x86, 0, 0))
            .unwrap();
        transport.get_feature_report().unwrap();
    }
}
