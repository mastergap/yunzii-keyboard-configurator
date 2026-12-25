//! Changing the lighting state: read, check against the snapshot, write, read back, compare
//! (ADR-0012, the same rules as a key change in ADR-0008).
//!
//! Nothing is sent when the keyboard no longer matches what the app read, or when it already has
//! the wanted state. After the write the state is read again until it matches, and all seven bytes
//! are compared, so a write that changed a byte nobody asked for is noticed too.

use std::fmt;

use crate::apply::{READ_BACK, ReadBack};
use crate::lighting::{LightingError, LightingState, build_lighting_write, read_lighting};
use crate::snapshot::Snapshot;
use crate::transport::{Transport, TransportError};

/// How a lighting change ended, when nothing went wrong on the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightingWriteOutcome {
    /// The keyboard already had that state: nothing was sent.
    Unchanged,
    /// Written, read back, and all seven bytes are as wanted.
    Verified,
    /// Written, but the read-back never matched. Restore from the snapshot.
    DidNotTake {
        /// The state the keyboard reported last.
        actual: LightingState,
    },
}

/// Why a lighting change was not completed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightingApplyError {
    /// The snapshot does not contain a lighting state (nothing was sent).
    NotInSnapshot,
    /// Reading the state before the write failed (nothing was sent).
    Read(LightingError),
    /// The keyboard no longer matches what the app read (nothing was sent).
    Stale,
    /// Sending the write failed; the keyboard may or may not have changed.
    Write(TransportError),
    /// Reading back after the write failed; the keyboard may or may not have changed.
    ReadBack(LightingError),
}

impl fmt::Display for LightingApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInSnapshot => f.write_str("the snapshot does not contain the lighting state"),
            Self::Read(error) => write!(f, "reading the lighting failed: {error}"),
            Self::Stale => f.write_str("the lighting changed since it was read"),
            Self::Write(error) => write!(f, "sending the lighting change failed: {error}"),
            Self::ReadBack(error) => write!(f, "checking the lighting change failed: {error}"),
        }
    }
}

impl std::error::Error for LightingApplyError {}

/// Sets the lighting to `wanted`, checked against `snapshot` (taken, and saved, by the caller
/// before this call).
///
/// # Errors
///
/// A [`LightingApplyError`]. Everything before [`LightingApplyError::Write`] guarantees that
/// nothing was sent.
pub fn apply_lighting<T: Transport + ?Sized>(
    transport: &mut T,
    wanted: &LightingState,
    snapshot: &Snapshot,
) -> Result<LightingWriteOutcome, LightingApplyError> {
    let saved = snapshot
        .lighting()
        .ok_or(LightingApplyError::NotInSnapshot)?;
    write_checked(transport, *saved, *wanted, READ_BACK)
}

/// Puts the lighting back to what `snapshot` holds, when the keyboard still has `applied` (what
/// the app wrote).
///
/// # Errors
///
/// A [`LightingApplyError`], as for [`apply_lighting`]; [`LightingApplyError::Stale`] when the
/// keyboard has something other than `applied`.
pub fn restore_lighting<T: Transport + ?Sized>(
    transport: &mut T,
    applied: &LightingState,
    snapshot: &Snapshot,
) -> Result<LightingWriteOutcome, LightingApplyError> {
    let saved = snapshot
        .lighting()
        .ok_or(LightingApplyError::NotInSnapshot)?;
    write_checked(transport, *applied, *saved, READ_BACK)
}

/// Writes `wanted` when the keyboard still has `expected`, then reads back.
fn write_checked<T: Transport + ?Sized>(
    transport: &mut T,
    expected: LightingState,
    wanted: LightingState,
    read_back: ReadBack,
) -> Result<LightingWriteOutcome, LightingApplyError> {
    let live = read_lighting(transport).map_err(LightingApplyError::Read)?;
    if live == wanted {
        return Ok(LightingWriteOutcome::Unchanged);
    }
    if live != expected {
        return Err(LightingApplyError::Stale);
    }
    transport
        .send_feature_report(&build_lighting_write(&wanted))
        .map_err(LightingApplyError::Write)?;
    let mut actual = live;
    for _ in 0..read_back.attempts.max(1) {
        std::thread::sleep(read_back.delay);
        actual = read_lighting(transport).map_err(LightingApplyError::ReadBack)?;
        if actual == wanted {
            return Ok(LightingWriteOutcome::Verified);
        }
    }
    Ok(LightingWriteOutcome::DidNotTake { actual })
}

