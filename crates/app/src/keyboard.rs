//! The keyboard picture (UX 0001): a pure layout of the 75% board with its knob, and a canvas
//! widget that draws it and reports which key was clicked.
//!
//! The layout and the hit-testing are plain data and arithmetic, so they are unit-tested without
//! a window. Only `Keyboard::draw` touches the renderer.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use crate::overview::{Kind, Overview};
use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::{Alignment, Color, Event, Point, Rectangle, Renderer, Size, Theme, alignment};

/// Stable name of a key, unique across the board.
pub type KeyId = &'static str;

/// Board width and height in key units (1u is a standard key).
const WIDTH_UNITS: f32 = 16.0;
const HEIGHT_UNITS: f32 = 6.0;
/// Largest key unit in pixels, so the board stays a sensible size in a big window.
const MAX_UNIT: f32 = 58.0;
/// Space kept around each key, in pixels (per side).
const KEY_MARGIN: f32 = 2.0;

/// What a position on the board is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Normal,
    /// Keys the firmware reserves (Fn and Space): drawn with a dashed border.
    System,
    /// The rotary knob: round.
    Knob,
}

/// One key (or the knob) and where it sits, in key units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub id: KeyId,
    pub label: &'static str,
    pub kind: KeyKind,
    pub row: u8,
    /// The matrix column the firmware stores this key under (ADR-0009): the keymap table entry
    /// for the key is at `(column, row)`.
    pub column: u8,
    pub x: f32,
    pub width: f32,
}

enum Cell {
    Key(KeyId, &'static str, f32),
    Gap(f32),
    /// Matrix columns that hold no physical key.
    Skip(u8),
    Knob,
}

const fn k(label: &'static str) -> Cell {
    Cell::Key(label, label, 1.0)
}

const fn w(label: &'static str, width: f32) -> Cell {
    Cell::Key(label, label, width)
}

const fn named(id: KeyId, label: &'static str, width: f32) -> Cell {
    Cell::Key(id, label, width)
}

/// The B75 Pro rows, as in `docs/ux/0001-app-shell/final.html`. Every row is 16u wide.
const ROWS: [&[Cell]; 6] = [
    &[
        k("Esc"),
        k("F1"),
        k("F2"),
        k("F3"),
        k("F4"),
        k("F5"),
        k("F6"),
        k("F7"),
        k("F8"),
        k("F9"),
        k("F10"),
        k("F11"),
        k("F12"),
        k("Del"),
        Cell::Gap(1.0),
        Cell::Knob,
    ],
    &[
        k("`"),
        k("1"),
        k("2"),
        k("3"),
        k("4"),
        k("5"),
        k("6"),
        k("7"),
        k("8"),
        k("9"),
        k("0"),
        k("-"),
        k("="),
        w("Backspace", 2.0),
        k("Ins"),
    ],
    &[
        w("Tab", 1.5),
        k("Q"),
        k("W"),
        k("E"),
        k("R"),
        k("T"),
        k("Y"),
        k("U"),
        k("I"),
        k("O"),
        k("P"),
        k("["),
        k("]"),
        w("\\", 1.5),
        k("End"),
    ],
    &[
        w("Caps", 1.75),
        k("A"),
        k("S"),
        k("D"),
        k("F"),
        k("G"),
        k("H"),
        k("J"),
        k("K"),
        k("L"),
        k(";"),
        k("'"),
        Cell::Skip(1),
        w("Enter", 2.25),
        k("PgUp"),
    ],
    &[
        named("LShift", "Shift", 2.25),
        Cell::Skip(1),
        k("Z"),
        k("X"),
        k("C"),
        k("V"),
        k("B"),
        k("N"),
        k("M"),
        k(","),
        k("."),
        k("/"),
        named("RShift", "Shift", 1.75),
        named("Up", "↑", 1.0),
        k("PgDn"),
    ],
    &[
        named("LCtrl", "Ctrl", 1.25),
        Cell::Skip(1),
        named("Win", "Win", 1.25),
        named("LAlt", "Alt", 1.25),
        Cell::Skip(2),
        w("Space", 6.25),
        Cell::Skip(2),
        named("RAlt", "Alt", 1.0),
        k("Fn"),
        named("RCtrl", "Ctrl", 1.0),
        named("Left", "←", 1.0),
        named("Down", "↓", 1.0),
        named("Right", "→", 1.0),
    ],
];

static LAYOUT: LazyLock<Vec<Key>> = LazyLock::new(|| {
    let mut keys = Vec::new();
    for (row, cells) in (0u8..).zip(ROWS) {
        let mut x = 0.0;
        let mut column = 0u8;
        for cell in cells {
            match *cell {
                Cell::Gap(width) => x += width,
                Cell::Skip(count) => column += count,
                Cell::Knob => {
                    keys.push(Key {
                        id: "Knob",
                        label: "Knob",
                        kind: KeyKind::Knob,
                        row,
                        column,
                        x,
                        width: 1.0,
                    });
                    x += 1.0;
                    column += 1;
                }
                Cell::Key(id, label, width) => {
                    let kind = if matches!(id, "Fn" | "Space") {
                        KeyKind::System
                    } else {
                        KeyKind::Normal
                    };
                    keys.push(Key {
                        id,
                        label,
                        kind,
                        row,
                        column,
                        x,
                        width,
                    });
                    x += width;
                    column += 1;
                }
            }
        }
    }
    keys
});

/// Every key of the board, row by row.
pub fn layout() -> &'static [Key] {
    &LAYOUT
}

