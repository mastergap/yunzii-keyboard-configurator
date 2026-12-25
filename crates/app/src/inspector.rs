//! The key inspector (UX 0004 Option A): the current assignment, a searchable picker of keys
//! and media functions, and Reset key. Built from plain widgets.

use iced::widget::{Row, Space, button, column, container, row, scrollable, text, text_input};
use iced::{Element, Fill};
use yunzii_device::{KeyAction, KeyTarget, WriteLayer};

use crate::assignments::{KeymapState, describe, is_locked};
use crate::catalogue::{Group, Tab, matching};
use crate::keyboard::Key;
use crate::overview::{Counts, Kind, fn_layer};
use crate::pending::Pending;

/// What the picker is showing.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Picker {
    pub tab: Tab,
    pub search: String,
}

/// The table entry a key stands for, on `profile` (the one the keyboard is using, ADR-0010).
pub const fn target(key: &Key, layer: WriteLayer, profile: u8) -> KeyTarget {
    KeyTarget {
        layer,
        profile,
        column: key.column as usize,
        row: key.row as usize,
    }
}

/// What the inspector can do with the selected key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyState {
    /// No key is selected.
    NothingSelected,
    /// The keymap is not available: the text says why.
    Unavailable(String),
    /// A built-in function or an entry the app does not know. It is shown, never edited.
    Locked(KeyAction),
    /// The user can choose what the key does.
    Editable(KeyAction),
}

/// Decides what the inspector offers for `key` on `layer`.
pub fn key_state(key: Option<&Key>, layer: WriteLayer, keymap: &KeymapState) -> KeyState {
    let Some(key) = key else {
        return KeyState::NothingSelected;
    };
    match keymap {
        KeymapState::NotRead => {
            KeyState::Unavailable("Connect the keyboard to see its keys.".to_owned())
        }
        KeymapState::Reading => KeyState::Unavailable("Reading the keymap…".to_owned()),
        KeymapState::Failed(reason) => {
            KeyState::Unavailable(format!("Could not read the keymap: {reason}"))
        }
        KeymapState::Loaded(keymap) if !keymap.can_edit(layer) => KeyState::Unavailable(
            "The Fn layer can only be changed on Profile 1 for now.".to_owned(),
        ),
        KeymapState::Loaded(keymap) => match keymap.action(layer, key) {
            None => KeyState::Unavailable("This position is outside the keymap.".to_owned()),
            Some(read) if is_locked(key, layer, read) => KeyState::Locked(read),
            Some(read) => KeyState::Editable(read),
        },
    }
}

/// Everything the inspector needs to draw one frame.
pub struct Inspector<'a, Message> {
    pub key: Option<&'static Key>,
    pub layer: WriteLayer,
    pub keymap: &'a KeymapState,
    pub pending: &'a Pending,
    pub picker: &'a Picker,
    pub on_assign: fn(KeyAction) -> Message,
    pub on_reset: Message,
    pub on_tab: fn(Tab) -> Message,
    pub on_search: fn(String) -> Message,
}

