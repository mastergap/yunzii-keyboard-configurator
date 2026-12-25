//! The window frame from UX 0001: sidebar, top bar and section content.
//!
//! The shell knows nothing about the device protocol. It receives plain values and builds
//! messages through the callbacks it is given, so it stays testable and reusable by every section.

use iced::widget::{Space, button, canvas, column, container, row, rule, text};
use iced::{Element, Fill, Theme};

use yunzii_device::{BASE_LAYERS, WriteLayer};

use crate::access::{self, AccessSetup, Drawer, Drawers};
use crate::apply_banner;
use crate::assignments::{Keymap, KeymapState};
use crate::catalogue::Tab;
use crate::connection::Connection;
use crate::inspector::{self, Inspector, Picker};
use crate::keyboard::{self, KeyId, KeyKind, KeyMarks, Keyboard};
use crate::overview;
use crate::pending::Pending;
use crate::switching::{self, Switch};
use crate::theme::Appearance;
use crate::writing::Apply;

/// Width of the sidebar and of the inspector next to the keyboard stage.
const SIDEBAR_WIDTH: f32 = 190.0;
const INSPECTOR_WIDTH: f32 = 300.0;

/// A place in the sidebar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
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

    /// The keymap layer the section edits, if it edits one.
    pub const fn layer(self) -> Option<WriteLayer> {
        match self {
            Self::Keys => Some(WriteLayer::Base),
            Self::FnLayer => Some(WriteLayer::Fn),
            _ => None,
        }
    }

    /// Whether the section replaces the keyboard stage with a full page.
    pub const fn is_full_page(self) -> bool {
        matches!(self, Self::Macros | Self::Settings)
    }
}

/// What to tell the user while the keyboard is found but cannot be opened.
#[cfg(target_os = "linux")]
const ACCESS_HINT: &str =
    "Linux needs a udev rule for the keyboard's configuration channel: see docs/linux-udev.md.";
#[cfg(not(target_os = "linux"))]
const ACCESS_HINT: &str = "The operating system refuses access to the keyboard.";

const DONE_TEXT: &str = "Access is set up. The keyboard is connected. This was a one-time step.";

const WAITING_TEXT: &str =
    "Waiting for your password… A system window asked for permission to install the rule.";

const REPLUG_TEXT: &str = "Almost there. Unplug the keyboard and plug it in again so Linux applies the rule, then press Rescan.";

const NO_PKEXEC_TEXT: &str =
    "No pkexec (polkit) on this system, so the app can't ask for permission by itself.";

/// Everything the shell needs to draw one frame.
pub struct View<'a, Message> {
    pub section: Section,
    pub connection: &'a Connection,
    pub access: &'a AccessSetup,
    pub drawers: Drawers,
    pub appearance: Appearance,
    pub pending: &'a Pending,
    pub closing: bool,
    pub selected_key: Option<KeyId>,
    pub marks: &'a KeyMarks,
    pub keymap: &'a KeymapState,
    pub apply: &'a Apply,
    pub apply_actions: apply_banner::Actions<Message>,
    pub switch: &'a Switch,
    pub switch_actions: switching::Actions<Message>,
    pub on_profile: fn(u8) -> Message,
    pub picker: &'a Picker,
    pub on_assign: fn(yunzii_device::KeyAction) -> Message,
    pub on_reset_key: Message,
    pub on_tab: fn(Tab) -> Message,
    pub on_search: fn(String) -> Message,
    pub on_key_select: fn(KeyId) -> Message,
    pub on_select: fn(Section) -> Message,
    pub on_theme_toggle: Message,
    pub on_rescan: Message,
    pub on_setup: Message,
    pub on_drawer: fn(Drawer) -> Message,
    pub on_copy: Message,
    pub on_setup_decline: Message,
    pub on_setup_confirm: Message,
    pub on_setup_dismiss: Message,
    pub on_discard: Message,
    pub on_apply_all: Message,
    pub on_sample_edit: Message,
    pub on_close_apply: Message,
    pub on_close_discard: Message,
    pub on_close_cancel: Message,
}

