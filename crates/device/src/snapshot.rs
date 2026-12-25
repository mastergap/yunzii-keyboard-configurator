//! A snapshot of keymap tables, taken before anything is written (ADR-0008).
//!
//! The text format is small, versioned and parsed defensively: a size limit, exact tokens, exact
//! hex lengths and no duplicate tables. A corrupt snapshot is refused as a whole, never applied
//! in part.
//!
//! ```text
//! yunzii-b75-pro-snapshot 2
//! created 1766650000
//! lighting <14 lowercase hex digits>
//! table base 0 <768 lowercase hex digits>
//! table fn <768 lowercase hex digits>
//! ```
//!
//! Version 1 (no `lighting` line) is still read, and still written when a snapshot has no
//! lighting state. The lighting line is the seven data bytes of the lighting state, as read
//! (ADR-0012).

use std::fmt::{self, Write as _};

use crate::keymap::{BASE_LAYERS, KeyTable, KeymapError, TABLE_BYTES, TableId, read_table};
use crate::lighting::{LightingError, LightingState, read_lighting};
use crate::transport::Transport;

/// Largest snapshot text that is accepted when loading.
pub const MAX_SNAPSHOT_BYTES: usize = 16 * 1024;
/// Most tables one snapshot holds: the base layers and the Fn layer.
const MAX_TABLES: usize = BASE_LAYERS as usize + 1;
const HEADER_V1: &str = "yunzii-b75-pro-snapshot 1";
const HEADER_V2: &str = "yunzii-b75-pro-snapshot 2";
/// The seven data bytes of the lighting state, in hex digits.
const LIGHTING_HEX_LEN: usize = 14;

/// Why a snapshot is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotError {
    /// The text is longer than [`MAX_SNAPSHOT_BYTES`].
    TooLarge,
    /// The first line is not the expected header and version.
    BadHeader,
    /// The `created` line is missing or not a number.
    BadCreated,
    /// A line is not a well-formed `table` line (1-based line number).
    BadLine(usize),
    /// The hex payload of a table is not exactly the size of a table (1-based line number).
    BadTable(usize),
    /// The same table appears twice.
    DuplicateTable,
    /// There are no tables (and no lighting state), or more than a keyboard has.
    TableCount,
    /// The `lighting` line is not well formed, appears in a version 1 file, or holds a value the
    /// keyboard does not have (1-based line number).
    BadLighting(usize),
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(f, "the snapshot is larger than {MAX_SNAPSHOT_BYTES} bytes"),
            Self::BadHeader => f.write_str("not a snapshot of this version"),
            Self::BadCreated => f.write_str("the creation time is missing or invalid"),
            Self::BadLine(line) => write!(f, "line {line} is not a valid table line"),
            Self::BadTable(line) => write!(f, "the table data on line {line} is not valid"),
            Self::DuplicateTable => f.write_str("a table appears twice"),
            Self::TableCount => f.write_str("the snapshot has no tables or too many"),
            Self::BadLighting(line) => write!(f, "the lighting data on line {line} is not valid"),
        }
    }
}

impl std::error::Error for SnapshotError {}

/// Raw copies of some keymap tables and when they were taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    created: u64,
    tables: Vec<(TableId, KeyTable)>,
    lighting: Option<LightingState>,
}

impl Snapshot {
    /// Builds a snapshot taken at `created` (seconds since the Unix epoch).
    ///
    /// # Errors
    ///
    /// [`SnapshotError::TableCount`] for none or too many tables, [`SnapshotError::DuplicateTable`]
    /// when a table is given twice.
    pub fn new(created: u64, tables: Vec<(TableId, KeyTable)>) -> Result<Self, SnapshotError> {
        if tables.is_empty() || tables.len() > MAX_TABLES {
            return Err(SnapshotError::TableCount);
        }
        for (index, (id, _)) in tables.iter().enumerate() {
            if tables[..index].iter().any(|(other, _)| other == id) {
                return Err(SnapshotError::DuplicateTable);
            }
        }
        Ok(Self {
            created,
            tables,
            lighting: None,
        })
    }

