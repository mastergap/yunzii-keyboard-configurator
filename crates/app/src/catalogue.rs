//! Names for the entries the app lets the user assign (ADR-0009): keyboard-page keys and the
//! media usages decoded from the keymap tables. An entry that is not here has no name and is
//! shown by its raw meaning and locked.

use yunzii_device::KeyAction;

/// Every assignable entry with its display name.
const ENTRIES: &[(&str, KeyAction)] = &[
    ("A", KeyAction::Keyboard(0x04)),
    ("B", KeyAction::Keyboard(0x05)),
    ("C", KeyAction::Keyboard(0x06)),
    ("D", KeyAction::Keyboard(0x07)),
    ("E", KeyAction::Keyboard(0x08)),
    ("F", KeyAction::Keyboard(0x09)),
    ("G", KeyAction::Keyboard(0x0a)),
    ("H", KeyAction::Keyboard(0x0b)),
    ("I", KeyAction::Keyboard(0x0c)),
    ("J", KeyAction::Keyboard(0x0d)),
    ("K", KeyAction::Keyboard(0x0e)),
    ("L", KeyAction::Keyboard(0x0f)),
    ("M", KeyAction::Keyboard(0x10)),
    ("N", KeyAction::Keyboard(0x11)),
    ("O", KeyAction::Keyboard(0x12)),
    ("P", KeyAction::Keyboard(0x13)),
    ("Q", KeyAction::Keyboard(0x14)),
    ("R", KeyAction::Keyboard(0x15)),
    ("S", KeyAction::Keyboard(0x16)),
    ("T", KeyAction::Keyboard(0x17)),
    ("U", KeyAction::Keyboard(0x18)),
    ("V", KeyAction::Keyboard(0x19)),
    ("W", KeyAction::Keyboard(0x1a)),
    ("X", KeyAction::Keyboard(0x1b)),
    ("Y", KeyAction::Keyboard(0x1c)),
    ("Z", KeyAction::Keyboard(0x1d)),
    ("1", KeyAction::Keyboard(0x1e)),
    ("2", KeyAction::Keyboard(0x1f)),
    ("3", KeyAction::Keyboard(0x20)),
    ("4", KeyAction::Keyboard(0x21)),
    ("5", KeyAction::Keyboard(0x22)),
    ("6", KeyAction::Keyboard(0x23)),
    ("7", KeyAction::Keyboard(0x24)),
    ("8", KeyAction::Keyboard(0x25)),
    ("9", KeyAction::Keyboard(0x26)),
    ("0", KeyAction::Keyboard(0x27)),
    ("Enter", KeyAction::Keyboard(0x28)),
    ("Esc", KeyAction::Keyboard(0x29)),
    ("Backspace", KeyAction::Keyboard(0x2a)),
    ("Tab", KeyAction::Keyboard(0x2b)),
    ("Space", KeyAction::Keyboard(0x2c)),
    ("-", KeyAction::Keyboard(0x2d)),
    ("=", KeyAction::Keyboard(0x2e)),
    ("[", KeyAction::Keyboard(0x2f)),
    ("]", KeyAction::Keyboard(0x30)),
    ("\\", KeyAction::Keyboard(0x31)),
    (";", KeyAction::Keyboard(0x33)),
    ("'", KeyAction::Keyboard(0x34)),
    ("`", KeyAction::Keyboard(0x35)),
    (",", KeyAction::Keyboard(0x36)),
    (".", KeyAction::Keyboard(0x37)),
    ("/", KeyAction::Keyboard(0x38)),
    ("Caps", KeyAction::Keyboard(0x39)),
    ("PrtSc", KeyAction::Keyboard(0x46)),
    ("Scroll Lock", KeyAction::Keyboard(0x47)),
    ("Pause", KeyAction::Keyboard(0x48)),
    ("Ins", KeyAction::Keyboard(0x49)),
    ("Home", KeyAction::Keyboard(0x4a)),
    ("PgUp", KeyAction::Keyboard(0x4b)),
    ("Del", KeyAction::Keyboard(0x4c)),
    ("End", KeyAction::Keyboard(0x4d)),
    ("PgDn", KeyAction::Keyboard(0x4e)),
    ("→", KeyAction::Keyboard(0x4f)),
    ("←", KeyAction::Keyboard(0x50)),
    ("↓", KeyAction::Keyboard(0x51)),
    ("↑", KeyAction::Keyboard(0x52)),
    ("Left Ctrl", KeyAction::Keyboard(0xe0)),
    ("Left Shift", KeyAction::Keyboard(0xe1)),
    ("Left Alt", KeyAction::Keyboard(0xe2)),
    ("Left Win", KeyAction::Keyboard(0xe3)),
    ("Right Ctrl", KeyAction::Keyboard(0xe4)),
    ("Right Shift", KeyAction::Keyboard(0xe5)),
    ("Right Alt", KeyAction::Keyboard(0xe6)),
    ("Right Win", KeyAction::Keyboard(0xe7)),
    ("F1", KeyAction::Keyboard(0x3a)),
    ("F2", KeyAction::Keyboard(0x3b)),
    ("F3", KeyAction::Keyboard(0x3c)),
    ("F4", KeyAction::Keyboard(0x3d)),
    ("F5", KeyAction::Keyboard(0x3e)),
    ("F6", KeyAction::Keyboard(0x3f)),
    ("F7", KeyAction::Keyboard(0x40)),
    ("F8", KeyAction::Keyboard(0x41)),
    ("F9", KeyAction::Keyboard(0x42)),
    ("F10", KeyAction::Keyboard(0x43)),
    ("F11", KeyAction::Keyboard(0x44)),
    ("F12", KeyAction::Keyboard(0x45)),
    ("My Computer", KeyAction::Consumer(0x0194)),
    ("Browser home", KeyAction::Consumer(0x0223)),
    ("Calculator", KeyAction::Consumer(0x0192)),
    ("Media player", KeyAction::Consumer(0x0183)),
    ("Previous track", KeyAction::Consumer(0x00b6)),
    ("Next track", KeyAction::Consumer(0x00b5)),
    ("Play/Pause", KeyAction::Consumer(0x00cd)),
    ("Stop", KeyAction::Consumer(0x00b7)),
    ("Mute", KeyAction::Consumer(0x00e2)),
    ("Volume down", KeyAction::Consumer(0x00ea)),
    ("Volume up", KeyAction::Consumer(0x00e9)),
    ("Mail", KeyAction::Consumer(0x018a)),
];

