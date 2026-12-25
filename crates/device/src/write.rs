//! Frames that write one key of a keymap table (commands `0x13` base layer, `0x15` Fn layer).
//!
//! Only builds frames; sending, reading back and verifying belong to the caller (ADR-0008). The
//! layout is documented in `docs/research/protocol/write-commands.md`: byte 0 is the command, byte
//! 1 the profile, byte 2 the entry index (`column * 6 + row`), byte 7 the checksum over bytes 0 to
//! 6 (the entry is **not** covered), and the 4-byte entry sits at bytes 8 to 11.
//!
//! The encoder refuses the "Reset" firmware function and every entry whose meaning is unknown:
//! the app must not be able to write what it does not understand (ADR-0004, ADR-0008).

use std::fmt;

use crate::keymap::{BASE_LAYERS, COLUMNS, FirmwareFunction, KeyAction, ROWS};
use crate::protocol::checksum;
use crate::report::{FEATURE_REPORT_LEN, Report};

const COMMAND_BASE: u8 = 0x13;
const COMMAND_FN: u8 = 0x15;
const COMMAND_PROFILE: u8 = 0x05;
const CHECKSUM_INDEX: usize = 7;
const ENTRY_INDEX: usize = 8;

/// Which layer a key write targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteLayer {
    /// A base layer (profile), command `0x13`.
    Base,
    /// The Fn layer, command `0x15`.
    Fn,
}

/// Why a key write could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    /// The profile is not `0..`[`BASE_LAYERS`].
    InvalidProfile(u8),
    /// The matrix position does not exist.
    InvalidPosition {
        /// The requested column.
        column: usize,
        /// The requested row.
        row: usize,
    },
    /// The action is the "Reset" function, which this app never writes.
    ResetRefused,
    /// The action cannot be written faithfully (unknown meaning, usage 0, or a slot that does not
    /// exist).
    NotWritable,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProfile(profile) => write!(
                f,
                "profile {profile} does not exist (the keyboard has {BASE_LAYERS})"
            ),
            Self::InvalidPosition { column, row } => {
                write!(f, "there is no key at column {column}, row {row}")
            }
            Self::ResetRefused => f.write_str("the reset function is never written"),
            Self::NotWritable => f.write_str("this key action cannot be written"),
        }
    }
}

impl std::error::Error for WriteError {}

/// Builds the frame that assigns `action` to the key at (`column`, `row`) of `profile`.
///
/// # Errors
///
/// A [`WriteError`] when the profile or position does not exist, or the action is refused or not
/// writable. Nothing is built in that case.
pub fn build_key_write(
    layer: WriteLayer,
    profile: u8,
    column: usize,
    row: usize,
    action: KeyAction,
) -> Result<Report, WriteError> {
    if profile >= BASE_LAYERS {
        return Err(WriteError::InvalidProfile(profile));
    }
    if column >= COLUMNS || row >= ROWS {
        return Err(WriteError::InvalidPosition { column, row });
    }
    if action == KeyAction::Function(FirmwareFunction::Reset) {
        return Err(WriteError::ResetRefused);
    }
    let entry = action.encode().ok_or(WriteError::NotWritable)?;
    let index = u8::try_from(column * ROWS + row)
        .map_err(|_| WriteError::InvalidPosition { column, row })?;
    Ok(frame(layer, profile, index, entry))
}

/// Builds the frame that makes `profile` (`0..`[`BASE_LAYERS`]) the keyboard's active profile
/// (command `0x05`, captured in `2026-12-24-profile-lighting-key-writes.txt`). Builds only: how to
/// read the active profile back is not known yet.
///
/// # Errors
///
/// [`WriteError::InvalidProfile`] for a profile the keyboard does not have.
pub fn build_profile_switch(profile: u8) -> Result<Report, WriteError> {
    if profile >= BASE_LAYERS {
        return Err(WriteError::InvalidProfile(profile));
    }
    let mut bytes = [0u8; FEATURE_REPORT_LEN];
    bytes[0] = COMMAND_PROFILE;
    bytes[1] = profile;
    bytes[CHECKSUM_INDEX] = checksum(&bytes[..CHECKSUM_INDEX]);
    Ok(Report::from_array(bytes))
}

