//! What the Fn layer overview shows for a key (ADR-0011, UX 0006 Option A): its kind and a
//! short caption. Display only, from the keymap that was read and the unsaved edits.

use yunzii_device::{FirmwareFunction, KeyAction, WriteLayer};

use crate::assignments::is_locked;
use crate::catalogue::name_of;
use crate::keyboard::Key;

/// What kind of entry a key holds on a layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A named key or media function the app can change.
    Yours,
    /// A firmware function, or an entry the app has no name for: shown, never changed.
    BuiltIn,
    /// Nothing is assigned.
    Unassigned,
}

/// How a key is drawn in the overview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overview {
    pub kind: Kind,
    pub caption: Option<&'static str>,
}

/// The overview of `key` on `layer` when it does `action`.
pub fn overview(key: &Key, layer: WriteLayer, action: KeyAction) -> Overview {
    let kind = if action == KeyAction::Unassigned {
        Kind::Unassigned
    } else if is_locked(key, layer, action) {
        Kind::BuiltIn
    } else {
        Kind::Yours
    };
    Overview {
        kind,
        caption: caption(action),
    }
}

/// A short name for `action`, or `None` when nothing is assigned. An entry without a short name
/// is called "Built-in".
pub fn caption(action: KeyAction) -> Option<&'static str> {
    match action {
        KeyAction::Unassigned => None,
        KeyAction::Function(function) => Some(function_caption(function)),
        KeyAction::Special { .. } | KeyAction::Unknown(_) => Some("Built-in"),
        KeyAction::Keyboard(_) | KeyAction::Consumer(_) => {
            Some(name_of(action).map_or("Built-in", shorten))
        }
    }
}

fn function_caption(function: FirmwareFunction) -> &'static str {
    match function {
        FirmwareFunction::Fn => "Fn",
        FirmwareFunction::Reset => "Reset",
        FirmwareFunction::WinLock => "Win lock",
        FirmwareFunction::SwitchToWindows => "Windows",
        FirmwareFunction::SwitchToMacos => "macOS",
        FirmwareFunction::CheckBattery => "Battery",
        FirmwareFunction::PowerSave => "Save",
        FirmwareFunction::LightingModeLoop => "Mode",
        FirmwareFunction::BrightnessUp => "Bri +",
        FirmwareFunction::BrightnessDown => "Bri -",
        FirmwareFunction::SpeedDown => "Spd -",
        FirmwareFunction::SpeedUp => "Spd +",
        FirmwareFunction::EffectMode => "Effect",
        FirmwareFunction::Color => "Colour",
        FirmwareFunction::Bluetooth(1) => "BT 1",
        FirmwareFunction::Bluetooth(2) => "BT 2",
        FirmwareFunction::Bluetooth(3) => "BT 3",
        FirmwareFunction::Bluetooth(_) => "BT",
        FirmwareFunction::Wireless24G => "2.4G",
    }
}

