//! Unsaved changes per section (ADR-0006, "Unsaved-changes behaviour").
//!
//! Pure state: no window, no device. Edits are counted per section and only leave this state when
//! the user applies or discards them. Switching sections never touches it.

use std::collections::HashMap;

use crate::shell::Section;

/// How many edits each section holds that are not on the keyboard yet.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Pending {
    counts: HashMap<Section, u32>,
}

impl Pending {
    /// Notes one more unsaved edit in a section.
    pub fn record_edit(&mut self, section: Section) {
        let count = self.counts.entry(section).or_insert(0);
        *count = count.saturating_add(1);
    }

    /// Unsaved edits in one section.
    pub fn count(&self, section: Section) -> u32 {
        self.counts.get(&section).copied().unwrap_or(0)
    }

    /// Unsaved edits across all sections.
    pub fn total(&self) -> u32 {
        self.counts
            .values()
            .fold(0, |sum, n| sum.saturating_add(*n))
    }

    /// Sections with unsaved edits, in sidebar order.
    pub fn dirty_sections(&self) -> Vec<Section> {
        Section::ALL
            .into_iter()
            .filter(|section| self.count(*section) > 0)
            .collect()
    }

    /// Forgets every edit (after Apply all or Discard changes).
    pub fn clear_all(&mut self) {
        self.counts.clear();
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
    use super::Pending;
    use crate::shell::Section;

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
}
