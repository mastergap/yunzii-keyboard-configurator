//! The keyboard's on-board lighting state: reading it with `0x87` and building the `0x07` write
//! (ADR-0012).
//!
//! The state is seven data bytes. Only some of their meaning is known (see
//! `docs/research/protocol/write-commands.md`), so a [`LightingState`] keeps **all seven as read**
//! and every change replaces only the field that was asked for. A state that was read can always
//! be written back unchanged, and nothing here can invent a byte it did not read or validate.

use std::fmt;

use crate::protocol::{build_request, checksum};
use crate::report::{FEATURE_REPORT_LEN, Report};
use crate::transport::{Transport, TransportError};

const COMMAND_READ: u8 = 0x87;
const COMMAND_WRITE: u8 = 0x07;
/// Number of data bytes after the command byte.
const DATA_LEN: usize = 7;
/// Position of the checksum in a `0x07` frame (over bytes 0 to 7).
const CHECKSUM_INDEX: usize = 8;

const EFFECT: usize = 0;
const SPEED: usize = 1;
const BRIGHTNESS: usize = 2;
const MODE: usize = 3;
const COLOUR: usize = 4;

/// The highest brightness and speed the keyboard has.
pub const MAX_LEVEL: u8 = 4;

const WAVE: u8 = 0x04;
const COLOR_SPRING: u8 = 0x0B;

/// The lighting effect. Only the two captured ones can be chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// "Wave" (`0x04`).
    Wave,
    /// "Color Spring" (`0x0B`).
    ColorSpring,
    /// An effect the app has not captured: shown by its byte, kept as read, never chosen.
    Other(u8),
}

/// Which way the effect runs ("Light Play Mode").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// "Outward": the high nibble of the play-mode byte is `0`.
    Outward,
    /// "Inward": the high nibble is `1`.
    Inward,
}

/// Why a lighting state could not be read or changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightingError {
    /// The transport failed.
    Transport(TransportError),
    /// The reply is not a lighting reply, or a value is outside what the keyboard has.
    UnexpectedReply,
    /// A speed or brightness above [`MAX_LEVEL`].
    OutOfRange(u8),
    /// An effect that has not been captured cannot be chosen.
    EffectNotWritable(u8),
}

impl fmt::Display for LightingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => error.fmt(f),
            Self::UnexpectedReply => {
                f.write_str("the keyboard's lighting reply was not understood")
            }
            Self::OutOfRange(value) => {
                write!(f, "{value} is above the keyboard's maximum of {MAX_LEVEL}")
            }
            Self::EffectNotWritable(byte) => {
                write!(
                    f,
                    "the effect {byte:#04x} has not been captured, so it cannot be chosen"
                )
            }
        }
    }
}

impl std::error::Error for LightingError {}

impl From<TransportError> for LightingError {
    fn from(error: TransportError) -> Self {
        Self::Transport(error)
    }
}

/// The seven data bytes of the lighting state, as read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightingState {
    data: [u8; DATA_LEN],
}

impl LightingState {
    /// Reads the state from a `0x87` reply. Refuses anything that is not one, and values the
    /// keyboard does not have (speed or brightness above 4, a play mode other than 0 or 1).
    ///
    /// # Errors
    ///
    /// [`LightingError::UnexpectedReply`].
    pub fn from_reply(reply: &Report) -> Result<Self, LightingError> {
        let bytes = reply.as_bytes();
        if bytes[0] != COMMAND_READ {
            return Err(LightingError::UnexpectedReply);
        }
        let mut data = [0u8; DATA_LEN];
        data.copy_from_slice(&bytes[1..=DATA_LEN]);
        Self::from_data(data)
    }

    /// The state of seven data bytes, refused when a value is not one the keyboard has.
    pub(crate) fn from_data(data: [u8; DATA_LEN]) -> Result<Self, LightingError> {
        let valid =
            data[SPEED] <= MAX_LEVEL && data[BRIGHTNESS] <= MAX_LEVEL && data[MODE] >> 4 <= 1;
        if valid {
            Ok(Self { data })
        } else {
            Err(LightingError::UnexpectedReply)
        }
    }

    /// The seven data bytes exactly as read.
    pub(crate) const fn data(self) -> [u8; DATA_LEN] {
        self.data
    }

    /// The effect, or [`Effect::Other`] with the byte as read.
    #[must_use]
    pub const fn effect(&self) -> Effect {
        match self.data[EFFECT] {
            WAVE => Effect::Wave,
            COLOR_SPRING => Effect::ColorSpring,
            other => Effect::Other(other),
        }
    }

    /// Speed as the vendor app shows it, 0 (slowest) to 4. The keyboard stores `4 - speed`.
    #[must_use]
    pub const fn speed(&self) -> u8 {
        MAX_LEVEL - self.data[SPEED]
    }