/// The catalogue name, shortened where it would not fit under a key.
fn shorten(name: &'static str) -> &'static str {
    match name {
        "Backspace" => "Bksp",
        "Left Ctrl" => "L Ctrl",
        "Left Shift" => "L Shift",
        "Left Alt" => "L Alt",
        "Left Win" => "L Win",
        "Right Ctrl" => "R Ctrl",
        "Right Shift" => "R Shift",
        "Right Alt" => "R Alt",
        "Right Win" => "R Win",
        "My Computer" => "My PC",
        "Browser home" => "Browser",
        "Scroll Lock" => "ScrLk",
        "Calculator" => "Calc",
        "Media player" => "Player",
        "Previous track" => "Prev",
        "Next track" => "Next",
        "Play/Pause" => "Play",
        "Volume down" => "Vol -",
        "Volume up" => "Vol +",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use yunzii_device::{FirmwareFunction, KeyAction, WriteLayer};

    use super::{Kind, caption, overview};
    use crate::catalogue::{Group, matching};
    use crate::keyboard::key;
    use crate::testdata::captured_keymap;

    /// The longest caption, in characters, that fits under a key at the smallest size.
    const MAX_CAPTION: usize = 8;

    fn all_catalogue_actions() -> Vec<KeyAction> {
        [crate::catalogue::Tab::Keys, crate::catalogue::Tab::Media]
            .into_iter()
            .flat_map(|tab| matching(tab, "").map(|entry| entry.action))
            .collect()
    }

    #[test]
    fn every_catalogue_entry_has_a_caption_that_fits_under_a_key() {
        let actions = all_catalogue_actions();
        assert!(actions.len() > Group::ALL.len());
        for action in actions {
            let caption = caption(action).unwrap();
            assert!(caption.chars().count() <= MAX_CAPTION, "{caption}");
            assert_ne!(caption, "Built-in", "{action:?}");
        }
    }

    #[test]
    fn every_firmware_function_has_a_caption_that_fits_under_a_key() {
        let functions = [
            FirmwareFunction::Fn,
            FirmwareFunction::Reset,
            FirmwareFunction::WinLock,
            FirmwareFunction::SwitchToWindows,
            FirmwareFunction::SwitchToMacos,
            FirmwareFunction::CheckBattery,
            FirmwareFunction::PowerSave,
            FirmwareFunction::LightingModeLoop,
            FirmwareFunction::BrightnessUp,
            FirmwareFunction::BrightnessDown,
            FirmwareFunction::SpeedDown,
            FirmwareFunction::SpeedUp,
            FirmwareFunction::EffectMode,
            FirmwareFunction::Color,
            FirmwareFunction::Bluetooth(1),
            FirmwareFunction::Bluetooth(2),
            FirmwareFunction::Bluetooth(3),
            FirmwareFunction::Wireless24G,
        ];
        for function in functions {
            let caption = caption(KeyAction::Function(function)).unwrap();
            assert!(caption.chars().count() <= MAX_CAPTION, "{caption}");
        }
    }

    #[test]
    fn nothing_assigned_has_no_caption_and_unknown_entries_are_built_in() {
        assert_eq!(caption(KeyAction::Unassigned), None);
        assert_eq!(caption(KeyAction::Unknown([1, 2, 3, 4])), Some("Built-in"));
        assert_eq!(
            caption(KeyAction::Special {
                kind: 0x0A,
                data: [0x18, 0, 0]
            }),
            Some("Built-in")
        );
        assert_eq!(caption(KeyAction::Keyboard(0xF0)), Some("Built-in"));
    }

    #[test]
    fn kinds_follow_the_locking_rule() {
        let q = key("Q").unwrap();
        let fn_layer = WriteLayer::Fn;
        let kind = |action| overview(q, fn_layer, action).kind;
        assert_eq!(kind(KeyAction::Unassigned), Kind::Unassigned);
        assert_eq!(kind(KeyAction::Keyboard(0x46)), Kind::Yours);
        assert_eq!(kind(KeyAction::Consumer(0xE2)), Kind::Yours);
        assert_eq!(
            kind(KeyAction::Function(FirmwareFunction::Bluetooth(1))),
            Kind::BuiltIn
        );
        assert_eq!(kind(KeyAction::Unknown([0, 0, 0, 9])), Kind::BuiltIn);
    }

    #[test]
    fn every_assigned_entry_of_the_captured_fn_table_gets_a_kind_and_a_caption() {
        let keymap = captured_keymap();
        let mut assigned = 0;
        for key in crate::keyboard::layout() {
            let Some(action) = keymap.fn_action(key) else {
                continue;
            };
            let shown = overview(key, WriteLayer::Fn, action);
            if action == KeyAction::Unassigned {
                assert_eq!((shown.kind, shown.caption), (Kind::Unassigned, None));
            } else {
                assigned += 1;
                assert_ne!(shown.kind, Kind::Unassigned, "{}", key.id);
                assert!(shown.caption.is_some(), "{}", key.id);
            }
        }
        assert!(assigned > 20, "{assigned}");
    }
}