/// The key with this id, if the board has one.
pub fn key(id: KeyId) -> Option<&'static Key> {
    layout().iter().find(|key| key.id == id)
}

/// The key stored at a matrix position, if the board has one there.
pub fn key_at_position(column: usize, row: usize) -> Option<&'static Key> {
    layout()
        .iter()
        .find(|key| usize::from(key.column) == column && usize::from(key.row) == row)
}

/// Where the board sits inside a drawing area: one key unit in pixels, and the top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    unit: f32,
    origin: Point,
}

impl Scale {
    /// The largest board that fits the area, centred horizontally and aligned to the top.
    pub fn fit(area: Size) -> Self {
        let unit = (area.width / WIDTH_UNITS)
            .min(area.height / HEIGHT_UNITS)
            .clamp(0.0, MAX_UNIT);
        Self {
            unit,
            origin: Point::new((area.width - unit * WIDTH_UNITS) / 2.0, 0.0),
        }
    }

    /// The pixel area a key occupies, margin included.
    fn cell(self, key: &Key) -> Rectangle {
        Rectangle {
            x: self.origin.x + key.x * self.unit,
            y: self.origin.y + f32::from(key.row) * self.unit,
            width: key.width * self.unit,
            height: self.unit,
        }
    }

    /// The key under a point, if any. The knob is round; the gaps hold no key.
    pub fn key_at(self, point: Point) -> Option<&'static Key> {
        layout().iter().find(|key| {
            let cell = self.cell(key);
            match key.kind {
                KeyKind::Knob => {
                    let centre = cell.center();
                    let radius = cell.width / 2.0;
                    radius > 0.0 && centre.distance(point) <= radius
                }
                _ => cell.contains(point),
            }
        })
    }
}

/// Which keys look different from the plain ones. Filled in by the keymap sections (ADR-0005).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct KeyMarks {
    modified: HashSet<KeyId>,
    disabled: HashSet<KeyId>,
    /// The Fn layer overview: what kind of entry each key holds and its caption (ADR-0011).
    overview: HashMap<KeyId, Overview>,
}

impl KeyMarks {
    /// Marks a key as changed from its default.
    pub fn mark_modified(&mut self, id: KeyId) {
        self.modified.insert(id);
    }

    /// Shows `key` in the overview with its kind and caption.
    pub fn set_overview(&mut self, id: KeyId, overview: Overview) {
        self.overview.insert(id, overview);
    }

    pub fn overview(&self, id: KeyId) -> Option<Overview> {
        self.overview.get(id).copied()
    }

    /// Forgets every modified marker.
    pub fn clear_modified(&mut self) {
        self.modified.clear();
    }

    pub fn is_modified(&self, id: KeyId) -> bool {
        self.modified.contains(id)
    }

    pub fn is_disabled(&self, id: KeyId) -> bool {
        self.disabled.contains(id)
    }
}