impl<'a, Message: Clone + 'a> Inspector<'a, Message> {
    pub fn build(self) -> Element<'a, Message> {
        let mut lines = column![text("Inspector").size(18)].spacing(10);
        let Some(key) = self.key else {
            return lines
                .push(text("Select a key on the keyboard."))
                .push(self.fn_summary())
                .into();
        };
        lines = lines.push(text(format!("Key: {}", key.label)).size(15));
        match key_state(self.key, self.layer, self.keymap) {
            KeyState::NothingSelected => lines.into(),
            KeyState::Unavailable(reason) => lines.push(text(reason)).into(),
            KeyState::Locked(read) => lines
                .push(text(format!("Does: {}", describe(read))))
                .push(text(Kind::BuiltIn.label()))
                .push(text(
                    "This is a built-in keyboard function. The app does not change it.",
                ))
                .into(),
            KeyState::Editable(read) => self.editable(lines, key, read),
        }
    }

    /// On the Fn layer with a keymap: how many keys are yours, built-in and not assigned.
    fn fn_summary(&self) -> Element<'a, Message> {
        let KeymapState::Loaded(keymap) = self.keymap else {
            return Space::new().into();
        };
        if self.layer != WriteLayer::Fn {
            return Space::new().into();
        }
        let counts = Counts::of(&fn_layer(keymap, self.pending));
        text(format!(
            "{} yours, {} built-in, {} not assigned.",
            counts.yours, counts.built_in, counts.unassigned
        ))
        .into()
    }

    fn editable(
        &self,
        lines: iced::widget::Column<'a, Message>,
        key: &Key,
        read: KeyAction,
    ) -> Element<'a, Message> {
        let profile = self.keymap.profile().unwrap_or_default();
        let edit = self.pending.key_edit(target(key, self.layer, profile));
        let current = edit.map_or(read, |edit| edit.action);
        let mut card = column![text(format!("Does: {}", describe(current))).size(15)].spacing(2);
        if self.layer == WriteLayer::Fn {
            let kind = if current == KeyAction::Unassigned {
                Kind::Unassigned
            } else {
                Kind::Yours
            };
            card = card.push(text(kind.label()));
        }
        if edit.is_some() {
            card = card.push(text(format!("Was: {} (unsaved)", describe(read))));
        } else {
            card = card.push(text("Currently on the keyboard"));
        }
        let tab_button = |label: &'a str, tab: Tab| {
            let style = if tab == self.picker.tab {
                button::primary
            } else {
                button::secondary
            };
            button(label).style(style).on_press((self.on_tab)(tab))
        };
        let tabs = row![
            tab_button("Keys", Tab::Keys),
            tab_button("Media", Tab::Media),
            button("Combo (soon)").style(button::secondary),
            button("Macro (soon)").style(button::secondary),
        ]
        .spacing(6);
        let search =
            text_input("Search keys and functions", &self.picker.search).on_input(self.on_search);
        let reset = button("Reset key")
            .style(button::secondary)
            .on_press_maybe(edit.map(|_| self.on_reset.clone()));
        lines
            .push(card)
            .push(tabs)
            .push(search)
            .push(scrollable(self.groups(current)).height(Fill))
            .push(row![reset, button("Disable key (soon)").style(button::secondary)].spacing(6))
            .into()
    }

    fn groups(&self, current: KeyAction) -> Element<'a, Message> {
        let mut groups = column![].spacing(12);
        let mut any = false;
        for group in Group::ALL {
            let buttons: Vec<Element<'a, Message>> = matching(self.picker.tab, &self.picker.search)
                .filter(|entry| entry.group == group)
                .map(|entry| {
                    let style = if entry.action == current {
                        button::primary
                    } else {
                        button::secondary
                    };
                    button(entry.name)
                        .style(style)
                        .on_press((self.on_assign)(entry.action))
                        .into()
                })
                .collect();
            if buttons.is_empty() {
                continue;
            }
            any = true;
            groups = groups.push(
                column![
                    text(group.title()).size(13),
                    Row::from_vec(buttons).spacing(6).wrap().vertical_spacing(6)
                ]
                .spacing(4),
            );
        }
        if !any {
            groups = groups.push(text("Nothing matches your search."));
        }
        container(groups).padding([0, 8]).width(Fill).into()
    }
}

#[cfg(test)]
mod tests {
    use yunzii_device::{KeyAction, WriteLayer};

    use super::{KeyState, key_state, target};
    use crate::assignments::KeymapState;
    use crate::keyboard::key;
    use crate::testdata::captured_keymap;

    fn loaded() -> KeymapState {
        KeymapState::Loaded(Box::new(captured_keymap()))
    }

    #[test]
    fn the_state_follows_the_selection_and_the_keymap() {
        let q = key("Q");
        assert_eq!(
            key_state(None, WriteLayer::Base, &loaded()),
            KeyState::NothingSelected
        );
        for state in [
            KeymapState::NotRead,
            KeymapState::Reading,
            KeymapState::Failed("x".to_owned()),
        ] {
            assert!(matches!(
                key_state(q, WriteLayer::Base, &state),
                KeyState::Unavailable(_)
            ));
        }
        assert_eq!(
            key_state(q, WriteLayer::Base, &loaded()),
            KeyState::Editable(KeyAction::Keyboard(0x14))
        );
    }

    #[test]
    fn built_in_functions_and_reserved_keys_are_locked_and_empty_positions_editable() {
        let fn_key = key("Fn");
        assert!(matches!(
            key_state(fn_key, WriteLayer::Base, &loaded()),
            KeyState::Locked(_)
        ));
        assert!(matches!(
            key_state(key("Space"), WriteLayer::Base, &loaded()),
            KeyState::Locked(_)
        ));
        assert!(matches!(
            key_state(key("Knob"), WriteLayer::Base, &loaded()),
            KeyState::Locked(_)
        ));
        // F1 on the Fn layer is a media usage the app knows; Esc there is a built-in function.
        assert!(matches!(
            key_state(key("F1"), WriteLayer::Fn, &loaded()),
            KeyState::Editable(KeyAction::Consumer(_))
        ));
        assert!(matches!(
            key_state(key("Esc"), WriteLayer::Fn, &loaded()),
            KeyState::Locked(_)
        ));
    }

    #[test]
    fn a_key_targets_its_matrix_position_on_the_given_profile() {
        let t = target(key("Q").unwrap(), WriteLayer::Fn, 2);
        assert_eq!((t.column, t.row, t.profile), (1, 2, 2));
        assert_eq!(t.layer, WriteLayer::Fn);
    }
}