/// The display name of an entry, if it is in the catalogue.
pub fn name_of(action: KeyAction) -> Option<&'static str> {
    ENTRIES
        .iter()
        .find(|(_, candidate)| *candidate == action)
        .map(|(name, _)| *name)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use yunzii_device::{FirmwareFunction, KeyAction};

    use super::{ENTRIES, name_of};
    use crate::keyboard::layout;
    use crate::testdata::captured_base_table;

    #[test]
    fn every_name_maps_back_to_its_entry_and_survives_encoding() {
        for (name, action) in ENTRIES {
            assert_eq!(name_of(*action), Some(*name));
            let raw = action
                .encode()
                .unwrap_or_else(|| panic!("{name} cannot be encoded"));
            assert_eq!(KeyAction::decode(raw), *action, "{name}");
        }
    }

    #[test]
    fn names_and_entries_are_unique() {
        let names: HashSet<_> = ENTRIES.iter().map(|(name, _)| *name).collect();
        assert_eq!(names.len(), ENTRIES.len());
        for (i, (_, a)) in ENTRIES.iter().enumerate() {
            assert!(ENTRIES[i + 1..].iter().all(|(_, b)| a != b), "{a:?} twice");
        }
    }

    #[test]
    fn entries_outside_the_catalogue_have_no_name() {
        for action in [
            KeyAction::Unassigned,
            KeyAction::Function(FirmwareFunction::Fn),
            KeyAction::Special {
                kind: 0x0A,
                data: [0x18, 0, 0],
            },
            KeyAction::Unknown([1, 2, 3, 4]),
            KeyAction::Keyboard(0xFF),
        ] {
            assert_eq!(name_of(action), None, "{action:?}");
        }
    }

    #[test]
    fn every_plain_key_of_the_captured_board_has_a_name() {
        let table = captured_base_table();
        for key in layout()
            .iter()
            .filter(|key| !matches!(key.id, "Fn" | "Knob"))
        {
            let action = table
                .action(usize::from(key.column), usize::from(key.row))
                .unwrap();
            assert!(name_of(action).is_some(), "{} holds {action:?}", key.id);
        }
    }
}