    /// Brightness, 0 (off) to 4.
    #[must_use]
    pub const fn brightness(&self) -> u8 {
        self.data[BRIGHTNESS]
    }

    /// The direction (high nibble of byte 4).
    #[must_use]
    pub const fn direction(&self) -> Direction {
        if self.data[MODE] >> 4 == 0 {
            Direction::Outward
        } else {
            Direction::Inward
        }
    }

    /// The colour bytes as read (red, green, blue).
    #[must_use]
    pub const fn colour(&self) -> [u8; 3] {
        [
            self.data[COLOUR],
            self.data[COLOUR + 1],
            self.data[COLOUR + 2],
        ]
    }

    /// The same state with another effect.
    ///
    /// # Errors
    ///
    /// [`LightingError::EffectNotWritable`] for [`Effect::Other`]: only captured effects can be
    /// chosen.
    pub fn with_effect(mut self, effect: Effect) -> Result<Self, LightingError> {
        self.data[EFFECT] = match effect {
            Effect::Wave => WAVE,
            Effect::ColorSpring => COLOR_SPRING,
            Effect::Other(byte) => return Err(LightingError::EffectNotWritable(byte)),
        };
        Ok(self)
    }

    /// The same state with another speed (0 to 4 as the vendor app shows it).
    ///
    /// # Errors
    ///
    /// [`LightingError::OutOfRange`] above 4.
    pub fn with_speed(mut self, speed: u8) -> Result<Self, LightingError> {
        if speed > MAX_LEVEL {
            return Err(LightingError::OutOfRange(speed));
        }
        self.data[SPEED] = MAX_LEVEL - speed;
        Ok(self)
    }

    /// The same state with another brightness (0 to 4).
    ///
    /// # Errors
    ///
    /// [`LightingError::OutOfRange`] above 4.
    pub fn with_brightness(mut self, brightness: u8) -> Result<Self, LightingError> {
        if brightness > MAX_LEVEL {
            return Err(LightingError::OutOfRange(brightness));
        }
        self.data[BRIGHTNESS] = brightness;
        Ok(self)
    }

    /// The same state with another direction. The low nibble of the byte is left as read.
    #[must_use]
    pub const fn with_direction(mut self, direction: Direction) -> Self {
        let high = match direction {
            Direction::Outward => 0x00,
            Direction::Inward => 0x10,
        };
        self.data[MODE] = high | (self.data[MODE] & 0x0F);
        self
    }

    /// The same state with another colour.
    #[must_use]
    pub const fn with_colour(mut self, colour: [u8; 3]) -> Self {
        self.data[COLOUR] = colour[0];
        self.data[COLOUR + 1] = colour[1];
        self.data[COLOUR + 2] = colour[2];
        self
    }
}

/// Reads the lighting state (`0x87`).
///
/// # Errors
///
/// [`LightingError::Transport`] if the keyboard cannot be read, [`LightingError::UnexpectedReply`]
/// for a reply that is not a lighting state.
pub fn read_lighting<T: Transport + ?Sized>(
    transport: &mut T,
) -> Result<LightingState, LightingError> {
    transport.send_feature_report(&build_request(COMMAND_READ, 0, 0))?;
    LightingState::from_reply(&transport.get_feature_report()?)
}

/// Builds the `0x07` frame that writes `state`: the command, the seven data bytes and the
/// checksum over them at byte 8 (captured in `2026-12-24-profile-lighting-key-writes.txt`).
#[must_use]
pub fn build_lighting_write(state: &LightingState) -> Report {
    let mut bytes = [0u8; FEATURE_REPORT_LEN];
    bytes[0] = COMMAND_WRITE;
    bytes[1..=DATA_LEN].copy_from_slice(&state.data);
    bytes[CHECKSUM_INDEX] = checksum(&bytes[..CHECKSUM_INDEX]);
    Report::from_array(bytes)
}

#[cfg(test)]
mod tests {
    use super::{
        Direction, Effect, LightingError, LightingState, build_lighting_write, read_lighting,
    };
    use crate::protocol::build_request;
    use crate::report::Report;
    use crate::transport::{MockTransport, TransportError};

    const CAPTURE: &str = include_str!(
        "../../../docs/research/protocol/captures/2026-12-24-profile-lighting-key-writes.txt"
    );

    fn reply(data: [u8; 7]) -> Report {
        let mut bytes = [0u8; 64];
        bytes[0] = 0x87;
        bytes[1..8].copy_from_slice(&data);
        Report::from_array(bytes)
    }

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    /// The keyboard's own state before the capture: Color Spring, speed 0, brightness 4.
    fn original() -> LightingState {
        LightingState::from_reply(&reply([0x0B, 0x04, 0x04, 0x11, 0xB0, 0x56, 0x03])).unwrap()
    }

