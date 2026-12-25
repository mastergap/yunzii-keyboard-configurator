//! Changing one key on the keyboard: read, check against the snapshot, write, read back, compare
//! (ADR-0008, rule 3).
//!
//! Nothing is sent when anything before the write looks wrong: a position or action that cannot be
//! written, a keyboard that no longer matches the snapshot, or an entry that already has the
//! wanted value. After the write the whole table is read again, so a write that changed another
//! entry is noticed as well as one that did not take.

use std::fmt;
use std::time::Duration;

use crate::keymap::{
    COLUMNS, ENTRY_LEN, KeyAction, KeyTable, KeymapError, ROWS, TableId, read_table,
};
use crate::profile::{ProfileError, read_active_profile};
use crate::snapshot::Snapshot;
use crate::transport::{Transport, TransportError};
use crate::write::{WriteError, WriteLayer, build_key_write};

/// How long to wait for a write to show up when reading it back. The keyboard applies a write
/// asynchronously: a read right after still returns the old value, and the new one showed within
/// about 140 ms on the maintainer's keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReadBack {
    /// How many times the table is read at most.
    pub(crate) attempts: u32,
    /// How long to wait before each read.
    pub(crate) delay: Duration,
}

/// Up to about 1.5 seconds, ten times the delay that was observed.
pub(crate) const READ_BACK: ReadBack = ReadBack {
    attempts: 15,
    delay: Duration::from_millis(100),
};

/// The key to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyTarget {
    /// Base layer or Fn layer.
    pub layer: WriteLayer,
    /// Profile index. The Fn layer can only be verified for profile `0`: that is the one table
    /// the keyboard lets us read back.
    pub profile: u8,
    /// Matrix column.
    pub column: usize,
    /// Matrix row.
    pub row: usize,
}

/// What a read-back found when the write did not verify.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mismatch {
    /// The entry that was written.
    pub expected: [u8; ENTRY_LEN],
    /// The entry the keyboard holds now.
    pub actual: [u8; ENTRY_LEN],
    /// Whether any other entry of the table changed as well.
    pub other_entries_changed: bool,
}

/// How a key change ended, when nothing went wrong on the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyWriteOutcome {
    /// The key already had that value: nothing was sent.
    Unchanged,
    /// Written, read back, and the table is exactly as expected.
    Verified,
    /// Written, but the read-back differs. Restore from the snapshot.
    Mismatch(Mismatch),
}

/// Why a key change was not completed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyError {
    /// The change cannot be built (nothing was read or sent).
    Build(WriteError),
    /// The Fn layer can only be verified for profile `0`.
    UnverifiableProfile(u8),
    /// The target is not the profile the keyboard is using. A write always goes to the active
    /// profile's table, whatever profile the frame names (nothing was sent).
    NotActiveProfile {
        /// The profile the change is for.
        wanted: u8,
        /// The profile the keyboard is using.
        active: u8,
    },
    /// The active profile could not be read (nothing was sent).
    ActiveProfile(ProfileError),
    /// The snapshot does not contain the table that is being changed.
    NotInSnapshot,
    /// Reading the table before the write failed (nothing was sent).
    Read(KeymapError),
    /// The keyboard no longer matches the snapshot (nothing was sent).
    Stale,
    /// Sending the write failed; the keyboard may or may not have changed.
    Write(TransportError),
    /// Reading back after the write failed; the keyboard may or may not have changed.
    ReadBack(KeymapError),
}

impl fmt::Display for ApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Build(error) => error.fmt(f),
            Self::UnverifiableProfile(profile) => write!(
                f,
                "the Fn layer can only be changed for profile 0, not {profile}"
            ),
            Self::NotActiveProfile { wanted, active } => write!(
                f,
                "the keyboard is using profile {}, not profile {}: a change always goes to the profile in use",
                u16::from(*active) + 1,
                u16::from(*wanted) + 1
            ),
            Self::ActiveProfile(error) => {
                write!(f, "reading the active profile failed: {error}")
            }
            Self::NotInSnapshot => f.write_str("the snapshot does not contain this table"),
            Self::Read(error) => write!(f, "reading the keyboard failed: {error}"),
            Self::Stale => f.write_str("the keyboard changed since the snapshot was taken"),
            Self::Write(error) => write!(f, "sending the change failed: {error}"),
            Self::ReadBack(error) => write!(f, "checking the change failed: {error}"),
        }
    }
}

