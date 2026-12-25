//! Reading and switching the active profile (ADR-0008, rule 3).
//!
//! The active profile is byte 1 of the reply to `0x85` (capture `2026-12-25-active-profile-read`).
//! A switch reads it first, sends nothing when the profile is already active, and otherwise polls
//! the same read until the keyboard reports the wanted profile.

use std::fmt;

use crate::apply::{READ_BACK, ReadBack};
use crate::keymap::BASE_LAYERS;
use crate::protocol::build_request;
use crate::report::Report;
use crate::transport::{Transport, TransportError};
use crate::write::{WriteError, build_profile_switch};

/// The command whose reply carries the active profile.
const COMMAND_STATE: u8 = 0x85;
/// Position of the active profile in that reply.
const PROFILE_INDEX: usize = 1;

/// How a profile switch ended, when nothing went wrong on the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchOutcome {
    /// The profile was already active: nothing was sent.
    Unchanged,
    /// Sent, and the keyboard now reports the wanted profile.
    Verified,
    /// Sent, but the keyboard still reports another profile.
    DidNotTake {
        /// The profile the keyboard reports.
        actual: u8,
    },
}

/// Why the active profile could not be read or switched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    /// The switch cannot be built (nothing was sent).
    Build(WriteError),
    /// The transport failed.
    Transport(TransportError),
    /// The reply is not a state reply, or names a profile the keyboard does not have.
    UnexpectedReply,
}

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Build(error) => error.fmt(f),
            Self::Transport(error) => error.fmt(f),
            Self::UnexpectedReply => f.write_str("the keyboard's state reply was not understood"),
        }
    }
}

impl std::error::Error for ProfileError {}

impl From<TransportError> for ProfileError {
    fn from(error: TransportError) -> Self {
        Self::Transport(error)
    }
}

/// Reads the active profile (`0..`[`BASE_LAYERS`]).
///
/// # Errors
///
/// [`ProfileError::Transport`] if the keyboard cannot be read, [`ProfileError::UnexpectedReply`]
/// if the reply is not a state reply or the profile is out of range.
pub fn read_active_profile<T: Transport + ?Sized>(transport: &mut T) -> Result<u8, ProfileError> {
    transport.send_feature_report(&build_request(COMMAND_STATE, 0, 0))?;
    parse_state(&transport.get_feature_report()?)
}

fn parse_state(reply: &Report) -> Result<u8, ProfileError> {
    let bytes = reply.as_bytes();
    let profile = bytes[PROFILE_INDEX];
    if bytes[0] == COMMAND_STATE && profile < BASE_LAYERS {
        Ok(profile)
    } else {
        Err(ProfileError::UnexpectedReply)
    }
}

/// Makes `profile` the active profile and checks that the keyboard reports it.
///
/// # Errors
///
/// A [`ProfileError`]. [`ProfileError::Build`] and a failed first read guarantee that nothing
/// was sent.
pub fn switch_profile<T: Transport + ?Sized>(
    transport: &mut T,
    profile: u8,
) -> Result<SwitchOutcome, ProfileError> {
    switch_profile_with(transport, profile, READ_BACK)
}