#[cfg(test)]
mod tests {
    use super::{
        LightingApplyError, LightingWriteOutcome, ReadBack, apply_lighting, restore_lighting,
        write_checked,
    };
    use crate::keymap::{KeyTable, TABLE_BYTES, TableId};
    use crate::lighting::{LightingError, LightingState};
    use crate::report::{FEATURE_REPORT_LEN, Report};
    use crate::snapshot::Snapshot;
    use crate::transport::{MockTransport, TransportError};
    use std::time::Duration;

    const NOW: ReadBack = ReadBack {
        attempts: 3,
        delay: Duration::ZERO,
    };

    fn reply(data: [u8; 7]) -> Report {
        let mut bytes = [0u8; FEATURE_REPORT_LEN];
        bytes[0] = 0x87;
        bytes[1..8].copy_from_slice(&data);
        Report::from_array(bytes)
    }

    const ORIGINAL: [u8; 7] = [0x0B, 0x04, 0x04, 0x11, 0xB0, 0x56, 0x03];
    const DIMMER: [u8; 7] = [0x0B, 0x04, 0x03, 0x11, 0xB0, 0x56, 0x03];

    fn state(data: [u8; 7]) -> LightingState {
        LightingState::from_reply(&reply(data)).unwrap()
    }

    fn mock(replies: &[[u8; 7]]) -> MockTransport {
        MockTransport::with_replies(replies.iter().map(|data| Ok(reply(*data))))
    }

    fn writes(transport: &MockTransport) -> usize {
        transport
            .sent()
            .iter()
            .filter(|frame| frame.as_bytes()[0] == 0x07)
            .count()
    }

    #[test]
    fn a_matching_keyboard_is_written_and_read_back() {
        let mut transport = mock(&[ORIGINAL, ORIGINAL, DIMMER]);
        let outcome = write_checked(&mut transport, state(ORIGINAL), state(DIMMER), NOW);
        assert_eq!(outcome, Ok(LightingWriteOutcome::Verified));
        assert_eq!(writes(&transport), 1);
        assert_eq!(&transport.sent()[1].as_bytes()[1..8], &DIMMER);
    }

    #[test]
    fn the_write_is_polled_until_it_shows_up() {
        let mut transport = mock(&[ORIGINAL, ORIGINAL, ORIGINAL, DIMMER]);
        let outcome = write_checked(&mut transport, state(ORIGINAL), state(DIMMER), NOW);
        assert_eq!(outcome, Ok(LightingWriteOutcome::Verified));
    }

    #[test]
    fn a_write_that_never_shows_up_is_reported_with_what_the_keyboard_has() {
        let other = [0x0B, 0x04, 0x02, 0x11, 0xB0, 0x56, 0x03];
        let mut transport = mock(&[ORIGINAL, ORIGINAL, other, other]);
        let outcome = write_checked(&mut transport, state(ORIGINAL), state(DIMMER), NOW);
        assert_eq!(
            outcome,
            Ok(LightingWriteOutcome::DidNotTake {
                actual: state(other)
            })
        );
    }

    #[test]
    fn a_state_that_is_already_wanted_sends_nothing() {
        let mut transport = mock(&[DIMMER]);
        let outcome = write_checked(&mut transport, state(ORIGINAL), state(DIMMER), NOW);
        assert_eq!(outcome, Ok(LightingWriteOutcome::Unchanged));
        assert_eq!(writes(&transport), 0);
    }

    #[test]
    fn a_keyboard_that_changed_since_it_was_read_is_left_alone() {
        let other = [0x04, 0x01, 0x02, 0x00, 0x01, 0x02, 0x03];
        let mut transport = mock(&[other]);
        let outcome = write_checked(&mut transport, state(ORIGINAL), state(DIMMER), NOW);
        assert_eq!(outcome, Err(LightingApplyError::Stale));
        assert_eq!(writes(&transport), 0);
    }