    /// A snapshot of the lighting state alone, taken at `created`.
    #[must_use]
    pub const fn of_lighting(created: u64, lighting: LightingState) -> Self {
        Self {
            created,
            tables: Vec::new(),
            lighting: Some(lighting),
        }
    }

    /// The same snapshot with the lighting state `lighting` kept as well.
    #[must_use]
    pub fn with_lighting(mut self, lighting: LightingState) -> Self {
        self.lighting = Some(lighting);
        self
    }

    /// The saved lighting state, if the snapshot has one.
    #[must_use]
    pub const fn lighting(&self) -> Option<&LightingState> {
        self.lighting.as_ref()
    }

    /// When the snapshot was taken, in seconds since the Unix epoch.
    #[must_use]
    pub const fn created(&self) -> u64 {
        self.created
    }

    /// A copy of the snapshot in which table `id` is replaced by `table`, or `None` if the
    /// snapshot does not have that table.
    #[must_use]
    pub fn with_table(&self, id: TableId, table: KeyTable) -> Option<Self> {
        let mut copy = self.clone();
        let slot = copy.tables.iter_mut().find(|(saved, _)| *saved == id)?;
        slot.1 = table;
        Some(copy)
    }

    /// The saved table `id`, if the snapshot has it.
    #[must_use]
    pub fn table(&self, id: TableId) -> Option<&KeyTable> {
        self.tables
            .iter()
            .find_map(|(saved, table)| (*saved == id).then_some(table))
    }

    /// The text form, as written to a file.
    #[must_use]
    pub fn to_text(&self) -> String {
        let header = if self.lighting.is_some() {
            HEADER_V2
        } else {
            HEADER_V1
        };
        let mut text = format!("{header}\ncreated {}\n", self.created);
        if let Some(lighting) = &self.lighting {
            text.push_str("lighting ");
            for byte in lighting.data() {
                let _ = write!(text, "{byte:02x}");
            }
            text.push('\n');
        }
        for (id, table) in &self.tables {
            let name = match id {
                TableId::Base(layer) => format!("base {layer}"),
                TableId::Fn => "fn".to_owned(),
            };
            let _ = write!(text, "table {name} ");
            for byte in table.to_bytes() {
                let _ = write!(text, "{byte:02x}");
            }
            text.push('\n');
        }
        text
    }

    /// Parses the text form.
    ///
    /// # Errors
    ///
    /// A [`SnapshotError`] for anything that is not exactly what [`Self::to_text`] writes.
    pub fn parse(text: &str) -> Result<Self, SnapshotError> {
        if text.len() > MAX_SNAPSHOT_BYTES {
            return Err(SnapshotError::TooLarge);
        }
        let mut lines = text.lines().peekable();
        let version_two = match lines.next() {
            Some(HEADER_V1) => false,
            Some(HEADER_V2) => true,
            _ => return Err(SnapshotError::BadHeader),
        };
        let created = lines
            .next()
            .and_then(|line| line.strip_prefix("created "))
            .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|digits| digits.parse().ok())
            .ok_or(SnapshotError::BadCreated)?;
        let mut lighting = None;
        let mut first_table_line = 3;
        if version_two && let Some(line) = lines.next_if(|line| line.starts_with("lighting ")) {
            lighting = Some(parse_lighting_line(line)?);
            first_table_line = 4;
        }
        let mut tables = Vec::new();
        for (offset, line) in lines.enumerate() {
            let number = offset + first_table_line;
            if version_two && line.starts_with("lighting ") {
                return Err(SnapshotError::BadLighting(number));
            }
            tables.push(parse_table_line(line, number)?);
            if tables.len() > MAX_TABLES {
                return Err(SnapshotError::TableCount);
            }
        }
        match lighting {
            Some(lighting) if tables.is_empty() => Ok(Self::of_lighting(created, lighting)),
            Some(lighting) => Ok(Self::new(created, tables)?.with_lighting(lighting)),
            None => Self::new(created, tables),
        }
    }
}

