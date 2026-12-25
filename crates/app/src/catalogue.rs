//! Names for the entries the app lets the user assign (ADR-0009): keyboard-page keys and the
//! media usages decoded from the keymap tables. An entry that is not here has no name and is
//! shown by its raw meaning and locked.

use yunzii_device::KeyAction;

/// Where the picker lists an entry (UX 0004 Option A).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Letters,
    Numbers,
    Symbols,
    /// Editing and navigation keys.
    Navigation,
    Modifiers,
    FKeys,
    Media,
}

impl Group {
    /// Every group, in the order the picker shows them.
    pub const ALL: [Self; 7] = [
        Self::Letters,
        Self::Numbers,
        Self::Symbols,
        Self::Navigation,
        Self::Modifiers,
        Self::FKeys,
        Self::Media,
    ];

    /// Title above the group's buttons.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Letters => "Letters",
            Self::Numbers => "Numbers",
            Self::Symbols => "Symbols",
            Self::Navigation => "Editing and navigation",
            Self::Modifiers => "Modifiers",
            Self::FKeys => "F keys",
            Self::Media => "Media",
        }
    }

    /// Which picker tab lists the group.
    pub const fn tab(self) -> Tab {
        match self {
            Self::Media => Tab::Media,
            _ => Tab::Keys,
        }
    }
}

/// The picker's tabs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Keys,
    Media,
}

/// One assignable entry.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub name: &'static str,
    pub group: Group,
    pub action: KeyAction,
}