/// The keyboard as an iced canvas program.
pub struct Keyboard<Message> {
    pub selected: Option<KeyId>,
    pub marks: KeyMarks,
    pub on_select: fn(KeyId) -> Message,
}

impl<Message> canvas::Program<Message> for Keyboard<Message> {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event else {
            return None;
        };
        let key = Scale::fit(bounds.size()).key_at(cursor.position_in(bounds)?)?;
        Some(Action::publish((self.on_select)(key.id)).and_capture())
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        let palette = theme.extended_palette();
        let accent = palette.primary.strong.color;
        let scale = Scale::fit(bounds.size());
        let mut frame = Frame::new(renderer, bounds.size());
        for key in layout() {
            let disabled = self.marks.is_disabled(key.id);
            let shown = self.marks.overview(key.id);
            let unassigned = shown.is_some_and(|shown| shown.kind == Kind::Unassigned);
            let fade = if disabled || unassigned { 0.5 } else { 1.0 };
            let cell = scale.cell(key);
            let area = Rectangle {
                x: cell.x + KEY_MARGIN,
                y: cell.y + KEY_MARGIN,
                width: (cell.width - 2.0 * KEY_MARGIN).max(0.0),
                height: (cell.height - 2.0 * KEY_MARGIN).max(0.0),
            };
            let shape = if key.kind == KeyKind::Knob {
                Path::circle(area.center(), area.width / 2.0)
            } else {
                Path::rounded_rectangle(area.position(), area.size(), 7.0.into())
            };
            let built_in = shown.is_some_and(|shown| shown.kind == Kind::BuiltIn);
            let fill = if built_in {
                palette.background.strong.color
            } else {
                palette.background.weak.color
            };
            frame.fill(&shape, with_alpha(fill, fade));
            let mut border = Stroke::default()
                .with_color(with_alpha(palette.background.strong.color, fade))
                .with_width(1.0);
            if key.kind == KeyKind::System || built_in {
                border.line_dash = LineDash {
                    segments: &[4.0, 3.0],
                    offset: 0,
                };
            }
            frame.stroke(&shape, border);
            let captioned = shown.is_some_and(|shown| shown.caption.is_some());
            let label_y = if captioned {
                area.center().y - scale.unit * 0.1
            } else {
                area.center().y
            };
            let label = Text {
                content: key.label.to_owned(),
                position: Point::new(area.center().x, label_y),
                color: with_alpha(palette.background.weak.text, fade),
                size: (scale.unit * 0.26).into(),
                align_x: Alignment::Center.into(),
                align_y: alignment::Vertical::Center,
                ..Text::default()
            };
            frame.fill_text(label);
            if let Some(shown) = shown {
                draw_caption(&mut frame, shown, area, scale.unit, palette, fade, accent);
            }
            if disabled {
                let y = area.center().y;
                frame.stroke(
                    &Path::line(
                        Point::new(area.x + 6.0, y),
                        Point::new(area.x + area.width - 6.0, y),
                    ),
                    Stroke::default()
                        .with_color(palette.background.weak.text)
                        .with_width(1.5),
                );
            }
            if self.marks.is_modified(key.id) {
                frame.fill(
                    &Path::circle(Point::new(area.x + area.width - 6.0, area.y + 6.0), 3.5),
                    accent,
                );
            }
            if self.selected == Some(key.id) {
                frame.stroke(&shape, Stroke::default().with_color(accent).with_width(3.0));
            }
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> mouse::Interaction {
        let over_key = cursor
            .position_in(bounds)
            .and_then(|point| Scale::fit(bounds.size()).key_at(point))
            .is_some();
        if over_key {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

/// The overview marks of a key: the caption under the label and, for a key the user can change,
/// an accent bar along its bottom edge.
fn draw_caption(
    frame: &mut Frame,
    shown: Overview,
    area: Rectangle,
    unit: f32,
    palette: &iced::theme::palette::Extended,
    fade: f32,
    accent: Color,
) {
    if shown.kind == Kind::Yours {
        frame.fill(
            &Path::rounded_rectangle(
                Point::new(area.x + 4.0, area.y + area.height - 5.0),
                Size::new((area.width - 8.0).max(0.0), 3.0),
                1.5.into(),
            ),
            accent,
        );
    }
    let Some(caption) = shown.caption else {
        return;
    };
    let size = unit * 0.2;
    frame.fill_text(Text {
        content: fit(caption, area.width, size),
        position: Point::new(area.center().x, area.center().y + unit * 0.17),
        color: with_alpha(palette.background.weak.text, fade),
        size: size.into(),
        align_x: Alignment::Center.into(),
        align_y: alignment::Vertical::Center,
        ..Text::default()
    });
}

/// `caption` cut with an ellipsis so that it fits `width` at text `size` (about 0.55 em a
/// character). Never wrapped.
fn fit(caption: &str, width: f32, size: f32) -> String {
    let cost = size * 0.55;
    let mut used = 0.0;
    let mut fitting = 0;
    for _ in caption.chars() {
        used += cost;
        if used > width {
            break;
        }
        fitting += 1;
    }
    if fitting == caption.chars().count() {
        return caption.to_owned();
    }
    let kept: String = caption.chars().take(fitting.saturating_sub(1)).collect();
    format!("{kept}…")
}

fn with_alpha(color: Color, alpha: f32) -> Color {
    Color {
        a: color.a * alpha,
        ..color
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use iced::{Point, Size};

    use yunzii_device::{FirmwareFunction, KeyAction};

    use super::{KeyKind, KeyMarks, Scale, fit, layout};
    use crate::testdata::captured_base_table;

    const EPSILON: f32 = 1e-4;

    #[test]
    fn every_row_is_sixteen_units_wide_with_the_knob_in_the_first() {
        for row in 0..6u8 {
            let end = layout()
                .iter()
                .filter(|key| key.row == row)
                .map(|key| key.x + key.width)
                .fold(0.0, f32::max);
            assert!((end - 16.0).abs() < EPSILON, "row {row} ends at {end}");
        }
        let knobs: Vec<_> = layout()
            .iter()
            .filter(|key| key.kind == KeyKind::Knob)
            .collect();
        assert_eq!(knobs.len(), 1);
        assert_eq!(knobs[0].row, 0);
    }

    /// The HID keyboard usage each drawn key must hold in the table.
    fn usage_of(id: &str) -> Option<u8> {
        let usage = match id {
            "Esc" => 0x29,
            "Del" => 0x4C,
            "Backspace" => 0x2A,
            "Ins" => 0x49,
            "Tab" => 0x2B,
            "End" => 0x4D,
            "Caps" => 0x39,
            "Enter" => 0x28,
            "PgUp" => 0x4B,
            "PgDn" => 0x4E,
            "Space" => 0x2C,
            "Up" => 0x52,
            "Down" => 0x51,
            "Left" => 0x50,
            "Right" => 0x4F,
            "LCtrl" => 0xE0,
            "LShift" => 0xE1,
            "LAlt" => 0xE2,
            "Win" => 0xE3,
            "RCtrl" => 0xE4,
            "RShift" => 0xE5,
            "RAlt" => 0xE6,
            "`" => 0x35,
            "-" => 0x2D,
            "=" => 0x2E,
            "[" => 0x2F,
            "]" => 0x30,
            "\\" => 0x31,
            ";" => 0x33,
            "'" => 0x34,
            "," => 0x36,
            "." => 0x37,
            "/" => 0x38,
            "0" => 0x27,
            digit @ ("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9") => {
                0x1E + digit.as_bytes()[0] - b'1'
            }
            function if function.len() > 1 && function.starts_with('F') => {
                let number: u8 = function[1..].parse().ok()?;
                0x3A + number - 1
            }
            letter if letter.len() == 1 && letter.as_bytes()[0].is_ascii_uppercase() => {
                0x04 + letter.as_bytes()[0] - b'A'
            }
            _ => return None,
        };
        Some(usage)
    }

    #[test]
    fn every_key_sits_at_the_matrix_position_the_keyboard_stores_it_under() {
        let table = captured_base_table();
        for key in layout() {
            let action = table
                .action(usize::from(key.column), usize::from(key.row))
                .unwrap();
            match key.id {
                "Fn" => assert_eq!(action, KeyAction::Function(FirmwareFunction::Fn)),
                "Knob" => assert_ne!(action, KeyAction::Unassigned, "knob press"),
                id => assert_eq!(
                    action,
                    KeyAction::Keyboard(
                        usage_of(id).unwrap_or_else(|| panic!("no usage for {id}"))
                    ),
                    "{id}"
                ),
            }
        }
    }

    #[test]
    fn matrix_positions_are_unique() {
        let positions: HashSet<_> = layout().iter().map(|key| (key.column, key.row)).collect();
        assert_eq!(positions.len(), layout().len());
    }

    #[test]
    fn key_ids_are_unique() {
        let ids: HashSet<_> = layout().iter().map(|key| key.id).collect();
        assert_eq!(ids.len(), layout().len());
    }

    #[test]
    fn keys_never_overlap() {
        for (i, a) in layout().iter().enumerate() {
            for b in &layout()[i + 1..] {
                if a.row == b.row {
                    let apart = a.x + a.width <= b.x + EPSILON || b.x + b.width <= a.x + EPSILON;
                    assert!(apart, "{} overlaps {}", a.id, b.id);
                }
            }
        }
    }

    #[test]
    fn fn_and_space_are_system_keys() {
        for key in layout() {
            let expected = matches!(key.id, "Fn" | "Space");
            assert_eq!(key.kind == KeyKind::System, expected, "{}", key.id);
        }
    }

    #[test]
    fn the_board_fits_the_area_and_stays_centred() {
        let scale = Scale::fit(Size::new(800.0, 600.0));
        assert!((scale.unit - 50.0).abs() < EPSILON);
        assert!(scale.origin.x.abs() < EPSILON);
        let wide = Scale::fit(Size::new(2000.0, 600.0));
        assert!((wide.unit - 58.0).abs() < EPSILON);
        assert!((wide.origin.x - (2000.0 - 58.0 * 16.0) / 2.0).abs() < EPSILON);
        let short = Scale::fit(Size::new(800.0, 180.0));
        assert!((short.unit - 30.0).abs() < EPSILON);
    }

    #[test]
    fn clicking_the_centre_of_a_key_finds_that_key() {
        let scale = Scale::fit(Size::new(900.0, 400.0));
        for key in layout() {
            let centre = scale.cell(key).center();
            assert_eq!(scale.key_at(centre).map(|found| found.id), Some(key.id));
        }
    }

    #[test]
    fn gaps_corners_and_outside_hold_no_key() {
        let scale = Scale::fit(Size::new(800.0, 600.0));
        let unit = scale.unit;
        // The gap between Del and the knob in the first row.
        assert!(scale.key_at(Point::new(14.5 * unit, 0.5 * unit)).is_none());
        // The corner of the knob's cell is outside the round knob.
        assert!(
            scale
                .key_at(Point::new(15.02 * unit, 0.02 * unit))
                .is_none()
        );
        assert!(scale.key_at(Point::new(-1.0, -1.0)).is_none());
        assert!(scale.key_at(Point::new(10.0, 7.0 * unit)).is_none());
    }

    #[test]
    fn an_empty_area_has_no_keys_to_hit() {
        let scale = Scale::fit(Size::new(0.0, 0.0));
        assert!(scale.key_at(Point::new(0.0, 0.0)).is_none());
    }

    #[test]
    fn marks_track_modified_keys_until_cleared() {
        let mut marks = KeyMarks::default();
        assert!(!marks.is_modified("Q"));
        marks.mark_modified("Q");
        assert!(marks.is_modified("Q"));
        assert!(!marks.is_disabled("Q"));
        marks.clear_modified();
        assert!(!marks.is_modified("Q"));
    }

    #[test]
    fn a_caption_is_cut_with_an_ellipsis_when_it_does_not_fit() {
        assert_eq!(fit("Bri +", 60.0, 10.0), "Bri +");
        assert_eq!(fit("Windows key", 30.0, 10.0), "Wind…");
        assert_eq!(fit("Anything", 1.0, 10.0), "…");
    }

    #[test]
    fn a_key_can_carry_an_overview() {
        use crate::overview::{Kind, Overview};
        let mut marks = KeyMarks::default();
        assert_eq!(marks.overview("Q"), None);
        let shown = Overview {
            kind: Kind::Yours,
            caption: Some("Mute"),
        };
        marks.set_overview("Q", shown);
        assert_eq!(marks.overview("Q"), Some(shown));
    }
}