    #[test]
    fn reads_every_field_of_the_keyboards_own_state() {
        let state = original();
        assert_eq!(state.effect(), Effect::ColorSpring);
        assert_eq!(state.speed(), 0);
        assert_eq!(state.brightness(), 4);
        assert_eq!(state.direction(), Direction::Inward);
        assert_eq!(state.colour(), [0xB0, 0x56, 0x03]);
    }

    #[test]
    fn rebuilds_every_captured_write_byte_for_byte() {
        let mut checked = 0;
        for line in CAPTURE.lines().filter(|l| !l.starts_with('#')) {
            let Some(request) = line.split_whitespace().nth(1) else {
                continue;
            };
            let Some((head, tail)) = request.split_once('+') else {
                continue;
            };
            if !head.starts_with("07") {
                continue;
            }
            let head = hex(head);
            let mut data = [0u8; 7];
            data.copy_from_slice(&head[1..8]);
            let state = LightingState::from_reply(&reply(data)).unwrap();
            let built = build_lighting_write(&state);
            assert_eq!(&built.as_bytes()[..8], head.as_slice(), "{line}");
            assert_eq!(built.as_bytes()[8], hex(tail)[0], "{line}");
            assert!(built.as_bytes()[9..].iter().all(|&b| b == 0));
            checked += 1;
        }
        assert_eq!(checked, 11);
    }

    #[test]
    fn a_state_that_was_read_is_written_back_unchanged() {
        let built = build_lighting_write(&original());
        assert_eq!(
            &built.as_bytes()[..8],
            [0x07, 0x0B, 0x04, 0x04, 0x11, 0xB0, 0x56, 0x03]
        );
    }

    #[test]
    fn a_change_replaces_only_its_field() {
        let changed = original().with_brightness(2).unwrap();
        assert_eq!(changed.brightness(), 2);
        assert_eq!(changed.speed(), 0);
        assert_eq!(changed.colour(), original().colour());
        let outward = original().with_direction(Direction::Outward);
        assert_eq!(outward.direction(), Direction::Outward);
        // The low nibble of the play-mode byte is not understood and stays as read.
        assert_eq!(build_lighting_write(&outward).as_bytes()[4], 0x01);
        let red = original().with_colour([255, 0, 0]);
        assert_eq!(red.colour(), [255, 0, 0]);
        assert_eq!(red.effect(), Effect::ColorSpring);
    }

    #[test]
    fn speed_is_stored_inverted() {
        let state = original().with_speed(3).unwrap();
        assert_eq!(state.speed(), 3);
        assert_eq!(build_lighting_write(&state).as_bytes()[2], 0x01);
    }

    #[test]
    fn only_captured_effects_can_be_chosen_and_other_ones_are_kept_as_read() {
        let other = LightingState::from_reply(&reply([0x09, 2, 3, 0x08, 1, 2, 3])).unwrap();
        assert_eq!(other.effect(), Effect::Other(0x09));
        assert_eq!(
            other.with_effect(Effect::Other(0x09)),
            Err(LightingError::EffectNotWritable(0x09))
        );
        assert_eq!(build_lighting_write(&other).as_bytes()[1], 0x09);
        assert_eq!(
            other.with_effect(Effect::Wave).unwrap().effect(),
            Effect::Wave
        );
    }

    #[test]
    fn levels_above_four_are_refused() {
        assert_eq!(original().with_speed(5), Err(LightingError::OutOfRange(5)));
        assert_eq!(
            original().with_brightness(5),
            Err(LightingError::OutOfRange(5))
        );
    }

    #[test]
    fn a_reply_that_is_not_a_lighting_state_is_refused() {
        let mut other_command = reply([0x0B, 4, 4, 0x11, 0, 0, 0]);
        other_command = {
            let mut bytes = *other_command.as_bytes();
            bytes[0] = 0x88;
            Report::from_array(bytes)
        };
        for bad in [
            other_command,
            reply([0x0B, 5, 4, 0x11, 0, 0, 0]),
            reply([0x0B, 4, 5, 0x11, 0, 0, 0]),
            reply([0x0B, 4, 4, 0x21, 0, 0, 0]),
        ] {
            assert_eq!(
                LightingState::from_reply(&bad),
                Err(LightingError::UnexpectedReply)
            );
        }
    }

    #[test]
    fn reading_sends_the_request_and_reports_a_failed_transport() {
        let mut mock = MockTransport::with_replies([Ok(reply([0x0B, 4, 4, 0x11, 1, 2, 3]))]);
        assert!(read_lighting(&mut mock).is_ok());
        assert_eq!(mock.sent(), [build_request(0x87, 0, 0)]);
        let mut gone = MockTransport::with_replies([Err(TransportError::Disconnected)]);
        assert_eq!(
            read_lighting(&mut gone),
            Err(LightingError::Transport(TransportError::Disconnected))
        );
    }
}