/// Every assignable entry, grouped in the order the picker shows them.
const ENTRIES: &[Entry] = &[
    Entry {
        name: "A",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x04),
    },
    Entry {
        name: "B",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x05),
    },
    Entry {
        name: "C",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x06),
    },
    Entry {
        name: "D",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x07),
    },
    Entry {
        name: "E",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x08),
    },
    Entry {
        name: "F",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x09),
    },
    Entry {
        name: "G",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x0a),
    },
    Entry {
        name: "H",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x0b),
    },
    Entry {
        name: "I",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x0c),
    },
    Entry {
        name: "J",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x0d),
    },
    Entry {
        name: "K",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x0e),
    },
    Entry {
        name: "L",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x0f),
    },
    Entry {
        name: "M",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x10),
    },
    Entry {
        name: "N",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x11),
    },
    Entry {
        name: "O",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x12),
    },
    Entry {
        name: "P",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x13),
    },
    Entry {
        name: "Q",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x14),
    },
    Entry {
        name: "R",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x15),
    },
    Entry {
        name: "S",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x16),
    },
    Entry {
        name: "T",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x17),
    },
    Entry {
        name: "U",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x18),
    },
    Entry {
        name: "V",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x19),
    },
    Entry {
        name: "W",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x1a),
    },
    Entry {
        name: "X",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x1b),
    },
    Entry {
        name: "Y",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x1c),
    },
    Entry {
        name: "Z",
        group: Group::Letters,
        action: KeyAction::Keyboard(0x1d),
    },
    Entry {
        name: "1",
        group: Group::Numbers,
        action: KeyAction::Keyboard(0x1e),
    },
    Entry {
        name: "2",
        group: Group::Numbers,
        action: KeyAction::Keyboard(0x1f),
    },
    Entry {
        name: "3",
        group: Group::Numbers,
        action: KeyAction::Keyboard(0x20),
    },
    Entry {
        name: "4",
        group: Group::Numbers,
        action: KeyAction::Keyboard(0x21),
    },
    Entry {
        name: "5",
        group: Group::Numbers,
        action: KeyAction::Keyboard(0x22),
    },
    Entry {
        name: "6",
        group: Group::Numbers,
        action: KeyAction::Keyboard(0x23),
    },
    Entry {
        name: "7",
        group: Group::Numbers,
        action: KeyAction::Keyboard(0x24),
    },
    Entry {
        name: "8",
        group: Group::Numbers,
        action: KeyAction::Keyboard(0x25),
    },
    Entry {
        name: "9",
        group: Group::Numbers,
        action: KeyAction::Keyboard(0x26),
    },
    Entry {
        name: "0",
        group: Group::Numbers,
        action: KeyAction::Keyboard(0x27),
    },
    Entry {
        name: "Enter",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x28),
    },
    Entry {
        name: "Esc",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x29),
    },
    Entry {
        name: "Backspace",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x2a),
    },
    Entry {
        name: "Tab",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x2b),
    },
    Entry {
        name: "Space",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x2c),
    },
    Entry {
        name: "-",
        group: Group::Symbols,
        action: KeyAction::Keyboard(0x2d),
    },
    Entry {
        name: "=",
        group: Group::Symbols,
        action: KeyAction::Keyboard(0x2e),
    },
    Entry {
        name: "[",
        group: Group::Symbols,
        action: KeyAction::Keyboard(0x2f),
    },
    Entry {
        name: "]",
        group: Group::Symbols,
        action: KeyAction::Keyboard(0x30),
    },
    Entry {
        name: "\\",
        group: Group::Symbols,
        action: KeyAction::Keyboard(0x31),
    },
    Entry {
        name: ";",
        group: Group::Symbols,
        action: KeyAction::Keyboard(0x33),
    },
    Entry {
        name: "'",
        group: Group::Symbols,
        action: KeyAction::Keyboard(0x34),
    },
    Entry {
        name: "`",
        group: Group::Symbols,
        action: KeyAction::Keyboard(0x35),
    },
    Entry {
        name: ",",
        group: Group::Symbols,
        action: KeyAction::Keyboard(0x36),
    },
    Entry {
        name: ".",
        group: Group::Symbols,
        action: KeyAction::Keyboard(0x37),
    },
    Entry {
        name: "/",
        group: Group::Symbols,
        action: KeyAction::Keyboard(0x38),
    },
    Entry {
        name: "Caps",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x39),
    },
    Entry {
        name: "PrtSc",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x46),
    },
    Entry {
        name: "Scroll Lock",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x47),
    },
    Entry {
        name: "Pause",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x48),
    },
    Entry {
        name: "Ins",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x49),
    },
    Entry {
        name: "Home",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x4a),
    },
    Entry {
        name: "PgUp",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x4b),
    },
    Entry {
        name: "Del",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x4c),
    },
    Entry {
        name: "End",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x4d),
    },
    Entry {
        name: "PgDn",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x4e),
    },
    Entry {
        name: "→",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x4f),
    },
    Entry {
        name: "←",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x50),
    },
    Entry {
        name: "↓",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x51),
    },
    Entry {
        name: "↑",
        group: Group::Navigation,
        action: KeyAction::Keyboard(0x52),
    },
    Entry {
        name: "Left Ctrl",
        group: Group::Modifiers,
        action: KeyAction::Keyboard(0xe0),
    },
    Entry {
        name: "Left Shift",
        group: Group::Modifiers,
        action: KeyAction::Keyboard(0xe1),
    },
    Entry {
        name: "Left Alt",
        group: Group::Modifiers,
        action: KeyAction::Keyboard(0xe2),
    },
    Entry {
        name: "Left Win",
        group: Group::Modifiers,
        action: KeyAction::Keyboard(0xe3),
    },
    Entry {
        name: "Right Ctrl",
        group: Group::Modifiers,
        action: KeyAction::Keyboard(0xe4),
    },
    Entry {
        name: "Right Shift",
        group: Group::Modifiers,
        action: KeyAction::Keyboard(0xe5),
    },
    Entry {
        name: "Right Alt",
        group: Group::Modifiers,
        action: KeyAction::Keyboard(0xe6),
    },
    Entry {
        name: "Right Win",
        group: Group::Modifiers,
        action: KeyAction::Keyboard(0xe7),
    },
    Entry {
        name: "F1",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x3a),
    },
    Entry {
        name: "F2",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x3b),
    },
    Entry {
        name: "F3",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x3c),
    },
    Entry {
        name: "F4",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x3d),
    },
    Entry {
        name: "F5",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x3e),
    },
    Entry {
        name: "F6",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x3f),
    },
    Entry {
        name: "F7",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x40),
    },
    Entry {
        name: "F8",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x41),
    },
    Entry {
        name: "F9",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x42),
    },
    Entry {
        name: "F10",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x43),
    },
    Entry {
        name: "F11",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x44),
    },
    Entry {
        name: "F12",
        group: Group::FKeys,
        action: KeyAction::Keyboard(0x45),
    },
    Entry {
        name: "My Computer",
        group: Group::Media,
        action: KeyAction::Consumer(0x0194),
    },
    Entry {
        name: "Browser home",
        group: Group::Media,
        action: KeyAction::Consumer(0x0223),
    },
    Entry {
        name: "Calculator",
        group: Group::Media,
        action: KeyAction::Consumer(0x0192),
    },
    Entry {
        name: "Media player",
        group: Group::Media,
        action: KeyAction::Consumer(0x0183),
    },
    Entry {
        name: "Previous track",
        group: Group::Media,
        action: KeyAction::Consumer(0x00b6),
    },
    Entry {
        name: "Next track",
        group: Group::Media,
        action: KeyAction::Consumer(0x00b5),
    },
    Entry {
        name: "Play/Pause",
        group: Group::Media,
        action: KeyAction::Consumer(0x00cd),
    },
    Entry {
        name: "Stop",
        group: Group::Media,
        action: KeyAction::Consumer(0x00b7),
    },
    Entry {
        name: "Mute",
        group: Group::Media,
        action: KeyAction::Consumer(0x00e2),
    },
    Entry {
        name: "Volume down",
        group: Group::Media,
        action: KeyAction::Consumer(0x00ea),
    },
    Entry {
        name: "Volume up",
        group: Group::Media,
        action: KeyAction::Consumer(0x00e9),
    },
    Entry {
        name: "Mail",
        group: Group::Media,
        action: KeyAction::Consumer(0x018a),
    },
];

