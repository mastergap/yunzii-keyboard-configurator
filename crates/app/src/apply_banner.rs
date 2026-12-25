//! The banner that reports an apply and offers Restore (UX 0003 Option A).

use iced::widget::{Space, button, column, container, row, text};
use iced::{Element, Fill, Theme};

use crate::assignments::{describe, describe_lighting_change};
use crate::writing::{Apply, NotWritten, Report, Verdict, key_name, result_text};

/// The messages the banner's buttons send.
pub struct Actions<Message> {
    pub retry: Message,
    pub restore: Message,
    pub confirm: Message,
    pub cancel: Message,
    pub details: Message,
    pub dismiss: Message,
    pub reread: Message,
}

/// How serious the banner looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    Busy,
    Good,
    Bad,
}

/// What the banner says and which buttons it has.
struct Content {
    tone: Tone,
    message: String,
    buttons: Vec<Button>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Button {
    TryAgain,
    Restore,
    Undo,
    ConfirmRestore,
    Cancel,
    Details,
    Dismiss,
    Reread,
}

impl Button {
    const fn label(self) -> &'static str {
        match self {
            Self::TryAgain => "Try again",
            Self::Restore => "Restore previous",
            Self::Undo => "Undo these changes",
            Self::ConfirmRestore => "Restore",
            Self::Cancel => "Cancel",
            Self::Details => "Details",
            Self::Dismiss => "Dismiss",
            Self::Reread => "Read keyboard again",
        }
    }
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// The words and buttons for a state, or `None` when nothing needs saying.
fn content(apply: &Apply) -> Option<Content> {
    Some(match apply {
        Apply::Idle => return None,
        Apply::Writing(count) => Content {
            tone: Tone::Busy,
            message: format!(
                "Writing {}… Keep the keyboard plugged in. A restore point was saved first.",
                plural(*count, "change", "changes")
            ),
            buttons: Vec::new(),
        },
        Apply::Restoring => Content {
            tone: Tone::Busy,
            message: "Restoring the previous settings… Keep the keyboard plugged in.".to_owned(),
            buttons: Vec::new(),
        },
        Apply::NotWritten(NotWritten::Stale) => Content {
            tone: Tone::Busy,
            message: "Nothing was written. The keyboard changed since the app last read it (another program?). Read it again, then apply your edits.".to_owned(),
            buttons: vec![Button::Reread],
        },
        Apply::NotWritten(NotWritten::Failed(reason)) => Content {
            tone: Tone::Bad,
            message: format!("Nothing was written. {reason}"),
            buttons: vec![Button::Dismiss],
        },
        Apply::Restored(count) => Content {
            tone: Tone::Good,
            message: format!(
                "Previous settings restored and checked. Your {} gone; re-make them if you still want them.",
                plural(*count, "edit is", "edits are")
            ),
            buttons: vec![Button::Dismiss],
        },
        Apply::RestoreFailed(reason) => Content {
            tone: Tone::Bad,
            message: format!("Restoring did not finish. {reason} Some keys may not have gone back."),
            buttons: vec![Button::Reread],
        },
        Apply::Done(report) => done_content(report),
    })
}

fn done_content(report: &Report) -> Content {
    if report.confirming {
        return Content {
            tone: Tone::Busy,
            message: "Restore the settings from the restore point taken before these changes? The keyboard is read again to check.".to_owned(),
            buttons: vec![Button::ConfirmRestore, Button::Cancel],
        };
    }
    let can_restore = !report.undo().is_empty() || report.undo_lighting().is_some();
    let problem = report.problem();
    let skipped = report.not_attempted();
    let left = if skipped == 0 {
        String::new()
    } else {
        format!(
            " {} not attempted and still unsaved.",
            plural(skipped, "change was", "changes were")
        )
    };
    let (tone, message, mut buttons) = match (report.verdict(), problem) {
        (Verdict::Verified, _) => (
            Tone::Good,
            format!(
                "{} written and checked. A restore point is kept.",
                plural(report.change_count(), "change", "changes")
            ),
            vec![Button::Undo, Button::Dismiss],
        ),
        (Verdict::DidNotTake, Some((name, _))) => (
            Tone::Bad,
            format!("1 change did not take. {name} does not hold the new setting.{left}"),
            vec![Button::TryAgain, Button::Restore, Button::Details],
        ),
        (Verdict::Unknown, Some((name, _))) => (
            Tone::Bad,
            format!(
                "The connection dropped while writing. {name} may or may not have changed.{left} Reconnect, then restore or try again."
            ),
            vec![Button::Restore, Button::TryAgain, Button::Details],
        ),
        (_, Some((name, result))) => (
            Tone::Bad,
            format!("{name} was not written ({result}).{left}"),
            vec![Button::TryAgain, Button::Restore, Button::Details],
        ),
        (_, None) => (Tone::Good, String::new(), vec![Button::Dismiss]),
    };
    if !can_restore {
        buttons.retain(|button| *button != Button::Restore);
    }
    if tone == Tone::Bad {
        buttons.push(Button::Dismiss);
    }
    Content {
        tone,
        message,
        buttons,
    }
}

pub(crate) fn tone_style(tone: Tone) -> fn(&Theme) -> container::Style {
    match tone {
        Tone::Busy => |theme| {
            let palette = theme.extended_palette();
            container::Style {
                background: Some(palette.warning.weak.color.into()),
                text_color: Some(palette.warning.weak.text),
                ..container::Style::default()
            }
        },
        Tone::Good => |theme| {
            let palette = theme.extended_palette();
            container::Style {
                background: Some(palette.success.weak.color.into()),
                text_color: Some(palette.success.weak.text),
                ..container::Style::default()
            }
        },
        Tone::Bad => |theme| {
            let palette = theme.extended_palette();
            container::Style {
                background: Some(palette.danger.weak.color.into()),
                text_color: Some(palette.danger.weak.text),
                ..container::Style::default()
            }
        },
    }
}

/// The per-key table of a finished apply.
fn details<'a, Message: 'a>(report: &'a Report) -> Element<'a, Message> {
    let mut table = column![
        row![
            text("Key").width(110),
            text("Was").width(120),
            text("Now").width(120),
            text("Result")
        ]
        .spacing(8)
    ]
    .spacing(2);
    for (edit, result) in report.edits.iter().zip(&report.results) {
        table = table.push(
            row![
                text(key_name(edit)).width(110),
                text(describe(edit.was)).width(120),
                text(describe(edit.action)).width(120),
                text(result_text(result)),
            ]
            .spacing(8),
        );
    }
    if let Some((edit, result)) = &report.lighting {
        let (was, now) = describe_lighting_change(edit.was, edit.wanted);
        table = table.push(
            row![
                text("Lighting").width(110),
                text(was).width(120),
                text(now).width(120),
                text(result.text()),
            ]
            .spacing(8),
        );
    }
    table
        .push(text(format!(
            "Restore point: {}. It stays on this computer.",
            report.restore_point
        )))
        .into()
}

/// The banner for `apply`, or `None` while there is nothing to report.
pub fn view<'a, Message: Clone + 'a>(
    apply: &'a Apply,
    actions: &Actions<Message>,
) -> Option<Element<'a, Message>> {
    let content = content(apply)?;
    let mut buttons = row![].spacing(12);
    for kind in content.buttons {
        let message = match kind {
            Button::TryAgain => actions.retry.clone(),
            Button::Restore | Button::Undo => actions.restore.clone(),
            Button::ConfirmRestore => actions.confirm.clone(),
            Button::Cancel => actions.cancel.clone(),
            Button::Details => actions.details.clone(),
            Button::Dismiss => actions.dismiss.clone(),
            Button::Reread => actions.reread.clone(),
        };
        let style = if matches!(
            kind,
            Button::TryAgain | Button::ConfirmRestore | Button::Reread
        ) {
            button::primary
        } else {
            button::secondary
        };
        buttons = buttons.push(button(kind.label()).style(style).on_press(message));
    }
    let mut lines = column![
        row![text(content.message), Space::new().width(Fill), buttons]
            .spacing(12)
            .align_y(iced::Center)
    ]
    .spacing(8);
    if let Apply::Done(report) = apply
        && report.details
    {
        lines = lines.push(details(report));
    }
    Some(
        container(lines)
            .padding(12)
            .width(Fill)
            .style(tone_style(content.tone))
            .into(),
    )
}
