//! Unsaved changes per section (ADR-0006, "Unsaved-changes behaviour").
//!
//! Pure state: no window, no device. Edits are counted per section and only leave this state when
//! the user applies or discards them. Switching sections never touches it.

use std::collections::HashMap;

use yunzii_device::{KeyAction, KeyTarget, LightingState};

use crate::shell::Section;

/// One key changed in the app and not yet on the keyboard (ADR-0009).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEdit {
    /// Which table entry changes.
    pub target: KeyTarget,
    /// What the user wants it to do.
    pub action: KeyAction,
    /// What the keyboard had when it was read. Kept from the first edit, so Reset key and the
    /// "Was" line always show the entry on the keyboard.
    pub was: KeyAction,
}

/// The lighting changed in the app and not yet on the keyboard (ADR-0012). It is one state:
/// every field the user did not touch is exactly what was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightingEdit {
    /// The whole state to write.
    pub wanted: LightingState,
    /// What the keyboard had when it was read. Kept from the first edit.
    pub was: LightingState,
}

impl LightingEdit {
    /// How many of the user's controls differ from the keyboard: effect, speed, brightness,
    /// direction and colour.
    pub fn changes(&self) -> u32 {
        let (a, b) = (&self.wanted, &self.was);
        [
            a.effect() != b.effect(),
            a.speed() != b.speed(),
            a.brightness() != b.brightness(),
            a.direction() != b.direction(),
            a.colour() != b.colour(),
        ]
        .into_iter()
        .map(u32::from)
        .sum::<u32>()
        .max(1)
    }
}

/// What the app holds that is not on the keyboard yet: key edits, and per-section counters for
/// the sections that have no edit model of their own yet.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Pending {
    counts: HashMap<Section, u32>,
    keys: Vec<KeyEdit>,
    lighting: Option<LightingEdit>,
}

impl Pending {
    /// Notes one more unsaved edit in a section.
    pub fn record_edit(&mut self, section: Section) {
        let count = self.counts.entry(section).or_insert(0);
        *count = count.saturating_add(1);
    }

    /// Unsaved edits in one section.
    pub fn count(&self, section: Section) -> u32 {
        let counted = self.counts.get(&section).copied().unwrap_or(0);
        match section {
            Section::Keys => {
                let keys = u32::try_from(self.keys.len()).unwrap_or(u32::MAX);
                counted.saturating_add(keys)
            }
            Section::Lighting => {
                counted.saturating_add(self.lighting.as_ref().map_or(0, LightingEdit::changes))
            }
            _ => counted,
        }
    }

    /// Unsaved edits across all sections.
    pub fn total(&self) -> u32 {
        Section::ALL
            .into_iter()
            .fold(0, |sum, section| sum.saturating_add(self.count(section)))
    }

    /// Wants `target` to do `action`, given that the keyboard currently has `current` there.
    ///
    /// The first "was" is kept when a key is edited again, and an edit that puts the key back
    /// to what the keyboard has is dropped.
    pub fn set_key(&mut self, target: KeyTarget, action: KeyAction, current: KeyAction) {
        let position = self.keys.iter().position(|edit| edit.target == target);
        let was = position.map_or(current, |i| self.keys[i].was);
        match (position, action == was) {
            (Some(i), true) => {
                self.keys.remove(i);
            }
            (Some(i), false) => self.keys[i].action = action,
            (None, true) => {}
            (None, false) => self.keys.push(KeyEdit {
                target,
                action,
                was,
            }),
        }
    }

    /// Drops the edit of `target` and returns the entry the keyboard has there.
    pub fn reset_key(&mut self, target: KeyTarget) -> Option<KeyAction> {
        let position = self.keys.iter().position(|edit| edit.target == target)?;
        Some(self.keys.remove(position).was)
    }

    /// The edit of `target`, if it has one.
    pub fn key_edit(&self, target: KeyTarget) -> Option<&KeyEdit> {
        self.keys.iter().find(|edit| edit.target == target)
    }

    /// Forgets the key edits for `targets` (they are on the keyboard now, or were restored).
    pub fn settle(&mut self, targets: &[KeyTarget]) {
        self.keys.retain(|edit| !targets.contains(&edit.target));
    }

    /// Every key edit, in the order they were first made.
    pub fn key_edits(&self) -> &[KeyEdit] {
        &self.keys
    }