/// The display name of an entry, if it is in the catalogue.
pub fn name_of(action: KeyAction) -> Option<&'static str> {
    ENTRIES
        .iter()
        .find(|entry| entry.action == action)
        .map(|entry| entry.name)
}

/// The entries of a tab whose name contains `query` (ignoring case), in picker order.
pub fn matching(tab: Tab, query: &str) -> impl Iterator<Item = &'static Entry> {
    let query = query.trim().to_lowercase();
    ENTRIES
        .iter()
        .filter(move |entry| entry.group.tab() == tab && entry.name.to_lowercase().contains(&query))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use yunzii_device::{FirmwareFunction, KeyAction};

    use super::{ENTRIES, Entry, Group, Tab, matching, name_of};
    use crate::keyboard::layout;
    use crate::testdata::captured_base_table;

    #[test]
    fn every_name_maps_back_to_its_entry_and_survives_encoding() {
        for Entry { name, action, .. } in ENTRIES {
            assert_eq!(name_of(*action), Some(*name));
            let raw = action
                .encode()
                .unwrap_or_else(|| panic!("{name} cannot be encoded"));
            assert_eq!(KeyAction::decode(raw), *action, "{name}");
        }
    }

    #[test]
    fn names_and_entries_are_unique() {
        let names: HashSet<_> = ENTRIES.iter().map(|entry| entry.name).collect();
        assert_eq!(names.len(), ENTRIES.len());
        for (i, a) in ENTRIES.iter().enumerate() {
            assert!(
                ENTRIES[i + 1..].iter().all(|b| a.action != b.action),
                "{:?} twice",
                a.action
            );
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

    #[test]
    fn every_entry_is_in_a_listed_group_and_media_has_its_own_tab() {
        for entry in ENTRIES {
            assert!(Group::ALL.contains(&entry.group), "{}", entry.name);
            let is_media = matches!(entry.action, KeyAction::Consumer(_));
            assert_eq!(entry.group.tab() == Tab::Media, is_media, "{}", entry.name);
        }
    }

    #[test]
    fn matching_filters_a_tab_by_name_ignoring_case_and_spaces_around() {
        assert_eq!(matching(Tab::Keys, "").count(), 98 - 12);
        assert_eq!(matching(Tab::Media, "").count(), 12);
        let names: Vec<_> = matching(Tab::Media, "  VOLUME ").map(|e| e.name).collect();
        assert_eq!(names, ["Volume down", "Volume up"]);
        assert_eq!(matching(Tab::Keys, "volume").count(), 0);
        assert_eq!(matching(Tab::Keys, "q").map(|e| e.name).next(), Some("Q"));
    }
}
