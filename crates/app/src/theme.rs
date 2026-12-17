//! Application theme: the amber palette from UX 0001, light and dark, following the OS.

use iced::theme::{Mode, Palette};
use iced::{Color, Theme};

/// Light or dark appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    const fn opposite(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }
}

const fn rgb(hex: u32) -> Color {
    let [_, r, g, b] = hex.to_be_bytes();
    Color::from_rgb8(r, g, b)
}

/// The palette of an appearance. Based on `docs/ux/0001-app-shell/final.html`; the light accent is
/// slightly darker (`#983806` instead of `#a8420a`) so that iced's derived hover colour keeps
/// WCAG AA contrast for its text.
const fn palette(appearance: Appearance) -> Palette {
    match appearance {
        Appearance::Light => Palette {
            background: rgb(0xF4_F5_F9),
            text: rgb(0x1A_1D_29),
            primary: rgb(0x98_38_06),
            success: rgb(0x17_79_4A),
            warning: rgb(0x8A_5A_00),
            danger: rgb(0xB3_26_1E),
        },
        Appearance::Dark => Palette {
            background: rgb(0x12_14_1B),
            text: rgb(0xE9_EB_F4),
            primary: rgb(0xFF_B4_54),
            success: rgb(0x5F_D3_97),
            warning: rgb(0xF0_B9_55),
            danger: rgb(0xFF_8A_80),
        },
    }
}

/// The iced theme for an appearance.
pub fn theme(appearance: Appearance) -> Theme {
    let name = match appearance {
        Appearance::Light => "B75 Light",
        Appearance::Dark => "B75 Dark",
    };
    Theme::custom(name, palette(appearance))
}

/// Which appearance to show: the OS setting, unless the user picked one by hand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ThemeState {
    system: Option<Appearance>,
    manual: Option<Appearance>,
}

impl ThemeState {
    /// The appearance currently shown (light when nothing is known yet).
    pub fn appearance(self) -> Appearance {
        self.manual.or(self.system).unwrap_or(Appearance::Light)
    }

    /// Records the OS theme; it is shown unless the user chose an appearance.
    pub fn set_system(&mut self, mode: Mode) {
        self.system = match mode {
            Mode::Light => Some(Appearance::Light),
            Mode::Dark => Some(Appearance::Dark),
            Mode::None => None,
        };
    }

    /// Switches to the other appearance and keeps it, ignoring later OS changes.
    pub fn toggle(&mut self) {
        self.manual = Some(self.appearance().opposite());
    }
}

#[cfg(test)]
mod tests {
    use super::{Appearance, ThemeState, theme};
    use iced::Color;
    use iced::theme::Mode;

    fn linear(channel: f32) -> f32 {
        if channel <= 0.039_28 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    }

    fn luminance(c: Color) -> f32 {
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }

    /// WCAG 2.x contrast ratio.
    fn contrast(a: Color, b: Color) -> f32 {
        let (hi, lo) = (
            luminance(a).max(luminance(b)),
            luminance(a).min(luminance(b)),
        );
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn text_meets_wcag_aa_on_every_surface_in_both_appearances() {
        let mut failures = Vec::new();
        for appearance in [Appearance::Light, Appearance::Dark] {
            let theme = theme(appearance);
            let p = theme.extended_palette();
            for (name, pair) in [
                ("background.base", p.background.base),
                ("background.weak", p.background.weak),
                ("background.strong", p.background.strong),
                ("primary.base", p.primary.base),
                ("primary.strong", p.primary.strong),
                ("success.base", p.success.base),
                ("warning.base", p.warning.base),
                ("danger.base", p.danger.base),
            ] {
                let ratio = contrast(pair.color, pair.text);
                if ratio < 4.5 {
                    failures.push(format!("{appearance:?} {name}: {ratio:.2}"));
                }
            }
        }
        assert!(failures.is_empty(), "below WCAG AA (4.5): {failures:?}");
    }

    #[test]
    fn the_accent_is_visible_against_the_background() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let p = *theme(appearance).extended_palette();
            let ratio = contrast(p.primary.base.color, p.background.base.color);
            assert!(
                ratio >= 3.0,
                "{appearance:?}: accent vs background {ratio:.2} < 3"
            );
        }
    }

    #[test]
    fn follows_the_os_until_the_user_picks_an_appearance() {
        let mut state = ThemeState::default();
        assert_eq!(state.appearance(), Appearance::Light);
        state.set_system(Mode::Dark);
        assert_eq!(state.appearance(), Appearance::Dark);
        state.toggle();
        assert_eq!(state.appearance(), Appearance::Light);
        state.set_system(Mode::Light);
        state.set_system(Mode::Dark);
        assert_eq!(
            state.appearance(),
            Appearance::Light,
            "manual choice wins over the OS"
        );
    }

    #[test]
    fn toggling_twice_returns_to_the_start() {
        let mut state = ThemeState::default();
        state.set_system(Mode::Dark);
        state.toggle();
        state.toggle();
        assert_eq!(state.appearance(), Appearance::Dark);
    }

    #[test]
    fn unknown_os_theme_falls_back_to_light() {
        let mut state = ThemeState::default();
        state.set_system(Mode::None);
        assert_eq!(state.appearance(), Appearance::Light);
    }
}