impl<'a, Message: Clone + 'a> View<'a, Message> {
    /// The whole window content.
    pub fn build(self) -> Element<'a, Message> {
        let main = column![
            self.top_bar(),
            self.access_banner(),
            self.switch_banner(),
            self.banner(),
            self.content()
        ]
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
            let label = match self.pending.count(section) {
                0 => section.label().to_owned(),
                n => format!("{} ● {n} unsaved", section.label()),
            };
            button(text(label))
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
            self.profile_switch(),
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

    /// The three profile buttons (UX 0005 Option A). The one the keyboard is using is filled; a
    /// count marks a profile with unsaved edits. Pressing one switches the keyboard at once.
    fn profile_switch(&self) -> Element<'a, Message> {
        let shown = self.keymap.profile();
        let usable = shown.is_some() && self.connection.is_detected() && !self.busy();
        let buttons = (0..BASE_LAYERS).map(|profile| {
            let unsaved = self.pending.key_edits_on(profile);
            let label = if unsaved == 0 {
                switching::name(profile)
            } else {
                format!("{} ● {unsaved}", switching::name(profile))
            };
            let style = if shown == Some(profile) {
                button::primary
            } else {
                button::secondary
            };
            button(text(label))
                .style(style)
                .on_press_maybe(usable.then(|| (self.on_profile)(profile)))
                .into()
        });
        row(buttons).spacing(4).into()
    }

    /// Whether a write, restore or switch is running.
    const fn busy(&self) -> bool {
        matches!(self.apply, Apply::Writing(_) | Apply::Restoring) || self.switch.is_running()
    }

    /// The banner for a keyboard that is found but cannot be opened, and for the setup that fixes
    /// it (UX 0002, option C). Empty in every other state.
    fn access_banner(&self) -> Element<'a, Message> {
        let needs_access = *self.connection == Connection::NoPermission;
        let primary = |label: &'a str, message: &Message| {
            button(label)
                .style(button::primary)
                .on_press(message.clone())
        };
        let secondary = |label: &'a str, message: &Message| {
            button(label)
                .style(button::secondary)
                .on_press(message.clone())
        };
        let drawer_button = |label: &'a str, drawer: Drawer| self.drawer_button(label, drawer);
        let ask = || {
            let mut buttons = row![].spacing(12);
            if access::can_install() {
                buttons = buttons.push(primary("Set up access", &self.on_setup));
            }
            if access::NEEDS_RULE {
                buttons = buttons
                    .push(drawer_button("Details", Drawer::Details))
                    .push(drawer_button("Manual commands", Drawer::Manual));
            }
            buttons
        };
        let headline = "The app can't open your keyboard yet. One-time setup needed.";
        let (lines, buttons, ok): (Vec<String>, Element<'a, Message>, bool) = match self.access {
            AccessSetup::Done => (
                vec![DONE_TEXT.to_owned()],
                secondary("Dismiss", &self.on_setup_dismiss).into(),
                true,
            ),
            AccessSetup::Confirming => (
                confirm_lines(),
                row![
                    primary("Install rule", &self.on_setup_confirm),
                    secondary("Cancel", &self.on_setup_decline)
                ]
                .spacing(12)
                .into(),
                false,
            ),
            AccessSetup::Waiting => (vec![WAITING_TEXT.to_owned()], Space::new().into(), false),
            AccessSetup::Replug => (vec![REPLUG_TEXT.to_owned()], Space::new().into(), false),
            _ if !needs_access => return Space::new().into(),
            AccessSetup::Cancelled => (
                vec![
                    "Cancelled, nothing was changed.".to_owned(),
                    headline.to_owned(),
                ],
                ask().into(),
                false,
            ),
            AccessSetup::NoPkexec => (
                vec![NO_PKEXEC_TEXT.to_owned(), ACCESS_HINT.to_owned()],
                Space::new().into(),
                false,
            ),
            AccessSetup::Failed(reason) => (
                vec![
                    "The rule could not be installed.".to_owned(),
                    reason.clone(),
                ],
                if access::can_install() {
                    row![
                        primary("Try again", &self.on_setup),
                        drawer_button("Manual commands", Drawer::Manual)
                    ]
                    .spacing(12)
                    .into()
                } else {
                    Space::new().into()
                },
                false,
            ),
            AccessSetup::Idle => (
                vec![headline.to_owned(), ACCESS_HINT.to_owned()],
                ask().into(),
                false,
            ),
        };
        let body = column(lines.into_iter().map(|line| text(line).into())).spacing(4);
        let line = row![body, Space::new().width(Fill), buttons]
            .spacing(12)
            .align_y(iced::Center);
        let mut banner = column![line].spacing(12);
        if let Some(drawer) = self.open_drawer(needs_access) {
            banner = banner.push(drawer);
        }
        container(banner)
            .padding(12)
            .width(Fill)
            .style(if ok { success_style } else { warning_style })
            .into()
    }

    /// A banner button that opens or closes `drawer`; it looks pressed while the drawer is open.
    fn drawer_button(&self, label: &'a str, drawer: Drawer) -> button::Button<'a, Message> {
        let style = if self.drawers.open() == Some(drawer) {
            button::primary
        } else {
            button::secondary
        };
        button(label)
            .style(style)
            .on_press((self.on_drawer)(drawer))
    }

    /// The unfolded "Details" or "Manual commands" part of the access banner, if one is open.
    /// Without `pkexec` the manual commands are the only way, so they are always open then.
    fn open_drawer(&self, needs_access: bool) -> Option<Element<'a, Message>> {
        if !needs_access || !access::NEEDS_RULE {
            return None;
        }
        let open = match self.access {
            AccessSetup::NoPkexec => Some(Drawer::Manual),
            AccessSetup::Idle | AccessSetup::Cancelled | AccessSetup::Failed(_) => {
                self.drawers.open()
            }
            _ => None,
        };
        let undo = text(format!(
            "To undo later, delete {} and reload the rules.",
            access::RULE_DESTINATION
        ));
        match open? {
            Drawer::Details => Some(
                column![
                    text("Linux only lets root talk to this keyboard until a one-time access rule is installed. The rule opens only the configuration channel of the Yunzii B75 Pro (USB 3151:4015, interface 2). Typing is not affected."),
                    text(format!("The app creates one file, {}, then reloads the udev rules. The file contains:", access::RULE_DESTINATION)),
                    code_block(access::RULE_TEXT.trim_end().to_owned()),
                    undo,
                ]
                .spacing(8)
                .into(),
            ),
            Drawer::Manual => {
                let copy_label = if self.drawers.copied() {
                    "Copied"
                } else {
                    "Copy commands"
                };
                Some(
                    column![
                        text(if access::in_flatpak() {
                            "This app runs in a Flatpak sandbox and cannot install the rule itself. Run this in a terminal on your computer (not inside the sandbox; it asks for your password), then press Rescan:"
                        } else {
                            "Run this in a terminal (it asks for your password), then press Rescan:"
                        }),
                        code_block(access::manual_commands().trim_end().to_owned()),
                        row![
                            button(copy_label)
                                .style(button::secondary)
                                .on_press(self.on_copy.clone()),
                            button("I ran them, rescan")
                                .style(button::secondary)
                                .on_press(self.on_rescan.clone()),
                        ]
                        .spacing(12),
                        undo,
                    ]
                    .spacing(8)
                    .into(),
                )
            }
        }
    }

    /// The sticky unsaved-changes banner, or the close prompt while the window is asked to close.
    /// Empty when nothing is pending. Applying needs the keyboard: its buttons are disabled while
    /// it is gone, and the banner says the edits are kept.
    fn switch_banner(&self) -> Element<'a, Message> {
        switching::view(self.switch, self.pending.total(), &self.switch_actions)
            .unwrap_or_else(|| Space::new().into())
    }

    fn banner(&self) -> Element<'a, Message> {
        if let Some(report) = apply_banner::view(self.apply, &self.apply_actions) {
            return report;
        }
        let Some(summary) = self.pending.banner_text() else {
            return Space::new().into();
        };
        let connected = self.connection.is_detected();
        let (message, discard, apply, apply_label, discard_label) = if self.closing {
            (
                format!("{summary}. Close the window?"),
                self.on_close_discard.clone(),
                self.on_close_apply.clone(),
                "Apply and close",
                "Discard and close",
            )
        } else {
            (
                summary,
                self.on_discard.clone(),
                self.on_apply_all.clone(),
                "Apply all to keyboard",
                "Discard changes",
            )
        };
        let mut buttons = row![
            button(discard_label)
                .style(button::secondary)
                .on_press(discard),
            button(apply_label)
                .style(button::primary)
                .on_press_maybe(connected.then_some(apply)),
        ]
        .spacing(12);
        if self.closing {
            buttons = buttons.push(
                button("Cancel")
                    .style(button::secondary)
                    .on_press(self.on_close_cancel.clone()),
            );
        }
        let mut lines = column![
            row![text(message), Space::new().width(Fill), buttons]
                .spacing(12)
                .align_y(iced::Center)
        ]
        .spacing(4);
        if !connected {
            lines = lines.push(text(
                "The keyboard is not connected. Your changes are kept; Apply is disabled until it returns.",
            ));
        }
        container(lines)
            .padding(12)
            .width(Fill)
            .style(warning_style)
            .into()
    }

    /// The keys as marked: the sample edits plus the key edits of the section's layer.
    fn marks(&self) -> KeyMarks {
        let mut marks = self.marks.clone();
        if let (Some(layer), Some(profile)) = (self.section.layer(), self.keymap.profile()) {
            for edit in self.pending.key_edits() {
                if edit.target.layer != layer || edit.target.profile != profile {
                    continue;
                }
                if let Some(key) = keyboard::key_at_position(edit.target.column, edit.target.row) {
                    marks.mark_modified(key.id);
                }
            }
        }
        self.add_overview(&mut marks);
        marks
    }

    /// The kind and caption of every key of the Fn layer, from the keymap and the unsaved edits
    /// (ADR-0011).
    fn add_overview(&self, marks: &mut KeyMarks) {
        if let (Some(WriteLayer::Fn), KeymapState::Loaded(keymap)) =
            (self.section.layer(), self.keymap)
        {
            fn_overview(keymap, self.pending, marks);
        }
    }

    /// What the overview's styles mean, shown above the keyboard on the Fn layer.
    fn legend(&self) -> Element<'a, Message> {
        if self.section.layer() != Some(WriteLayer::Fn) {
            return Space::new().into();
        }
        row![
            text("Solid bar: yours, you can change it"),
            text("Dashed outline: built-in"),
            text("Faded: not assigned"),
            text("● Unsaved change"),
        ]
        .spacing(18)
        .into()
    }

    fn inspector(&self) -> Element<'a, Message> {
        if let Some(layer) = self.section.layer() {
            return Inspector {
                key: self.selected_key.and_then(keyboard::key),
                layer,
                keymap: self.keymap,
                pending: self.pending,
                picker: self.picker,
                on_assign: self.on_assign,
                on_reset: self.on_reset_key.clone(),
                on_tab: self.on_tab,
                on_search: self.on_search,
            }
            .build();
        }
        let selected = self.selected_key.map_or_else(
            || "Select a key on the keyboard.".to_owned(),
            |id| format!("Selected key: {id}"),
        );
        column![
            column![
                text("Inspector").size(18),
                text(selected),
                text("Controls for this section go here."),
            ]
            .spacing(8),
            // Stands in for real controls until each section has its own ADR (ADR-0006).
            button("Add sample edit")
                .style(button::secondary)
                .on_press(self.on_sample_edit.clone()),
        ]
        .into()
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
            container(
                column![
                    self.legend(),
                    canvas(Keyboard {
                        selected: self.selected_key,
                        marks: self.marks(),
                        on_select: self.on_key_select,
                    })
                    .width(Fill)
                    .height(Fill)
                ]
                .spacing(12)
            )
            .padding(24)
            .width(Fill)
            .height(Fill),
            rule::vertical(1),
            container(self.inspector())
                .padding(24)
                .width(INSPECTOR_WIDTH),
        ]
        .into()
    }
}