/// `lighting <14 lowercase hex digits>`, on line 3.
fn parse_lighting_line(line: &str) -> Result<LightingState, SnapshotError> {
    let bad = SnapshotError::BadLighting(3);
    let hex = line.strip_prefix("lighting ").ok_or(bad)?;
    if hex.len() != LIGHTING_HEX_LEN {
        return Err(bad);
    }
    let bytes = decode_hex_bytes(hex).ok_or(bad)?;
    let data = <[u8; 7]>::try_from(bytes).map_err(|_| bad)?;
    LightingState::from_data(data).map_err(|_| bad)
}

fn parse_table_line(line: &str, number: usize) -> Result<(TableId, KeyTable), SnapshotError> {
    let mut words = line.split(' ');
    if words.next() != Some("table") {
        return Err(SnapshotError::BadLine(number));
    }
    let id = match words.next() {
        Some("fn") => TableId::Fn,
        Some("base") => {
            let layer = words
                .next()
                .filter(|digits| digits.len() == 1)
                .and_then(|digits| digits.parse::<u8>().ok())
                .filter(|layer| *layer < BASE_LAYERS)
                .ok_or(SnapshotError::BadLine(number))?;
            TableId::Base(layer)
        }
        _ => return Err(SnapshotError::BadLine(number)),
    };
    let hex = words.next().ok_or(SnapshotError::BadLine(number))?;
    if words.next().is_some() {
        return Err(SnapshotError::BadLine(number));
    }
    let bytes = decode_hex(hex).ok_or(SnapshotError::BadTable(number))?;
    let table = KeyTable::from_bytes(&bytes).ok_or(SnapshotError::BadTable(number))?;
    Ok((id, table))
}

/// Lowercase hex only, even length, at most one table long.
fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if hex.len() != TABLE_BYTES * 2 {
        return None;
    }
    decode_hex_bytes(hex)
}

/// Lowercase hex only and an even length.
fn decode_hex_bytes(hex: &str) -> Option<Vec<u8>> {
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    };
    let (pairs, _) = hex.as_bytes().as_chunks::<2>();
    pairs
        .iter()
        .map(|[high, low]| Some(digit(*high)? << 4 | digit(*low)?))
        .collect()
}

/// Reads `tables` from the keyboard (read commands only) and keeps them as a snapshot taken at
/// `created`.
///
/// # Errors
///
/// [`CaptureError::Read`] if a table cannot be read, [`CaptureError::Invalid`] for an empty or
/// duplicated list of tables (see [`Snapshot::new`]).
pub fn capture<T: Transport + ?Sized>(
    transport: &mut T,
    tables: &[TableId],
    created: u64,
) -> Result<Snapshot, CaptureError> {
    let mut saved = Vec::with_capacity(tables.len());
    for id in tables {
        saved.push((*id, read_table(transport, *id).map_err(CaptureError::Read)?));
    }
    Snapshot::new(created, saved).map_err(CaptureError::Invalid)
}

/// [`capture`] that also keeps the lighting state (read command `0x87` only). `tables` may be
/// empty when only the lighting state is needed.
///
/// # Errors
///
/// [`CaptureError::Read`] or [`CaptureError::Lighting`] if a read fails, [`CaptureError::Invalid`]
/// for a duplicated list of tables.
pub fn capture_with_lighting<T: Transport + ?Sized>(
    transport: &mut T,
    tables: &[TableId],
    created: u64,
) -> Result<Snapshot, CaptureError> {
    let lighting = read_lighting(transport).map_err(CaptureError::Lighting)?;
    if tables.is_empty() {
        return Ok(Snapshot::of_lighting(created, lighting));
    }
    Ok(capture(transport, tables, created)?.with_lighting(lighting))
}

