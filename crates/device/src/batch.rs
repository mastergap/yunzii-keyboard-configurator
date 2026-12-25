//! Changing several keys in one go, and putting them back (ADR-0008, ADR-0009).
//!
//! Every change goes through [`apply_key`](crate::apply_key): checked against the table as it
//! should be at that moment, written, read back and compared. The first change that does not
//! verify stops the batch: the keys after it are not touched.

use crate::apply::{
    ApplyError, KeyTarget, KeyWriteOutcome, Mismatch, READ_BACK, ReadBack, apply_key_with,
    check_active, table_of,
};
use crate::keymap::KeyAction;
use crate::profile::read_active_profile;
use crate::snapshot::{Snapshot, capture};
use crate::transport::Transport;

/// One key and the action it should get.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyChange {
    /// The table entry to change.
    pub target: KeyTarget,
    /// What it should do afterwards.
    pub action: KeyAction,
}

/// How one change of a batch ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeResult {
    /// Written, read back, and exactly as expected.
    Verified,
    /// The key already had that value: nothing was sent.
    Unchanged,
    /// Written, but the keyboard holds something else.
    DidNotTake(Mismatch),
    /// Something failed after the write was sent: the key may or may not have changed.
    Unknown(ApplyError),
    /// Refused before anything was sent for this key.
    Refused(ApplyError),
    /// An earlier change stopped the batch.
    NotAttempted,
}

impl ChangeResult {
    /// Whether a write may have reached the keyboard.
    #[must_use]
    pub const fn may_have_written(&self) -> bool {
        matches!(
            self,
            Self::Verified | Self::DidNotTake(_) | Self::Unknown(_)
        )
    }

    /// Whether the key now has the wanted value, as far as is known.
    #[must_use]
    pub const fn is_done(&self) -> bool {
        matches!(self, Self::Verified | Self::Unchanged)
    }
}

/// Applies `changes` in order, starting from the keyboard as `snapshot` describes it. Returns one
/// result per change.
///
/// Before each key the keyboard must still match the snapshot with the earlier, verified changes
/// applied; if it does not, nothing is sent for that key ([`ChangeResult::Refused`]).
pub fn apply_changes<T: Transport + ?Sized>(
    transport: &mut T,
    changes: &[KeyChange],
    snapshot: &Snapshot,
) -> Vec<ChangeResult> {
    apply_changes_with(transport, changes, snapshot, READ_BACK)
}

pub(crate) fn apply_changes_with<T: Transport + ?Sized>(
    transport: &mut T,
    changes: &[KeyChange],
    snapshot: &Snapshot,
    read_back: ReadBack,
) -> Vec<ChangeResult> {
    if changes.is_empty() {
        return Vec::new();
    }
    let active = read_active_profile(transport);
    let mut expected = snapshot.clone();
    let mut results = Vec::with_capacity(changes.len());
    let mut stopped = false;
    for change in changes {
        if stopped {
            results.push(ChangeResult::NotAttempted);
            continue;
        }
        if let Err(error) = check_active(&active, change.target) {
            stopped = true;
            results.push(ChangeResult::Refused(error));
            continue;
        }
        let result = match apply_key_with(
            transport,
            change.target,
            change.action,
            &expected,
            read_back,
        ) {
            Ok(KeyWriteOutcome::Verified) => {
                match expect_written(&expected, *change) {
                    Some(next) => expected = next,
                    None => stopped = true,
                }
                ChangeResult::Verified
            }
            Ok(KeyWriteOutcome::Unchanged) => ChangeResult::Unchanged,
            Ok(KeyWriteOutcome::Mismatch(mismatch)) => ChangeResult::DidNotTake(mismatch),
            Err(error @ (ApplyError::Write(_) | ApplyError::ReadBack(_))) => {
                ChangeResult::Unknown(error)
            }
            Err(error) => ChangeResult::Refused(error),
        };
        stopped |= !result.is_done();
        results.push(result);
    }
    results
}

/// The snapshot with `change` applied to it, if that can be worked out.
fn expect_written(snapshot: &Snapshot, change: KeyChange) -> Option<Snapshot> {
    let id = table_of(change.target).ok()?;
    let raw = change.action.encode()?;
    let table = snapshot
        .table(id)?
        .with_raw(change.target.column, change.target.row, raw)?;
    snapshot.with_table(id, table)
}