/// Marks every key of the Fn layer with its kind and caption (ADR-0011). An unsaved edit shows
/// the function it will have. The Fn key itself and the knob are not classified.
fn fn_overview(keymap: &Keymap, pending: &Pending, marks: &mut KeyMarks) {
    for key in keyboard::layout() {
        if key.id == "Fn" || key.kind == KeyKind::Knob {
            continue;
        }
        let Some(read) = keymap.fn_action(key) else {
            continue;
        };
        let target = inspector::target(key, WriteLayer::Fn, keymap.profile());
        let action = pending.key_edit(target).map_or(read, |edit| edit.action);
        marks.set_overview(key.id, overview::overview(key, WriteLayer::Fn, action));
    }
}

/// Amber background shared by the banners.
fn warning_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.warning.weak.color.into()),
        text_color: Some(palette.warning.weak.text),
        ..container::Style::default()
    }
}

/// Green background for the "access is set up" notice.
fn success_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.success.weak.color.into()),
        text_color: Some(palette.success.weak.text),
        ..container::Style::default()
    }
}

/// What the confirmation shows before anything is installed: the target, the rule, the next step.
fn confirm_lines() -> Vec<String> {
    vec![
        format!(
            "Install this rule as {}? It opens only the keyboard's configuration channel (interface 2); typing is not affected. To undo it later, delete that file.",
            access::RULE_DESTINATION
        ),
        access::RULE_TEXT.trim_end().to_owned(),
        "Your system asks for your password next. The app never sees it.".to_owned(),
    ]
}