pub(crate) fn switch_profile_with<T: Transport + ?Sized>(
    transport: &mut T,
    profile: u8,
    read_back: ReadBack,
) -> Result<SwitchOutcome, ProfileError> {
    let frame = build_profile_switch(profile).map_err(ProfileError::Build)?;
    if read_active_profile(transport)? == profile {
        return Ok(SwitchOutcome::Unchanged);
    }
    transport.send_feature_report(&frame)?;
    let mut actual = profile;
    for _ in 0..read_back.attempts.max(1) {
        std::thread::sleep(read_back.delay);
        actual = read_active_profile(transport)?;
        if actual == profile {
            return Ok(SwitchOutcome::Verified);
        }
    }
    Ok(SwitchOutcome::DidNotTake { actual })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{ProfileError, SwitchOutcome, read_active_profile, switch_profile_with};
    use crate::apply::ReadBack;
    use crate::keymap::BASE_LAYERS;
    use crate::protocol::build_request;
    use crate::report::Report;
    use crate::transport::{MockTransport, TransportError};
    use crate::write::{WriteError, build_profile_switch};

    const CAPTURE: &str =
        include_str!("../../../docs/research/protocol/captures/2026-12-25-active-profile-read.txt");

    const FAST: ReadBack = ReadBack {
        attempts: 3,
        delay: Duration::ZERO,
    };

    fn state(command: u8, profile: u8) -> Report {
        let mut bytes = [0u8; 64];
        bytes[0] = command;
        bytes[1] = profile;
        Report::from_array(bytes)
    }

    #[test]
    fn reads_the_profile_from_byte_one_of_the_state_reply() {
        let mut mock = MockTransport::with_replies([Ok(state(0x85, 1))]);
        assert_eq!(read_active_profile(&mut mock), Ok(1));
        assert_eq!(mock.sent(), [build_request(0x85, 0, 0)]);
    }

    #[test]
    fn reads_the_captured_replies_as_profile_one_then_two() {
        let replies: Vec<Report> = CAPTURE
            .lines()
            .filter_map(|line| line.strip_prefix("85 -> "))
            .map(|hex| {
                let mut bytes = [0u8; 64];
                for (slot, byte) in bytes.iter_mut().zip(hex.split_whitespace().take(8)) {
                    *slot = u8::from_str_radix(byte, 16).unwrap();
                }
                Report::from_array(bytes)
            })
            .collect();
        assert_eq!(replies.len(), 2);
        let mut mock = MockTransport::with_replies(replies.into_iter().map(Ok));
        assert_eq!(read_active_profile(&mut mock), Ok(0));
        assert_eq!(read_active_profile(&mut mock), Ok(1));
    }

    #[test]
    fn refuses_a_reply_that_is_not_a_state_reply_or_names_no_profile() {
        for reply in [
            Ok(state(0x86, 0)),
            Ok(state(0x85, BASE_LAYERS)),
            Ok(state(0x85, 0xFF)),
        ] {
            let mut mock = MockTransport::with_replies([reply]);
            assert_eq!(
                read_active_profile(&mut mock),
                Err(ProfileError::UnexpectedReply)
            );
        }
    }

    #[test]
    fn an_already_active_profile_sends_nothing_but_the_read() {
        let mut mock = MockTransport::with_replies([Ok(state(0x85, 1))]);
        assert_eq!(
            switch_profile_with(&mut mock, 1, FAST),
            Ok(SwitchOutcome::Unchanged)
        );
        assert_eq!(mock.sent(), [build_request(0x85, 0, 0)]);
    }

    #[test]
    fn a_switch_is_sent_once_and_verified_when_the_keyboard_reports_it() {
        let mut mock = MockTransport::with_replies([
            Ok(state(0x85, 0)),
            Ok(state(0x85, 0)),
            Ok(state(0x85, 1)),
        ]);
        assert_eq!(
            switch_profile_with(&mut mock, 1, FAST),
            Ok(SwitchOutcome::Verified)
        );
        let sent = mock.sent();
        assert_eq!(sent.len(), 4);
        assert_eq!(sent[1], build_profile_switch(1).unwrap());
    }

    #[test]
    fn a_switch_that_never_shows_is_reported_with_the_actual_profile() {
        let mut mock = MockTransport::with_replies([
            Ok(state(0x85, 0)),
            Ok(state(0x85, 0)),
            Ok(state(0x85, 0)),
            Ok(state(0x85, 0)),
        ]);
        assert_eq!(
            switch_profile_with(&mut mock, 1, FAST),
            Ok(SwitchOutcome::DidNotTake { actual: 0 })
        );
    }

    #[test]
    fn a_profile_the_keyboard_does_not_have_sends_and_reads_nothing() {
        let mut mock = MockTransport::default();
        assert_eq!(
            switch_profile_with(&mut mock, BASE_LAYERS, FAST),
            Err(ProfileError::Build(WriteError::InvalidProfile(BASE_LAYERS)))
        );
        assert_eq!(mock.sent(), []);
    }

    #[test]
    fn a_failed_first_read_sends_no_switch() {
        let mut mock = MockTransport::with_replies([Err(TransportError::Disconnected)]);
        assert_eq!(
            switch_profile_with(&mut mock, 1, FAST),
            Err(ProfileError::Transport(TransportError::Disconnected))
        );
        assert_eq!(mock.sent().len(), 1);
    }

    /// Hardware test: switches the connected keyboard through all three profiles and back to the
    /// one it was on. Opt-in: `#[ignore]` and `YUNZII_ALLOW_PROFILE_SWITCH=1`. It sends only the
    /// `0x05` profile switch and the read commands, and restores the original profile even when
    /// a step fails.
    #[test]
    #[ignore = "switches the profile of a connected keyboard"]
    fn switches_through_all_profiles_on_the_keyboard_and_returns_to_the_first() {
        use super::switch_profile;
        use crate::{HidApiTransport, Transport, enumerate_hid_devices, select_config_interface};

        if std::env::var_os("YUNZII_ALLOW_PROFILE_SWITCH").is_none_or(|v| v != "1") {
            eprintln!("YUNZII_ALLOW_PROFILE_SWITCH=1 is not set: nothing was sent");
            return;
        }
        let devices = enumerate_hid_devices().unwrap();
        let mut transport =
            HidApiTransport::open(select_config_interface(&devices).unwrap()).unwrap();
        let original = read_active_profile(&mut transport).unwrap();
        let mut results = Vec::new();
        for profile in (0..BASE_LAYERS).filter(|p| *p != original) {
            let outcome = switch_profile(&mut transport, profile);
            let read = read_active_profile(&mut transport);
            eprintln!("switch to {profile}: {outcome:?}, reads {read:?}");
            results.push((profile, outcome, read));
        }
        let back = switch_profile(&mut transport, original);
        let after = read_active_profile(&mut transport);
        eprintln!("back to {original}: {back:?}, reads {after:?}");
        transport
            .send_feature_report(&build_request(0x86, 0, 0))
            .unwrap();
        transport.get_feature_report().unwrap();
        for (profile, outcome, read) in results {
            assert_eq!(outcome, Ok(SwitchOutcome::Verified), "profile {profile}");
            assert_eq!(read, Ok(profile));
        }
        assert_eq!(back, Ok(SwitchOutcome::Verified));
        assert_eq!(after, Ok(original));
    }
}