/// Puts keys back to the actions in `changes` (typically what they were before an apply).
///
/// The user asked for this, so each key is checked against the keyboard as it is right now rather
/// than against an older snapshot. Each change is still written, read back and compared, and the
/// first one that does not verify stops the rest.
pub fn restore_changes<T: Transport + ?Sized>(
    transport: &mut T,
    changes: &[KeyChange],
    now: u64,
) -> Vec<ChangeResult> {
    restore_changes_with(transport, changes, now, READ_BACK)
}

pub(crate) fn restore_changes_with<T: Transport + ?Sized>(
    transport: &mut T,
    changes: &[KeyChange],
    now: u64,
    read_back: ReadBack,
) -> Vec<ChangeResult> {
    if changes.is_empty() {
        return Vec::new();
    }
    let active = read_active_profile(transport);
    let mut results = Vec::with_capacity(changes.len());
    let mut stopped = false;
    for change in changes {
        if stopped {
            results.push(ChangeResult::NotAttempted);
            continue;
        }
        let result = match check_active(&active, change.target) {
            Ok(()) => restore_one(transport, *change, now, read_back),
            Err(error) => ChangeResult::Refused(error),
        };
        stopped = !result.is_done();
        results.push(result);
    }
    results
}

fn restore_one<T: Transport + ?Sized>(
    transport: &mut T,
    change: KeyChange,
    now: u64,
    read_back: ReadBack,
) -> ChangeResult {
    let id = match table_of(change.target) {
        Ok(id) => id,
        Err(error) => return ChangeResult::Refused(error),
    };
    let current = match capture(transport, &[id], now) {
        Ok(current) => current,
        Err(crate::snapshot::CaptureError::Read(error)) => {
            return ChangeResult::Refused(ApplyError::Read(error));
        }
        Err(
            crate::snapshot::CaptureError::Invalid(_) | crate::snapshot::CaptureError::Lighting(_),
        ) => {
            return ChangeResult::Refused(ApplyError::NotInSnapshot);
        }
    };
    match apply_key_with(transport, change.target, change.action, &current, read_back) {
        Ok(KeyWriteOutcome::Verified) => ChangeResult::Verified,
        Ok(KeyWriteOutcome::Unchanged) => ChangeResult::Unchanged,
        Ok(KeyWriteOutcome::Mismatch(mismatch)) => ChangeResult::DidNotTake(mismatch),
        Err(error @ (ApplyError::Write(_) | ApplyError::ReadBack(_))) => {
            ChangeResult::Unknown(error)
        }
        Err(error) => ChangeResult::Refused(error),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{ChangeResult, KeyChange, apply_changes_with, restore_changes_with};
    use crate::apply::{ApplyError, KeyTarget, ReadBack};
    use crate::keymap::{KeyAction, KeyTable, TABLE_BYTES, TableId};
    use crate::report::{FEATURE_REPORT_LEN, Report};
    use crate::snapshot::Snapshot;
    use crate::transport::{MockTransport, TransportError};
    use crate::write::WriteLayer;

    const QUICK: ReadBack = ReadBack {
        attempts: 2,
        delay: Duration::ZERO,
    };
    const FN_WRITE: u8 = 0x15;

    fn target(column: usize) -> KeyTarget {
        KeyTarget {
            layer: WriteLayer::Fn,
            profile: 0,
            column,
            row: 2,
        }
    }

    fn change(column: usize, usage: u8) -> KeyChange {
        KeyChange {
            target: target(column),
            action: KeyAction::Keyboard(usage),
        }
    }

    /// A table with the given keyboard usages at row 2 of the given columns.
    fn table(entries: &[(usize, u8)]) -> KeyTable {
        let mut bytes = [0u8; TABLE_BYTES];
        for (column, usage) in entries {
            let at = (column * 6 + 2) * 4;
            bytes[at..at + 4].copy_from_slice(&[0, 0, *usage, 0]);
        }
        KeyTable::from_bytes(&bytes).unwrap()
    }

    fn pages(table: &KeyTable) -> Vec<Result<Report, TransportError>> {
        table
            .to_bytes()
            .chunks(FEATURE_REPORT_LEN)
            .map(|page| Ok(Report::from_slice(page).unwrap()))
            .collect()
    }

    /// The reply to `0x85` while `profile` is active.
    fn state(profile: u8) -> Report {
        let mut bytes = [0u8; FEATURE_REPORT_LEN];
        bytes[0] = 0x85;
        bytes[1] = profile;
        Report::from_slice(&bytes).unwrap()
    }

    /// Profile 1 is active, then the tables are read in order.
    fn script(tables: &[&KeyTable]) -> MockTransport {
        MockTransport::with_replies(
            std::iter::once(Ok(state(0))).chain(tables.iter().flat_map(|table| pages(table))),
        )
    }

    fn writes(transport: &MockTransport) -> usize {
        transport
            .sent()
            .iter()
            .filter(|report| report.as_bytes()[0] == FN_WRITE)
            .count()
    }

    fn snapshot(table: &KeyTable) -> Snapshot {
        Snapshot::new(1, vec![(TableId::Fn, table.clone())]).unwrap()
    }

    #[test]
    fn two_changes_are_each_checked_against_the_table_the_first_one_left() {
        let (t0, t1, t2) = (
            table(&[]),
            table(&[(1, 0x04)]),
            table(&[(1, 0x04), (2, 0x05)]),
        );
        let mut transport = script(&[&t0, &t1, &t1, &t2]);
        let results = apply_changes_with(
            &mut transport,
            &[change(1, 0x04), change(2, 0x05)],
            &snapshot(&t0),
            QUICK,
        );
        assert_eq!(results, [ChangeResult::Verified, ChangeResult::Verified]);
        assert_eq!(writes(&transport), 2);
    }

    #[test]
    fn a_keyboard_that_differs_from_the_expected_table_is_left_alone_for_that_key() {
        let (t0, t1) = (table(&[]), table(&[(1, 0x04)]));
        let other = table(&[(1, 0x04), (9, 0x09)]);
        let mut transport = script(&[&t0, &t1, &other]);
        let results = apply_changes_with(
            &mut transport,
            &[change(1, 0x04), change(2, 0x05), change(3, 0x06)],
            &snapshot(&t0),
            QUICK,
        );
        assert_eq!(
            results,
            [
                ChangeResult::Verified,
                ChangeResult::Refused(ApplyError::Stale),
                ChangeResult::NotAttempted
            ]
        );
        assert_eq!(writes(&transport), 1);
    }

    #[test]
    fn a_write_that_does_not_take_stops_the_batch() {
        let t0 = table(&[]);
        let mut transport = script(&[&t0, &t0, &t0]);
        let results = apply_changes_with(
            &mut transport,
            &[change(1, 0x04), change(2, 0x05)],
            &snapshot(&t0),
            QUICK,
        );
        assert!(matches!(results[0], ChangeResult::DidNotTake(_)));
        assert_eq!(results[1], ChangeResult::NotAttempted);
        assert_eq!(writes(&transport), 1);
        assert!(results[0].may_have_written());
        assert!(!results[1].may_have_written());
    }

    #[test]
    fn a_connection_lost_after_the_write_is_unknown() {
        let t0 = table(&[]);
        let mut replies = vec![Ok(state(0))];
        replies.extend(pages(&t0));
        replies.push(Err(TransportError::Disconnected));
        let mut transport = MockTransport::with_replies(replies);
        let results = apply_changes_with(&mut transport, &[change(1, 0x04)], &snapshot(&t0), QUICK);
        assert!(matches!(
            results[0],
            ChangeResult::Unknown(ApplyError::ReadBack(_))
        ));
        assert!(results[0].may_have_written());
    }

    #[test]
    fn a_key_that_already_has_the_value_sends_nothing_and_the_batch_goes_on() {
        let (t0, t1) = (table(&[(1, 0x04)]), table(&[(1, 0x04), (2, 0x05)]));
        let mut transport = script(&[&t0, &t0, &t1]);
        let results = apply_changes_with(
            &mut transport,
            &[change(1, 0x04), change(2, 0x05)],
            &snapshot(&t0),
            QUICK,
        );
        assert_eq!(results, [ChangeResult::Unchanged, ChangeResult::Verified]);
        assert_eq!(writes(&transport), 1);
    }

    #[test]
    fn restoring_checks_each_key_against_the_keyboard_as_it_is_now() {
        let (changed, back) = (table(&[(1, 0x04), (2, 0x05)]), table(&[(2, 0x05)]));
        let restored = table(&[]);
        // capture, apply read, read back for the first key; the same three for the second.
        let mut transport = script(&[&changed, &changed, &back, &back, &back, &restored]);
        let undo = [
            KeyChange {
                target: target(1),
                action: KeyAction::Unassigned,
            },
            KeyChange {
                target: target(2),
                action: KeyAction::Unassigned,
            },
        ];
        let results = restore_changes_with(&mut transport, &undo, 5, QUICK);
        assert_eq!(results, [ChangeResult::Verified, ChangeResult::Verified]);
        assert_eq!(writes(&transport), 2);
    }

    #[test]
    fn a_failed_restore_stops_and_says_so() {
        let mut transport =
            MockTransport::with_replies([Ok(state(0)), Err(TransportError::Disconnected)]);
        let results = restore_changes_with(
            &mut transport,
            &[change(1, 0x04), change(2, 0x05)],
            5,
            QUICK,
        );
        assert!(matches!(
            results[0],
            ChangeResult::Refused(ApplyError::Read(_))
        ));
        assert_eq!(results[1], ChangeResult::NotAttempted);
        assert_eq!(writes(&transport), 0);
    }

    fn base_change(profile: u8) -> KeyChange {
        KeyChange {
            target: KeyTarget {
                layer: WriteLayer::Base,
                profile,
                column: 1,
                row: 2,
            },
            action: KeyAction::Keyboard(0x04),
        }
    }

    #[test]
    fn a_change_for_a_profile_that_is_not_in_use_is_refused_and_stops_the_batch() {
        let t0 = table(&[]);
        let mut transport = MockTransport::with_replies([Ok(state(0))]);
        let results = apply_changes_with(
            &mut transport,
            &[base_change(1), base_change(0)],
            &snapshot(&t0),
            QUICK,
        );
        assert_eq!(
            results,
            [
                ChangeResult::Refused(ApplyError::NotActiveProfile {
                    wanted: 1,
                    active: 0
                }),
                ChangeResult::NotAttempted
            ]
        );
        assert_eq!(transport.sent().len(), 1);
    }

    #[test]
    fn a_restore_for_a_profile_that_is_not_in_use_is_refused_before_any_table_is_read() {
        let mut transport = MockTransport::with_replies([Ok(state(1))]);
        let results = restore_changes_with(&mut transport, &[base_change(0)], 5, QUICK);
        assert_eq!(
            results,
            [ChangeResult::Refused(ApplyError::NotActiveProfile {
                wanted: 0,
                active: 1
            })]
        );
        assert_eq!(transport.sent().len(), 1);
    }

    #[test]
    fn an_unreadable_active_profile_refuses_everything_and_sends_nothing_but_the_read() {
        let t0 = table(&[]);
        let mut transport = MockTransport::with_replies([Err(TransportError::Disconnected)]);
        let results = apply_changes_with(&mut transport, &[change(1, 0x04)], &snapshot(&t0), QUICK);
        assert!(matches!(
            results[0],
            ChangeResult::Refused(ApplyError::ActiveProfile(_))
        ));
        assert_eq!(writes(&transport), 0);
        assert_eq!(transport.sent().len(), 1);
    }

    #[test]
    fn nothing_is_read_for_an_empty_batch() {
        let mut transport = MockTransport::default();
        assert_eq!(
            apply_changes_with(&mut transport, &[], &snapshot(&table(&[])), QUICK),
            []
        );
        assert_eq!(restore_changes_with(&mut transport, &[], 5, QUICK), []);
        assert_eq!(transport.sent(), []);
    }

    /// Hardware test: writes to the connected keyboard. Opt-in: `#[ignore]` and
    /// `YUNZII_ALLOW_KEY_WRITE=1`. It uses the base-layer position (1, 4), which has no physical
    /// key on the B75 Pro, assigns A there, restores it, and checks the table is identical.
    #[test]
    #[ignore = "writes to a connected keyboard"]
    fn changes_and_restores_an_unused_base_layer_position_on_the_keyboard() {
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
        let position = KeyTarget {
            layer: WriteLayer::Base,
            profile: 0,
            column: 1,
            row: 4,
        };
        bracket(&mut transport, 0x85);
        let original = read_table(&mut transport, TableId::Base(0)).unwrap();
        if original.action(position.column, position.row) != Some(KeyAction::Unassigned) {
            bracket(&mut transport, 0x86);
            eprintln!("(1, 4) is not empty: nothing was written");
            return;
        }
        let snapshot = Snapshot::new(1, vec![(TableId::Base(0), original.clone())]).unwrap();
        let assign = [KeyChange {
            target: position,
            action: KeyAction::Keyboard(0x04),
        }];
        let undo = [KeyChange {
            target: position,
            action: KeyAction::Unassigned,
        }];
        let applied = super::apply_changes(&mut transport, &assign, &snapshot);
        let restored = super::restore_changes(&mut transport, &undo, 2);
        bracket(&mut transport, 0x86);
        assert_eq!(applied, [ChangeResult::Verified]);
        assert_eq!(restored, [ChangeResult::Verified]);
        bracket(&mut transport, 0x85);
        assert_eq!(
            read_table(&mut transport, TableId::Base(0)).unwrap(),
            original
        );
        bracket(&mut transport, 0x86);
    }
}
