//! The window frame from UX 0001: sidebar, top bar and section content.
//!
//! The shell knows nothing about the device protocol. It receives plain values and builds
//! messages through the callbacks it is given, so it stays testable and reusable by every section.

use iced::widget::{Space, button, column, container, row, rule, text};
use iced::{Element, Fill, Theme};

use crate::connection::Connection;
use crate::theme::Appearance;

/// Shown in the top bar until profiles are read from the keyboard (ADR-0005).
const PLACEHOLDER_PROFILE: &str = "Profile 1";

/// Width of the sidebar and of the inspector next to the keyboard stage.
const SIDEBAR_WIDTH: f32 = 190.0;
const INSPECTOR_WIDTH: f32 = 300.0;

/// A place in the sidebar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Keys,
    FnLayer,
    Lighting,
    PerKeyRgb,
    Macros,
    Settings,
}

impl Section {
    /// Every section, in sidebar order.
    pub const ALL: [Self; 6] = [
        Self::Keys,
        Self::FnLayer,
        Self::Lighting,
        Self::PerKeyRgb,
        Self::Macros,
        Self::Settings,
    ];

    /// Name shown in the sidebar and as the page title.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Keys => "Keys",
            Self::FnLayer => "Fn layer",
            Self::Lighting => "Lighting",
            Self::PerKeyRgb => "Per-key RGB",
            Self::Macros => "Macros",
            Self::Settings => "Settings",
        }
    }

    /// Whether the section replaces the keyboard stage with a full page.
    pub const fn is_full_page(self) -> bool {
        matches!(self, Self::Macros | Self::Settings)
    }
}

/// Everything the shell needs to draw one frame.
pub struct View<'a, Message> {
    pub section: Section,
    pub connection: &'a Connection,
    pub appearance: Appearance,
    pub on_select: fn(Section) -> Message,
    pub on_theme_toggle: Message,
    pub on_rescan: Message,
}

impl<'a, Message: Clone + 'a> View<'a, Message> {
    /// The whole window content.
    pub fn build(self) -> Element<'a, Message> {
        let main = column![self.top_bar(), self.content()]
            .width(Fill)
            .height(Fill);
        row![self.sidebar(), rule::vertical(1), main].into()
    }

    fn sidebar(&self) -> Element<'a, Message> {
        let items = Section::ALL.map(|section| {
            let style = if section == self.section {
                button::primary
            } else {
                button::text
            };
            button(text(section.label()))
                .width(Fill)
                .style(style)
                .on_press((self.on_select)(section))
                .into()
        });
        container(column(items).spacing(4))
            .padding(12)
            .width(SIDEBAR_WIDTH)
            .height(Fill)
            .into()
    }

    fn top_bar(&self) -> Element<'a, Message> {
        let dot = if self.connection.is_detected() {
            "●"
        } else {
            "○"
        };
        let theme_label = match self.appearance {
            Appearance::Light => "Dark theme",
            Appearance::Dark => "Light theme",
        };
        let bar = row![
            text(self.section.label()).size(22),
            Space::new().width(Fill),
            text(format!("Profile: {PLACEHOLDER_PROFILE}")),
            chip(format!("{dot} {}", self.connection.label())),
            button("Rescan")
                .style(button::secondary)
                .on_press(self.on_rescan.clone()),
            button(theme_label)
                .style(button::secondary)
                .on_press(self.on_theme_toggle.clone()),
        ]
        .spacing(12)
        .align_y(iced::Center);
        column![container(bar).padding(12).width(Fill), rule::horizontal(1)].into()
    }

    fn content(&self) -> Element<'a, Message> {
        let page = |title: &'a str, body: &'a str| {
            container(column![text(title).size(18), text(body)].spacing(8))
                .padding(24)
                .width(Fill)
                .height(Fill)
        };
        if self.section.is_full_page() {
            return page(self.section.label(), "This page arrives with its own ADR.").into();
        }
        row![
            page("Keyboard", "The keyboard canvas arrives in a later step."),
            rule::vertical(1),
            container(page("Inspector", "Controls for this section go here."))
                .width(INSPECTOR_WIDTH),
        ]
        .into()
    }
}

fn chip<'a, Message: 'a>(label: String) -> Element<'a, Message> {
    container(text(label))
        .padding([4, 10])
        .style(|theme: &Theme| {
            let palette = theme.extended_palette();
            container::Style {
                background: Some(palette.background.weak.color.into()),
                text_color: Some(palette.background.weak.text),
                border: iced::Border {
                    radius: 99.0.into(),
                    width: 1.0,
                    color: palette.background.strong.color,
                },
                ..container::Style::default()
            }
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::Section;

    #[test]
    fn sidebar_lists_the_six_sections_in_the_mockup_order() {
        let labels = Section::ALL.map(Section::label);
        assert_eq!(
            labels,
            [
                "Keys",
                "Fn layer",
                "Lighting",
                "Per-key RGB",
                "Macros",
                "Settings"
            ]
        );
    }

    #[test]
    fn only_macros_and_settings_replace_the_keyboard_stage() {
        let pages: Vec<_> = Section::ALL
            .into_iter()
            .filter(|section| section.is_full_page())
            .collect();
        assert_eq!(pages, [Section::Macros, Section::Settings]);
    }

    #[test]
    fn the_app_opens_on_keys() {
        assert_eq!(Section::default(), Section::Keys);
    }
}