    /// How many key edits are on `profile`.
    pub fn key_edits_on(&self, profile: u8) -> usize {
        self.keys
            .iter()
            .filter(|edit| edit.target.profile == profile)
            .count()
    }

    /// Wants the lighting to be `wanted`, given that the keyboard currently has `current`. The
    /// first "was" is kept, and a state equal to what the keyboard has drops the edit.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the Lighting view that stages edits is ADR-0012, last implementation item"
        )
    )]
    pub fn set_lighting(&mut self, wanted: LightingState, current: LightingState) {
        let was = self.lighting.map_or(current, |edit| edit.was);
        self.lighting = (wanted != was).then_some(LightingEdit { wanted, was });
    }

    /// The lighting edit, if there is one.
    pub const fn lighting_edit(&self) -> Option<LightingEdit> {
        self.lighting
    }

    /// Forgets the lighting edit (it is on the keyboard now, or was restored).
    pub const fn settle_lighting(&mut self) {
        self.lighting = None;
    }

    /// Sections with unsaved edits, in sidebar order.
    pub fn dirty_sections(&self) -> Vec<Section> {
        Section::ALL
            .into_iter()
            .filter(|section| self.count(*section) > 0)
            .collect()
    }

    /// Forgets the section counters. Key edits stay: they only leave when written or discarded.
    pub fn clear_counters(&mut self) {
        self.counts.clear();
    }

    /// Forgets every edit (after Apply all or Discard changes).
    pub fn clear_all(&mut self) {
        self.counts.clear();
        self.keys.clear();
        self.lighting = None;
    }

    /// Text for the sticky banner, or `None` when nothing is unsaved.
    pub fn banner_text(&self) -> Option<String> {
        let total = self.total();
        if total == 0 {
            return None;
        }
        let noun = if total == 1 { "change" } else { "changes" };
        let sections: Vec<&str> = self
            .dirty_sections()
            .into_iter()
            .map(Section::label)
            .collect();
        Some(format!("{total} unsaved {noun} in {}", sections.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use yunzii_device::{KeyAction, KeyTarget, WriteLayer};

    use super::Pending;
    use crate::shell::Section;

    const A: KeyAction = KeyAction::Keyboard(0x04);
    const B: KeyAction = KeyAction::Keyboard(0x05);
    const C: KeyAction = KeyAction::Keyboard(0x06);

    fn target(column: usize, layer: WriteLayer) -> KeyTarget {
        KeyTarget {
            layer,
            profile: 0,
            column,
            row: 2,
        }
    }

    #[test]
    fn a_key_edit_counts_in_keys_with_the_entry_it_replaces() {
        let mut pending = Pending::default();
        let q = target(1, WriteLayer::Base);
        pending.set_key(q, B, A);
        assert_eq!(pending.count(Section::Keys), 1);
        assert_eq!(pending.total(), 1);
        let edit = pending.key_edit(q).unwrap();
        assert_eq!((edit.action, edit.was), (B, A));
        assert_eq!(
            pending.banner_text().as_deref(),
            Some("1 unsaved change in Keys")
        );
    }

    #[test]
    fn editing_again_keeps_the_first_was_and_updates_the_action() {
        let mut pending = Pending::default();
        let q = target(1, WriteLayer::Base);
        pending.set_key(q, B, A);
        pending.set_key(q, C, B);
        assert_eq!(pending.key_edits().len(), 1);
        let edit = pending.key_edit(q).unwrap();
        assert_eq!((edit.action, edit.was), (C, A));
    }

    #[test]
    fn setting_a_key_back_to_what_the_keyboard_has_drops_the_edit() {
        let mut pending = Pending::default();
        let q = target(1, WriteLayer::Base);
        pending.set_key(q, B, A);
        pending.set_key(q, A, B);
        assert_eq!(pending.key_edit(q), None);
        assert_eq!(pending.total(), 0);
        pending.set_key(q, A, A);
        assert_eq!(pending.total(), 0);
    }

    #[test]
    fn the_same_position_on_another_layer_is_another_edit() {
        let mut pending = Pending::default();
        pending.set_key(target(1, WriteLayer::Base), B, A);
        pending.set_key(target(1, WriteLayer::Fn), C, A);
        assert_eq!(pending.count(Section::Keys), 2);
    }

    #[test]
    fn reset_key_returns_the_entry_that_was_read_and_forgets_the_edit() {
        let mut pending = Pending::default();
        let q = target(1, WriteLayer::Base);
        assert_eq!(pending.reset_key(q), None);
        pending.set_key(q, B, A);
        pending.set_key(q, C, B);
        assert_eq!(pending.reset_key(q), Some(A));
        assert_eq!(pending.total(), 0);
    }

    #[test]
    fn key_edits_and_section_counters_add_up_and_clear_together() {
        let mut pending = Pending::default();
        pending.record_edit(Section::Keys);
        pending.record_edit(Section::Lighting);
        pending.set_key(target(1, WriteLayer::Base), B, A);
        assert_eq!(pending.count(Section::Keys), 2);
        assert_eq!(pending.total(), 3);
        assert_eq!(pending.dirty_sections(), [Section::Keys, Section::Lighting]);
        pending.clear_all();
        assert_eq!(pending.total(), 0);
        assert_eq!(pending.key_edits(), []);
    }

    #[test]
    fn a_fresh_state_is_clean_and_has_no_banner() {
        let pending = Pending::default();
        assert_eq!(pending.total(), 0);
        assert_eq!(pending.banner_text(), None);
    }

    #[test]
    fn edits_are_counted_per_section() {
        let mut pending = Pending::default();
        pending.record_edit(Section::Keys);
        pending.record_edit(Section::Keys);
        pending.record_edit(Section::Lighting);
        assert_eq!(pending.count(Section::Keys), 2);
        assert_eq!(pending.count(Section::Lighting), 1);
        assert_eq!(pending.count(Section::Macros), 0);
        assert_eq!(pending.total(), 3);
    }

    #[test]
    fn the_banner_names_the_count_and_the_sections_in_sidebar_order() {
        let mut pending = Pending::default();
        pending.record_edit(Section::Lighting);
        assert_eq!(
            pending.banner_text().as_deref(),
            Some("1 unsaved change in Lighting")
        );
        pending.record_edit(Section::Keys);
        pending.record_edit(Section::Keys);
        assert_eq!(
            pending.banner_text().as_deref(),
            Some("3 unsaved changes in Keys, Lighting")
        );
    }

    #[test]
    fn apply_all_and_discard_clear_everything() {
        let mut pending = Pending::default();
        pending.record_edit(Section::Keys);
        pending.record_edit(Section::Macros);
        pending.clear_all();
        assert_eq!(pending.total(), 0);
        assert_eq!(pending.banner_text(), None);
    }

    fn lighting() -> yunzii_device::LightingState {
        crate::testdata::captured_keymap().lighting()
    }

    #[test]
    fn a_lighting_edit_counts_its_changed_controls_and_reaches_the_banner() {
        let read = lighting();
        let mut pending = Pending::default();
        pending.set_lighting(read.with_brightness(2).unwrap(), read);
        assert_eq!(pending.count(Section::Lighting), 1);
        let both = read.with_brightness(2).unwrap().with_speed(3).unwrap();
        pending.set_lighting(both, read);
        assert_eq!(pending.count(Section::Lighting), 2);
        assert_eq!(pending.total(), 2);
        assert_eq!(
            pending.banner_text().as_deref(),
            Some("2 unsaved changes in Lighting")
        );
    }

    #[test]
    fn editing_the_lighting_again_keeps_the_first_was_and_going_back_drops_the_edit() {
        let read = lighting();
        let mut pending = Pending::default();
        pending.set_lighting(read.with_brightness(2).unwrap(), read);
        let moved = read.with_brightness(1).unwrap();
        pending.set_lighting(moved, moved);
        let edit = pending.lighting_edit().unwrap();
        assert_eq!((edit.was, edit.wanted), (read, moved));
        pending.set_lighting(read, moved);
        assert_eq!(pending.lighting_edit(), None);
        assert_eq!(pending.total(), 0);
    }

    #[test]
    fn settling_or_clearing_forgets_the_lighting_edit() {
        let read = lighting();
        let mut pending = Pending::default();
        pending.set_lighting(read.with_brightness(2).unwrap(), read);
        pending.settle_lighting();
        assert_eq!(pending.total(), 0);
        pending.set_lighting(read.with_brightness(2).unwrap(), read);
        pending.clear_all();
        assert_eq!(pending.lighting_edit(), None);
    }
}