/// Why a snapshot could not be taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    /// Reading a table from the keyboard failed.
    Read(KeymapError),
    /// Reading the lighting state failed.
    Lighting(LightingError),
    /// The requested set of tables is not valid.
    Invalid(SnapshotError),
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => error.fmt(f),
            Self::Lighting(error) => error.fmt(f),
            Self::Invalid(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for CaptureError {}

#[cfg(test)]
mod tests {
    use super::{
        CaptureError, MAX_SNAPSHOT_BYTES, Snapshot, SnapshotError, capture, capture_with_lighting,
    };
    use crate::keymap::{KeyTable, KeymapError, TABLE_BYTES, TableId};
    use crate::lighting::{Effect, LightingState};
    use crate::report::{FEATURE_REPORT_LEN, Report};
    use crate::transport::{MockTransport, TransportError};

    fn table(seed: u8) -> KeyTable {
        let bytes: Vec<u8> = (0..TABLE_BYTES)
            .map(|i| seed.wrapping_add(u8::try_from(i % 251).unwrap()))
            .collect();
        KeyTable::from_bytes(&bytes).unwrap()
    }

    fn sample() -> Snapshot {
        Snapshot::new(
            1_766_650_000,
            vec![(TableId::Base(0), table(1)), (TableId::Fn, table(7))],
        )
        .unwrap()
    }

    #[test]
    fn a_snapshot_survives_a_round_trip_through_its_text() {
        let snapshot = sample();
        let parsed = Snapshot::parse(&snapshot.to_text()).unwrap();
        assert_eq!(parsed, snapshot);
        assert_eq!(parsed.created(), 1_766_650_000);
        assert_eq!(parsed.table(TableId::Fn), Some(&table(7)));
        assert_eq!(parsed.table(TableId::Base(1)), None);
    }

    #[test]
    fn the_text_is_the_documented_format() {
        let text = sample().to_text();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "yunzii-b75-pro-snapshot 1");
        assert_eq!(lines[1], "created 1766650000");
        assert!(lines[2].starts_with("table base 0 0102"));
        assert!(lines[3].starts_with("table fn 0708"));
        assert_eq!(lines[2].len(), "table base 0 ".len() + TABLE_BYTES * 2);
        assert!(text.ends_with('\n'));
    }

    fn with_line(index: usize, line: &str) -> String {
        let text = sample().to_text();
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        lines[index] = line.to_owned();
        lines.join("\n") + "\n"
    }

    #[test]
    fn anything_that_is_not_exactly_the_format_is_refused() {
        let good = sample().to_text();
        let hex = "00".repeat(TABLE_BYTES);
        let cases = [
            ("", SnapshotError::BadHeader),
            ("yunzii-b75-pro-snapshot 3\n", SnapshotError::BadHeader),
            (
                &with_line(0, "yunzii-b75-pro-snapshot 1 "),
                SnapshotError::BadHeader,
            ),
            (&with_line(1, "created -1"), SnapshotError::BadCreated),
            (&with_line(1, "created "), SnapshotError::BadCreated),
            (
                &with_line(1, "created 99999999999999999999999"),
                SnapshotError::BadCreated,
            ),
            (
                &with_line(2, &format!("table base 3 {hex}")),
                SnapshotError::BadLine(3),
            ),
            (
                &with_line(2, &format!("table base 00 {hex}")),
                SnapshotError::BadLine(3),
            ),
            (
                &with_line(2, &format!("table nope {hex}")),
                SnapshotError::BadLine(3),
            ),
            (
                &with_line(2, &format!("table fn {hex} extra")),
                SnapshotError::BadLine(3),
            ),
            (
                &with_line(2, &format!("tables fn {hex}")),
                SnapshotError::BadLine(3),
            ),
            (&with_line(2, "table fn"), SnapshotError::BadLine(3)),
            (&with_line(2, "table fn 00"), SnapshotError::BadTable(3)),
            (
                &with_line(2, &format!("table fn {}", "0".repeat(TABLE_BYTES * 2 + 2))),
                SnapshotError::BadTable(3),
            ),
            (
                &with_line(2, &format!("table fn {}", "G".repeat(TABLE_BYTES * 2))),
                SnapshotError::BadTable(3),
            ),
            (
                &with_line(2, &format!("table fn {}", "A".repeat(TABLE_BYTES * 2))),
                SnapshotError::BadTable(3),
            ),
            (
                &with_line(2, &format!("table fn {hex}")),
                SnapshotError::DuplicateTable,
            ),
            (
                &good.replace("\ntable", "\n\ntable"),
                SnapshotError::BadLine(3),
            ),
        ];
        for (text, expected) in cases {
            assert_eq!(Snapshot::parse(text), Err(expected), "{text:.60}");
        }
    }

    #[test]
    fn a_snapshot_needs_between_one_and_four_tables() {
        assert_eq!(
            Snapshot::parse("yunzii-b75-pro-snapshot 1\ncreated 1\n"),
            Err(SnapshotError::TableCount)
        );
        assert_eq!(Snapshot::new(1, Vec::new()), Err(SnapshotError::TableCount));
        let five = vec![
            (TableId::Base(0), table(0)),
            (TableId::Base(1), table(0)),
            (TableId::Base(2), table(0)),
            (TableId::Fn, table(0)),
            (TableId::Base(3), table(0)),
        ];
        assert_eq!(Snapshot::new(1, five), Err(SnapshotError::TableCount));
    }

    #[test]
    fn oversized_text_is_refused_before_it_is_parsed() {
        let text = "x".repeat(MAX_SNAPSHOT_BYTES + 1);
        assert_eq!(Snapshot::parse(&text), Err(SnapshotError::TooLarge));
    }

    fn replies_for(tables: &[&KeyTable]) -> MockTransport {
        let pages = tables.iter().flat_map(|table| {
            table
                .to_bytes()
                .chunks(FEATURE_REPORT_LEN)
                .map(|page| Ok(Report::from_slice(page).unwrap()))
                .collect::<Vec<_>>()
        });
        MockTransport::with_replies(pages)
    }

    #[test]
    fn capture_reads_each_table_and_keeps_it_unchanged() {
        let (base, fn_layer) = (table(3), table(9));
        let mut transport = replies_for(&[&base, &fn_layer]);
        let snapshot = capture(&mut transport, &[TableId::Base(0), TableId::Fn], 42).unwrap();
        assert_eq!(snapshot.created(), 42);
        assert_eq!(snapshot.table(TableId::Base(0)), Some(&base));
        assert_eq!(snapshot.table(TableId::Fn), Some(&fn_layer));
        let sent = transport.sent();
        assert_eq!(sent.len(), 12);
        assert!(sent.iter().all(|r| matches!(r.as_bytes()[0], 0x89 | 0x90)));
    }

    #[test]
    fn capture_reports_a_failed_read_and_a_bad_request() {
        let mut transport = MockTransport::with_replies([Err(TransportError::Disconnected)]);
        assert_eq!(
            capture(&mut transport, &[TableId::Fn], 1),
            Err(CaptureError::Read(KeymapError::Transport(
                TransportError::Disconnected
            )))
        );
        let mut transport = MockTransport::default();
        assert_eq!(
            capture(&mut transport, &[], 1),
            Err(CaptureError::Invalid(SnapshotError::TableCount))
        );
        assert_eq!(
            capture(&mut transport, &[TableId::Base(7)], 1),
            Err(CaptureError::Read(KeymapError::InvalidLayer(7)))
        );
        assert_eq!(transport.sent().len(), 0);
    }

    fn lighting() -> LightingState {
        let mut bytes = [0u8; FEATURE_REPORT_LEN];
        bytes[..8].copy_from_slice(&[0x87, 0x0B, 0x04, 0x04, 0x11, 0xB0, 0x56, 0x03]);
        LightingState::from_reply(&Report::from_array(bytes)).unwrap()
    }

    #[test]
    fn a_snapshot_with_lighting_survives_text_and_keeps_the_exact_bytes() {
        let snapshot = sample().with_lighting(lighting());
        let text = snapshot.to_text();
        assert!(text.starts_with(
            "yunzii-b75-pro-snapshot 2\ncreated 1766650000\nlighting 0b040411b05603\n"
        ));
        let parsed = Snapshot::parse(&text).unwrap();
        assert_eq!(parsed, snapshot);
        assert_eq!(parsed.lighting().unwrap().effect(), Effect::ColorSpring);
    }

    #[test]
    fn a_snapshot_of_lighting_alone_is_valid_and_one_without_lighting_stays_version_one() {
        let alone = Snapshot::of_lighting(5, lighting());
        assert_eq!(Snapshot::parse(&alone.to_text()).unwrap(), alone);
        assert!(
            sample()
                .to_text()
                .starts_with("yunzii-b75-pro-snapshot 1\n")
        );
        assert_eq!(sample().lighting(), None);
    }

    #[test]
    fn a_malformed_or_misplaced_lighting_line_is_refused() {
        let good = sample().with_lighting(lighting()).to_text();
        let refuse = |text: String, expected: SnapshotError| {
            assert_eq!(Snapshot::parse(&text), Err(expected), "{text}");
        };
        let bad = SnapshotError::BadLighting(3);
        refuse(
            good.replace("lighting 0b040411b05603", "lighting 0b040411b056"),
            bad,
        );
        refuse(
            good.replace("lighting 0b040411b05603", "lighting 0B040411B05603"),
            bad,
        );
        refuse(
            good.replace("lighting 0b040411b05603", "lighting 0b050411b05603"),
            bad,
        );
        refuse(
            good.replace("lighting 0b040411b05603", "lighting 0b040421b05603"),
            bad,
        );
        refuse(
            good.replace("snapshot 2", "snapshot 1"),
            SnapshotError::BadLine(3),
        );
        let twice = good.replacen("table", "lighting 0b040411b05603\ntable", 1);
        refuse(twice, SnapshotError::BadLighting(4));
        refuse(
            "yunzii-b75-pro-snapshot 2\ncreated 1\n".to_owned(),
            SnapshotError::TableCount,
        );
    }

    #[test]
    fn capture_with_lighting_reads_the_state_first_then_the_tables() {
        let mut replies = vec![Ok(lighting_reply())];
        replies.extend(
            table(3)
                .to_bytes()
                .chunks(FEATURE_REPORT_LEN)
                .map(|page| Ok(Report::from_slice(page).unwrap())),
        );
        let mut transport = MockTransport::with_replies(replies);
        let snapshot = capture_with_lighting(&mut transport, &[TableId::Fn], 9).unwrap();
        assert_eq!(snapshot.lighting(), Some(&lighting()));
        assert_eq!(snapshot.table(TableId::Fn), Some(&table(3)));
        assert_eq!(transport.sent()[0].as_bytes()[0], 0x87);

        let mut transport = MockTransport::with_replies([Ok(lighting_reply())]);
        let alone = capture_with_lighting(&mut transport, &[], 9).unwrap();
        assert_eq!(alone, Snapshot::of_lighting(9, lighting()));

        let mut failing = MockTransport::with_replies([Err(TransportError::Disconnected)]);
        assert!(matches!(
            capture_with_lighting(&mut failing, &[], 9),
            Err(CaptureError::Lighting(_))
        ));
    }

    fn lighting_reply() -> Report {
        let mut bytes = [0u8; FEATURE_REPORT_LEN];
        bytes[..8].copy_from_slice(&[0x87, 0x0B, 0x04, 0x04, 0x11, 0xB0, 0x56, 0x03]);
        Report::from_array(bytes)
    }
}