impl std::error::Error for ApplyError {}

/// Assigns `action` to `target`, checked against `snapshot` (taken, and saved, by the caller
/// before this call).
///
/// # Errors
///
/// An [`ApplyError`]. Everything before [`ApplyError::Write`] guarantees that nothing was sent.
pub fn apply_key<T: Transport + ?Sized>(
    transport: &mut T,
    target: KeyTarget,
    action: KeyAction,
    snapshot: &Snapshot,
) -> Result<KeyWriteOutcome, ApplyError> {
    check_active(&read_active_profile(transport), target)?;
    apply_key_with(transport, target, action, snapshot, READ_BACK)
}

/// Whether `target` is on the profile the keyboard is using (`active` is what reading it gave).
/// A write goes to the active profile's table whatever its frame says (capture
/// `2026-12-25-write-profile-byte`), so any other target would change the wrong profile.
pub(crate) fn check_active(
    active: &Result<u8, ProfileError>,
    target: KeyTarget,
) -> Result<(), ApplyError> {
    match active {
        Ok(active) if *active == target.profile => Ok(()),
        Ok(active) => Err(ApplyError::NotActiveProfile {
            wanted: target.profile,
            active: *active,
        }),
        Err(error) => Err(ApplyError::ActiveProfile(error.clone())),
    }
}

pub(crate) fn apply_key_with<T: Transport + ?Sized>(
    transport: &mut T,
    target: KeyTarget,
    action: KeyAction,
    snapshot: &Snapshot,
    read_back: ReadBack,
) -> Result<KeyWriteOutcome, ApplyError> {
    let frame = build_key_write(
        target.layer,
        target.profile,
        target.column,
        target.row,
        action,
    )
    .map_err(ApplyError::Build)?;
    let table_id = table_of(target)?;
    let saved = snapshot.table(table_id).ok_or(ApplyError::NotInSnapshot)?;
    let live = read_table(transport, table_id).map_err(ApplyError::Read)?;
    if &live != saved {
        return Err(ApplyError::Stale);
    }
    let mut expected = [0u8; ENTRY_LEN];
    expected.copy_from_slice(&frame.as_bytes()[8..8 + ENTRY_LEN]);
    if live.raw(target.column, target.row) == Some(expected) {
        return Ok(KeyWriteOutcome::Unchanged);
    }
    transport
        .send_feature_report(&frame)
        .map_err(ApplyError::Write)?;
    let mut outcome = KeyWriteOutcome::Unchanged;
    for _ in 0..read_back.attempts.max(1) {
        std::thread::sleep(read_back.delay);
        let after = read_table(transport, table_id).map_err(ApplyError::ReadBack)?;
        outcome = compare(&live, &after, target, expected);
        match outcome {
            KeyWriteOutcome::Mismatch(Mismatch {
                other_entries_changed: false,
                ..
            }) => {}
            _ => break,
        }
    }
    Ok(outcome)
}

/// The table a target lives in.
pub(crate) fn table_of(target: KeyTarget) -> Result<TableId, ApplyError> {
    match target.layer {
        WriteLayer::Base => Ok(TableId::Base(target.profile)),
        WriteLayer::Fn if target.profile == 0 => Ok(TableId::Fn),
        WriteLayer::Fn => Err(ApplyError::UnverifiableProfile(target.profile)),
    }
}