/// Selectable-looking monospace block for commands and file contents.
fn code_block<'a, Message: 'a>(content: String) -> Element<'a, Message> {
    container(text(content).font(iced::Font::MONOSPACE))
        .padding(8)
        .width(Fill)
        .style(|theme: &Theme| {
            let palette = theme.extended_palette();
            container::Style {
                background: Some(palette.background.base.color.into()),
                text_color: Some(palette.background.base.text),
                border: iced::Border {
                    radius: 4.0.into(),
                    width: 1.0,
                    color: palette.background.strong.color,
                },
                ..container::Style::default()
            }
        })
        .into()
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
    use yunzii_device::{KeyAction, KeyTarget, WriteLayer};

    use super::{Section, fn_overview};
    use crate::keyboard::KeyMarks;
    use crate::overview::Kind;
    use crate::pending::Pending;
    use crate::testdata::captured_keymap;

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

    #[test]
    fn the_fn_overview_marks_every_key_but_fn_and_the_knob_and_follows_unsaved_edits() {
        let keymap = captured_keymap();
        let mut marks = KeyMarks::default();
        fn_overview(&keymap, &Pending::default(), &mut marks);
        assert_eq!(marks.overview("Fn"), None);
        assert_eq!(marks.overview("Knob"), None);
        let f1 = marks.overview("F1").unwrap();
        assert_eq!((f1.kind, f1.caption), (Kind::Yours, Some("My PC")));
        let one = marks.overview("1").unwrap();
        assert_eq!((one.kind, one.caption), (Kind::BuiltIn, Some("BT 1")));
        assert_eq!(marks.overview("Q").unwrap().kind, Kind::Unassigned);

        let mut pending = Pending::default();
        let q = crate::keyboard::key("Q").unwrap();
        let target = KeyTarget {
            layer: WriteLayer::Fn,
            profile: keymap.profile(),
            column: usize::from(q.column),
            row: usize::from(q.row),
        };
        pending.set_key(target, KeyAction::Keyboard(0x46), KeyAction::Unassigned);
        let mut marks = KeyMarks::default();
        fn_overview(&keymap, &pending, &mut marks);
        let shown = marks.overview("Q").unwrap();
        assert_eq!((shown.kind, shown.caption), (Kind::Yours, Some("PrtSc")));
    }
}
