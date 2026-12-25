//! Switching the keyboard's active profile from the top bar (ADR-0010, UX 0005 Option A).
//!
//! The switch itself is `yunzii_device::switch_profile`, which reads first, sends only when
//! needed and checks the result. This module keeps what the user is told.

use iced::widget::{Space, button, container, row, text};
use iced::{Element, Fill};
use yunzii_device::{ProfileError, SwitchOutcome, switch_profile};

use crate::apply_banner::{Tone, tone_style};
use crate::writing::with_keyboard;

/// Where a switch stands, for the banner under the top bar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Switch {
    #[default]
    Idle,
    /// The switch to this profile (`0..`) is running.
    Switching(u8),
    /// The keyboard reports this profile.
    Verified(u8),
    /// The keyboard still reports `actual` after a switch to `wanted`.
    DidNotTake { wanted: u8, actual: u8 },
    /// The switch could not be done or checked; the text says why.
    Failed(String),
}

impl Switch {
    /// The state after a switch to `wanted` finished with `result`.
    pub fn finished(wanted: u8, result: Result<SwitchOutcome, String>) -> Self {
        match result {
            Ok(SwitchOutcome::Verified | SwitchOutcome::Unchanged) => Self::Verified(wanted),
            Ok(SwitchOutcome::DidNotTake { actual }) => Self::DidNotTake { wanted, actual },
            Err(reason) => Self::Failed(reason),
        }
    }

    /// Whether a switch is running: the keyboard must not be touched by anything else.
    pub const fn is_running(&self) -> bool {
        matches!(self, Self::Switching(_))
    }
}

/// The messages the banner's buttons send.
pub struct Actions<Message> {
    pub retry: fn(u8) -> Message,
    pub dismiss: Message,
}

/// A profile's name as the user sees it (1 to 3).
pub fn name(profile: u8) -> String {
    format!("Profile {}", u16::from(profile) + 1)
}

/// What the banner says, how serious it looks, and the profile a Try again would switch to.
fn content(switch: &Switch, unsaved: u32) -> Option<(Tone, String, Option<u8>)> {
    Some(match switch {
        Switch::Idle => return None,
        Switch::Switching(to) => (
            Tone::Busy,
            format!("Switching the keyboard to {}…", name(*to)),
            None,
        ),
        Switch::Verified(to) => {
            let kept = match unsaved {
                0 => String::new(),
                1 => " Your unsaved change is kept.".to_owned(),
                n => format!(" Your {n} unsaved changes are kept."),
            };
            (
                Tone::Good,
                format!("The keyboard is on {} (checked).{kept}", name(*to)),
                None,
            )
        }
        Switch::DidNotTake { wanted, actual } => (
            Tone::Bad,
            format!(
                "The keyboard did not switch: it still reports {}. Nothing else was changed.",
                name(*actual)
            ),
            Some(*wanted),
        ),
        Switch::Failed(reason) => (
            Tone::Bad,
            format!("Could not switch the profile. {reason}"),
            None,
        ),
    })
}

/// The banner for `switch`, or `None` while there is nothing to report. `unsaved` is the number
/// of unsaved changes, which a switch keeps.
pub fn view<'a, Message: Clone + 'a>(
    switch: &Switch,
    unsaved: u32,
    actions: &Actions<Message>,
) -> Option<Element<'a, Message>> {
    let (tone, message, retry) = content(switch, unsaved)?;
    let mut buttons = row![].spacing(12);
    if let Some(wanted) = retry {
        buttons = buttons.push(
            button("Try again")
                .style(button::primary)
                .on_press((actions.retry)(wanted)),
        );
    }
    if !switch.is_running() {
        buttons = buttons.push(
            button("Dismiss")
                .style(button::secondary)
                .on_press(actions.dismiss.clone()),
        );
    }
    Some(
        container(
            row![text(message), Space::new().width(Fill), buttons]
                .spacing(12)
                .align_y(iced::Center),
        )
        .padding(12)
        .width(Fill)
        .style(tone_style(tone))
        .into(),
    )
}

fn describe(error: &ProfileError) -> String {
    format!("{error}.")
}

/// [`switch_profile`] on the real keyboard, on its own thread so the window stays responsive.
pub async fn switch_in_background(profile: u8) -> Result<SwitchOutcome, String> {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let outcome = with_keyboard(|transport| switch_profile(transport, profile))
            .and_then(|result| result.map_err(|error| describe(&error)));
        // The receiver is only gone if the app is closing; the keyboard has the answer anyway.
        let _ = sender.send(outcome);
    });
    receiver
        .await
        .unwrap_or_else(|_| Err("The profile switcher stopped unexpectedly.".to_owned()))
}

#[cfg(test)]
mod tests {
    use yunzii_device::SwitchOutcome;

    use super::{Switch, Tone, content, name};

    #[test]
    fn profiles_are_named_from_one() {
        assert_eq!(name(0), "Profile 1");
        assert_eq!(name(2), "Profile 3");
    }

    #[test]
    fn a_finished_switch_becomes_the_matching_state() {
        for outcome in [SwitchOutcome::Verified, SwitchOutcome::Unchanged] {
            assert_eq!(Switch::finished(1, Ok(outcome)), Switch::Verified(1));
        }
        assert_eq!(
            Switch::finished(1, Ok(SwitchOutcome::DidNotTake { actual: 0 })),
            Switch::DidNotTake {
                wanted: 1,
                actual: 0
            }
        );
        assert_eq!(
            Switch::finished(1, Err("gone".to_owned())),
            Switch::Failed("gone".to_owned())
        );
    }

    #[test]
    fn only_a_running_switch_is_running() {
        assert!(Switch::Switching(1).is_running());
        assert!(!Switch::Idle.is_running());
        assert!(!Switch::Verified(1).is_running());
    }

    #[test]
    fn nothing_is_said_while_idle_and_try_again_goes_to_the_wanted_profile() {
        assert!(content(&Switch::Idle, 0).is_none());
        let (tone, message, retry) = content(
            &Switch::DidNotTake {
                wanted: 2,
                actual: 0,
            },
            0,
        )
        .unwrap();
        assert_eq!(tone, Tone::Bad);
        assert!(message.contains("still reports Profile 1"));
        assert_eq!(retry, Some(2));
    }

    #[test]
    fn a_verified_switch_says_unsaved_changes_are_kept() {
        let said = |unsaved| content(&Switch::Verified(1), unsaved).unwrap().1;
        assert_eq!(said(0), "The keyboard is on Profile 2 (checked).");
        assert!(said(1).ends_with("Your unsaved change is kept."));
        assert!(said(3).ends_with("Your 3 unsaved changes are kept."));
    }
}