fn frame(layer: WriteLayer, profile: u8, index: u8, entry: [u8; 4]) -> Report {
    let mut bytes = [0u8; FEATURE_REPORT_LEN];
    bytes[0] = match layer {
        WriteLayer::Base => COMMAND_BASE,
        WriteLayer::Fn => COMMAND_FN,
    };
    bytes[1] = profile;
    bytes[2] = index;
    bytes[CHECKSUM_INDEX] = checksum(&bytes[..CHECKSUM_INDEX]);
    bytes[ENTRY_INDEX..ENTRY_INDEX + entry.len()].copy_from_slice(&entry);
    Report::from_array(bytes)
}

#[cfg(test)]
mod tests {
    use super::{WriteError, WriteLayer, build_key_write, build_profile_switch, frame};
    use crate::keymap::{BASE_LAYERS, COLUMNS, FirmwareFunction, KeyAction, ROWS};

    const CAPTURE_DEC_24: &str = include_str!(
        "../../../docs/research/protocol/captures/2026-12-24-profile-lighting-key-writes.txt"
    );
    const CAPTURE_DEC_25: &str = include_str!(
        "../../../docs/research/protocol/captures/2026-12-25-fn-layer-function-write.txt"
    );

    /// `(request, entry)` of every captured `0x13` / `0x15` frame; the entry is padded to 4 bytes.
    fn captured_key_writes() -> Vec<([u8; 8], [u8; 4])> {
        let mut frames = Vec::new();
        for line in [CAPTURE_DEC_24, CAPTURE_DEC_25]
            .into_iter()
            .flat_map(str::lines)
            .filter(|l| !l.starts_with('#'))
        {
            let Some(text) = line.split_whitespace().nth(1) else {
                continue;
            };
            let (head, payload) = text.split_once('+').unwrap_or((text, ""));
            if !head.starts_with("13") && !head.starts_with("15") {
                continue;
            }
            let hex = |s: &str| -> Vec<u8> {
                (0..s.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                    .collect()
            };
            let mut request = [0u8; 8];
            request.copy_from_slice(&hex(head));
            let mut entry = [0u8; 4];
            let bytes = hex(payload);
            entry[..bytes.len()].copy_from_slice(&bytes);
            frames.push((request, entry));
        }
        frames
    }

    #[test]
    fn reproduces_every_captured_key_write_byte_for_byte() {
        let frames = captured_key_writes();
        assert_eq!(frames.len(), 7, "captured 0x13 and 0x15 frames");
        for (request, entry) in frames {
            let layer = if request[0] == 0x13 {
                WriteLayer::Base
            } else {
                WriteLayer::Fn
            };
            let built = frame(layer, request[1], request[2], entry);
            assert_eq!(&built.as_bytes()[..8], request.as_slice(), "{request:02x?}");
            assert_eq!(&built.as_bytes()[8..12], entry.as_slice());
            assert!(built.as_bytes()[12..].iter().all(|&b| b == 0));
        }
    }

    #[test]
    fn builds_the_captured_base_layer_reset_of_the_ins_key() {
        let built = build_key_write(WriteLayer::Base, 0, 14, 1, KeyAction::Keyboard(0x49)).unwrap();
        assert_eq!(
            &built.as_bytes()[..12],
            [0x13, 0, 0x55, 0, 0, 0, 0, 0x97, 0, 0, 0x49, 0]
        );
    }

    #[test]
    fn builds_the_captured_fn_layer_assignment_and_reset_of_q() {
        let assign = build_key_write(WriteLayer::Fn, 0, 1, 2, KeyAction::Consumer(0x6F)).unwrap();
        assert_eq!(
            &assign.as_bytes()[..12],
            [0x15, 0, 8, 0, 0, 0, 0, 0xE2, 3, 0, 0x6F, 0]
        );
        let reset = build_key_write(WriteLayer::Fn, 0, 1, 2, KeyAction::Unassigned).unwrap();
        assert_eq!(
            &reset.as_bytes()[..12],
            [0x15, 0, 8, 0, 0, 0, 0, 0xE2, 0, 0, 0, 0]
        );
    }

    #[test]
    fn positions_and_profiles_outside_the_keyboard_are_refused() {
        let write = |profile, column, row| {
            build_key_write(
                WriteLayer::Base,
                profile,
                column,
                row,
                KeyAction::Unassigned,
            )
        };
        assert_eq!(
            write(BASE_LAYERS, 0, 0),
            Err(WriteError::InvalidProfile(BASE_LAYERS))
        );
        assert_eq!(
            write(0, COLUMNS, 0),
            Err(WriteError::InvalidPosition {
                column: COLUMNS,
                row: 0
            })
        );
        assert_eq!(
            write(0, 0, ROWS),
            Err(WriteError::InvalidPosition {
                column: 0,
                row: ROWS
            })
        );
        assert_eq!(
            write(0, usize::MAX, usize::MAX),
            Err(WriteError::InvalidPosition {
                column: usize::MAX,
                row: usize::MAX
            })
        );
        assert!(write(BASE_LAYERS - 1, COLUMNS - 1, ROWS - 1).is_ok());
    }

    #[test]
    fn the_reset_function_is_never_written() {
        for layer in [WriteLayer::Base, WriteLayer::Fn] {
            assert_eq!(
                build_key_write(layer, 0, 0, 0, KeyAction::Function(FirmwareFunction::Reset)),
                Err(WriteError::ResetRefused)
            );
        }
    }

    #[test]
    fn actions_that_cannot_be_written_faithfully_are_refused() {
        for action in [
            KeyAction::Special {
                kind: 0x0A,
                data: [0x18, 0, 0],
            },
            KeyAction::Unknown([7, 0, 0, 0]),
            KeyAction::Keyboard(0),
            KeyAction::Function(FirmwareFunction::Bluetooth(0)),
            KeyAction::Function(FirmwareFunction::Bluetooth(4)),
        ] {
            assert_eq!(
                build_key_write(WriteLayer::Fn, 0, 0, 0, action),
                Err(WriteError::NotWritable),
                "{action:?}"
            );
        }
    }

    #[test]
    fn every_writable_action_reads_back_as_itself() {
        use FirmwareFunction as F;
        let actions = [
            KeyAction::Unassigned,
            KeyAction::Keyboard(0x04),
            KeyAction::Keyboard(0xE0),
            KeyAction::Consumer(0x00E9),
            KeyAction::Consumer(0x0194),
            KeyAction::Function(F::Fn),
            KeyAction::Function(F::WinLock),
            KeyAction::Function(F::SwitchToMacos),
            KeyAction::Function(F::LightingModeLoop),
            KeyAction::Function(F::Color),
            KeyAction::Function(F::Bluetooth(1)),
            KeyAction::Function(F::Bluetooth(3)),
            KeyAction::Function(F::Wireless24G),
        ];
        for action in actions {
            let entry = action.encode().expect("writable");
            assert_eq!(KeyAction::decode(entry), action, "{action:?}");
        }
    }

    #[test]
    fn reproduces_the_captured_profile_switches_byte_for_byte() {
        let captured = [
            (1, [0x05, 0x01, 0, 0, 0, 0, 0, 0xF9]),
            (2, [0x05, 0x02, 0, 0, 0, 0, 0, 0xF8]),
            (0, [0x05, 0x00, 0, 0, 0, 0, 0, 0xFA]),
        ];
        for (profile, expected) in captured {
            let built = build_profile_switch(profile).unwrap();
            assert_eq!(&built.as_bytes()[..8], expected.as_slice());
            assert!(built.as_bytes()[8..].iter().all(|&b| b == 0));
        }
    }

    #[test]
    fn refuses_a_profile_the_keyboard_does_not_have() {
        assert_eq!(
            build_profile_switch(BASE_LAYERS).map(|_| ()),
            Err(WriteError::InvalidProfile(BASE_LAYERS))
        );
    }
}