fn compare(
    before: &KeyTable,
    after: &KeyTable,
    target: KeyTarget,
    expected: [u8; ENTRY_LEN],
) -> KeyWriteOutcome {
    debug_assert!(target.column < COLUMNS && target.row < ROWS);
    let actual = after.raw(target.column, target.row).unwrap_or_default();
    let start = (target.column * ROWS + target.row) * ENTRY_LEN;
    let (old, new) = (before.to_bytes(), after.to_bytes());
    let other_entries_changed =
        old[..start] != new[..start] || old[start + ENTRY_LEN..] != new[start + ENTRY_LEN..];
    if actual == expected && !other_entries_changed {
        KeyWriteOutcome::Verified
    } else {
        KeyWriteOutcome::Mismatch(Mismatch {
            expected,
            actual,
            other_entries_changed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{ApplyError, KeyTarget, KeyWriteOutcome, Mismatch, ReadBack, apply_key_with};
    use crate::keymap::{FirmwareFunction, KeyAction, KeyTable, KeymapError, TABLE_BYTES, TableId};
    use crate::report::{FEATURE_REPORT_LEN, Report};
    use crate::snapshot::Snapshot;
    use crate::transport::{MockTransport, TransportError};
    use crate::write::{WriteError, WriteLayer};
    use std::time::Duration;

    const Q: KeyTarget = KeyTarget {
        layer: WriteLayer::Fn,
        profile: 0,
        column: 1,
        row: 2,
    };
    const Q_INDEX: usize = 8;

    fn table(patch: impl Fn(&mut [u8; TABLE_BYTES])) -> KeyTable {
        let mut bytes = [0u8; TABLE_BYTES];
        bytes[0..4].copy_from_slice(&[0, 0, 0x29, 0]);
        patch(&mut bytes);
        KeyTable::from_bytes(&bytes).unwrap()
    }

    fn plain() -> KeyTable {
        table(|_| {})
    }

    fn with_q(entry: [u8; 4]) -> KeyTable {
        table(|bytes| bytes[Q_INDEX * 4..Q_INDEX * 4 + 4].copy_from_slice(&entry))
    }

    fn snapshot_of(table: KeyTable) -> Snapshot {
        Snapshot::new(1, vec![(TableId::Fn, table)]).unwrap()
    }

    fn pages(table: &KeyTable) -> Vec<Result<Report, TransportError>> {
        table
            .to_bytes()
            .chunks(FEATURE_REPORT_LEN)
            .map(|page| Ok(Report::from_slice(page).unwrap()))
            .collect()
    }

    fn script(tables: &[&KeyTable]) -> MockTransport {
        MockTransport::with_replies(tables.iter().flat_map(|table| pages(table)))
    }

    const QUICK: ReadBack = ReadBack {
        attempts: 3,
        delay: Duration::ZERO,
    };

    /// [`super::apply_key`] without the waiting between read-backs.
    fn apply_key(
        transport: &mut MockTransport,
        target: KeyTarget,
        action: KeyAction,
        snapshot: &Snapshot,
    ) -> Result<KeyWriteOutcome, ApplyError> {
        apply_key_with(transport, target, action, snapshot, QUICK)
    }

    fn commands(transport: &MockTransport) -> Vec<u8> {
        transport.sent().iter().map(|r| r.as_bytes()[0]).collect()
    }

    #[test]
    fn a_change_is_read_written_and_read_back() {
        let (before, after) = (plain(), with_q([3, 0, 0x6F, 0]));
        let mut transport = script(&[&before, &after]);
        let outcome = apply_key(
            &mut transport,
            Q,
            KeyAction::Consumer(0x6F),
            &snapshot_of(before),
        );
        assert_eq!(outcome, Ok(KeyWriteOutcome::Verified));
        let mut expected = vec![0x90; 6];
        expected.push(0x15);
        expected.extend([0x90; 6]);
        assert_eq!(commands(&transport), expected);
        let write = &transport.sent()[6];
        assert_eq!(
            &write.as_bytes()[..12],
            [0x15, 0, 8, 0, 0, 0, 0, 0xE2, 3, 0, 0x6F, 0]
        );
    }

    #[test]
    fn a_key_that_already_has_the_value_sends_nothing() {
        let current = with_q([3, 0, 0x6F, 0]);
        let mut transport = script(&[&current]);
        let outcome = apply_key(
            &mut transport,
            Q,
            KeyAction::Consumer(0x6F),
            &snapshot_of(current),
        );
        assert_eq!(outcome, Ok(KeyWriteOutcome::Unchanged));
        assert_eq!(commands(&transport), vec![0x90; 6]);
    }

    #[test]
    fn a_keyboard_that_changed_since_the_snapshot_is_left_alone() {
        let mut transport = script(&[&with_q([0, 0, 0x04, 0])]);
        let outcome = apply_key(
            &mut transport,
            Q,
            KeyAction::Consumer(0x6F),
            &snapshot_of(plain()),
        );
        assert_eq!(outcome, Err(ApplyError::Stale));
        assert_eq!(commands(&transport), vec![0x90; 6]);
    }

    #[test]
    fn a_write_that_shows_up_late_is_waited_for() {
        let (before, after) = (plain(), with_q([3, 0, 0x6F, 0]));
        let mut transport = script(&[&before, &before, &after]);
        let outcome = apply_key(
            &mut transport,
            Q,
            KeyAction::Consumer(0x6F),
            &snapshot_of(before),
        );
        assert_eq!(outcome, Ok(KeyWriteOutcome::Verified));
        let mut expected = vec![0x90; 6];
        expected.push(0x15);
        expected.extend([0x90; 12]);
        assert_eq!(commands(&transport), expected, "one write, two read-backs");
    }

    #[test]
    fn a_write_that_never_shows_up_is_read_back_a_few_times_then_reported() {
        let before = plain();
        let mut transport = script(&[&before, &before, &before, &before]);
        let outcome = apply_key(
            &mut transport,
            Q,
            KeyAction::Consumer(0x6F),
            &snapshot_of(before),
        );
        assert!(matches!(outcome, Ok(KeyWriteOutcome::Mismatch(_))));
        let sent = commands(&transport);
        assert_eq!(sent.iter().position(|c| *c == 0x15), Some(6));
        assert_eq!(sent.iter().rposition(|c| *c == 0x15), Some(6), "one write");
        assert_eq!(sent.len(), 6 + 1 + 18, "three read-backs");
    }

    #[test]
    fn a_write_that_did_not_take_is_reported_with_both_values() {
        let before = plain();
        let mut transport = script(&[&before, &before, &before, &before]);
        let outcome = apply_key(
            &mut transport,
            Q,
            KeyAction::Consumer(0x6F),
            &snapshot_of(before),
        );
        assert_eq!(
            outcome,
            Ok(KeyWriteOutcome::Mismatch(Mismatch {
                expected: [3, 0, 0x6F, 0],
                actual: [0; 4],
                other_entries_changed: false,
            }))
        );
    }

    #[test]
    fn a_write_that_changed_another_entry_is_a_mismatch() {
        let before = plain();
        let damaged = table(|bytes| {
            bytes[Q_INDEX * 4..Q_INDEX * 4 + 4].copy_from_slice(&[3, 0, 0x6F, 0]);
            bytes[0..4].copy_from_slice(&[0, 0, 0, 0]);
        });
        let mut transport = script(&[&before, &damaged]);
        let outcome = apply_key(
            &mut transport,
            Q,
            KeyAction::Consumer(0x6F),
            &snapshot_of(before),
        );
        assert_eq!(
            outcome,
            Ok(KeyWriteOutcome::Mismatch(Mismatch {
                expected: [3, 0, 0x6F, 0],
                actual: [3, 0, 0x6F, 0],
                other_entries_changed: true,
            }))
        );
    }

    #[test]
    fn nothing_is_read_or_sent_for_a_change_that_cannot_be_built() {
        let mut transport = MockTransport::default();
        let snapshot = snapshot_of(plain());
        let reset = KeyAction::Function(FirmwareFunction::Reset);
        assert_eq!(
            apply_key(&mut transport, Q, reset, &snapshot),
            Err(ApplyError::Build(WriteError::ResetRefused))
        );
        let elsewhere = KeyTarget { column: 99, ..Q };
        assert!(matches!(
            apply_key(&mut transport, elsewhere, KeyAction::Unassigned, &snapshot),
            Err(ApplyError::Build(WriteError::InvalidPosition { .. }))
        ));
        let second_profile = KeyTarget { profile: 1, ..Q };
        assert_eq!(
            apply_key(
                &mut transport,
                second_profile,
                KeyAction::Unassigned,
                &snapshot
            ),
            Err(ApplyError::UnverifiableProfile(1))
        );
        let base = KeyTarget {
            layer: WriteLayer::Base,
            ..Q
        };
        assert_eq!(
            apply_key(&mut transport, base, KeyAction::Unassigned, &snapshot),
            Err(ApplyError::NotInSnapshot)
        );
        assert_eq!(transport.sent().len(), 0);
    }

    #[test]
    fn failures_before_and_after_the_write_are_told_apart() {
        let snapshot = snapshot_of(plain());
        let mut transport = MockTransport::with_replies([Err(TransportError::Disconnected)]);
        assert_eq!(
            apply_key(&mut transport, Q, KeyAction::Consumer(0x6F), &snapshot),
            Err(ApplyError::Read(KeymapError::Transport(
                TransportError::Disconnected
            )))
        );
        assert_eq!(transport.sent().len(), 1, "only the first read request");
        let mut replies = pages(&plain());
        replies.push(Err(TransportError::Disconnected));
        let mut transport = MockTransport::with_replies(replies);
        assert_eq!(
            apply_key(&mut transport, Q, KeyAction::Consumer(0x6F), &snapshot),
            Err(ApplyError::ReadBack(KeymapError::Transport(
                TransportError::Disconnected
            )))
        );
        assert_eq!(commands(&transport)[6], 0x15, "the write was sent");
    }

    /// Hardware test: assigns Brightness Up to Fn + Q, checks it, and puts the key back. **Writes
    /// to the keyboard.** Needs `YUNZII_ALLOW_KEY_WRITE=1`, a connected Yunzii B75 Pro, and Fn + Q
    /// at its default (unassigned); otherwise it stops without writing. Run it only with the
    /// maintainer present: `YUNZII_ALLOW_KEY_WRITE=1 cargo test -p yunzii-device apply -- --ignored`.
    #[test]
    #[ignore = "hardware test: writes to a connected Yunzii B75 Pro"]
    fn assigns_and_restores_fn_q_on_the_keyboard() {
        use crate::{
            HidApiTransport, Transport, build_request, enumerate_hid_devices, read_table,
            select_config_interface,
        };

        if std::env::var_os("YUNZII_ALLOW_KEY_WRITE").is_none_or(|v| v != "1") {
            eprintln!("YUNZII_ALLOW_KEY_WRITE=1 is not set: nothing was written");
            return;
        }
        let devices = enumerate_hid_devices().unwrap();
        let mut transport =
            HidApiTransport::open(select_config_interface(&devices).unwrap()).unwrap();
        let bracket = |transport: &mut HidApiTransport, command| {
            transport
                .send_feature_report(&build_request(command, 0, 0))
                .unwrap();
            transport.get_feature_report().unwrap();
        };
        bracket(&mut transport, 0x85);
        let original = read_table(&mut transport, TableId::Fn).unwrap();
        if original.action(Q.column, Q.row) != Some(KeyAction::Unassigned) {
            bracket(&mut transport, 0x86);
            eprintln!("Fn + Q is not at its default: nothing was written");
            return;
        }
        let snapshot = snapshot_of(original.clone());
        let assigned = super::apply_key(&mut transport, Q, KeyAction::Consumer(0x6F), &snapshot);
        let live = read_table(&mut transport, TableId::Fn).unwrap();
        let restored =
            super::apply_key(&mut transport, Q, KeyAction::Unassigned, &snapshot_of(live));
        bracket(&mut transport, 0x86);
        assert_eq!(assigned, Ok(KeyWriteOutcome::Verified));
        assert_eq!(restored, Ok(KeyWriteOutcome::Verified));
        bracket(&mut transport, 0x85);
        assert_eq!(read_table(&mut transport, TableId::Fn).unwrap(), original);
        bracket(&mut transport, 0x86);
    }

    #[test]
    fn apply_key_refuses_a_profile_that_is_not_in_use_before_reading_any_table() {
        let mut transport = MockTransport::with_replies([Ok(Report::from_slice(&{
            let mut bytes = [0u8; 64];
            bytes[0] = 0x85;
            bytes[1] = 1;
            bytes
        })
        .unwrap())]);
        let target = KeyTarget {
            layer: WriteLayer::Base,
            profile: 0,
            column: 1,
            row: 2,
        };
        let result = super::apply_key(
            &mut transport,
            target,
            KeyAction::Keyboard(0x04),
            &snapshot_of(plain()),
        );
        assert_eq!(
            result,
            Err(ApplyError::NotActiveProfile {
                wanted: 0,
                active: 1
            })
        );
        assert_eq!(transport.sent().len(), 1);
    }
}