    #[test]
    fn failures_before_and_after_the_write_are_told_apart() {
        let mut transport = MockTransport::with_replies([Err(TransportError::Disconnected)]);
        let outcome = write_checked(&mut transport, state(ORIGINAL), state(DIMMER), NOW);
        assert!(matches!(
            outcome,
            Err(LightingApplyError::Read(LightingError::Transport(_)))
        ));
        assert_eq!(writes(&transport), 0);

        let mut transport =
            MockTransport::with_replies([Ok(reply(ORIGINAL)), Err(TransportError::Disconnected)]);
        let outcome = write_checked(&mut transport, state(ORIGINAL), state(DIMMER), NOW);
        assert!(matches!(outcome, Err(LightingApplyError::ReadBack(_))));
        assert_eq!(writes(&transport), 1);
    }

    #[test]
    fn a_snapshot_without_lighting_stops_both_paths_before_anything_is_sent() {
        let keys_only = Snapshot::new(
            1,
            vec![(
                TableId::Fn,
                KeyTable::from_bytes(&[0u8; TABLE_BYTES]).unwrap(),
            )],
        )
        .unwrap();
        let mut transport = mock(&[]);
        assert_eq!(
            apply_lighting(&mut transport, &state(DIMMER), &keys_only),
            Err(LightingApplyError::NotInSnapshot)
        );
        assert_eq!(
            restore_lighting(&mut transport, &state(DIMMER), &keys_only),
            Err(LightingApplyError::NotInSnapshot)
        );
        assert_eq!(transport.sent(), []);
    }

    #[test]
    fn restoring_writes_the_snapshot_back_only_over_what_was_applied() {
        let snapshot = Snapshot::of_lighting(1, state(ORIGINAL));
        let mut transport = mock(&[DIMMER, ORIGINAL]);
        let outcome = restore_lighting(&mut transport, &state(DIMMER), &snapshot);
        assert_eq!(outcome, Ok(LightingWriteOutcome::Verified));
        assert_eq!(&transport.sent()[1].as_bytes()[1..8], &ORIGINAL);

        let mut transport = mock(&[[0x04, 0x01, 0x02, 0x00, 0x01, 0x02, 0x03]]);
        let outcome = restore_lighting(&mut transport, &state(DIMMER), &snapshot);
        assert_eq!(outcome, Err(LightingApplyError::Stale));
        assert_eq!(writes(&transport), 0);
    }

    /// Hardware test: changes the brightness by one step, checks it, and puts the original seven
    /// bytes back. **Writes to the keyboard.** Needs `YUNZII_ALLOW_LIGHTING_WRITE=1` and a
    /// connected Yunzii B75 Pro; otherwise it stops without writing. The restore is always
    /// attempted. Run it only with the maintainer present:
    /// `YUNZII_ALLOW_LIGHTING_WRITE=1 cargo test -p yunzii-device lighting_write -- --ignored --nocapture`.
    #[test]
    #[ignore = "hardware test: writes to a connected Yunzii B75 Pro"]
    fn changes_the_brightness_one_step_and_restores_it_on_the_keyboard() {
        use crate::lighting::read_lighting;
        use crate::{
            HidApiTransport, Transport, build_request, enumerate_hid_devices,
            select_config_interface,
        };

        if std::env::var_os("YUNZII_ALLOW_LIGHTING_WRITE").is_none_or(|v| v != "1") {
            eprintln!("YUNZII_ALLOW_LIGHTING_WRITE=1 is not set: nothing was written");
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
        let original = read_lighting(&mut transport).unwrap();
        let step = if original.brightness() > 0 {
            original.brightness() - 1
        } else {
            1
        };
        let changed = original.with_brightness(step).unwrap();
        let snapshot = Snapshot::of_lighting(1, original);
        let applied = apply_lighting(&mut transport, &changed, &snapshot);
        let restored = restore_lighting(&mut transport, &changed, &snapshot);
        let after = read_lighting(&mut transport);
        bracket(&mut transport, 0x86);
        eprintln!(
            "brightness {} -> {step}: applied {applied:?}, restored {restored:?}",
            original.brightness()
        );
        assert_eq!(applied, Ok(LightingWriteOutcome::Verified));
        assert_eq!(restored, Ok(LightingWriteOutcome::Verified));
        assert_eq!(after, Ok(original));
    }
}
