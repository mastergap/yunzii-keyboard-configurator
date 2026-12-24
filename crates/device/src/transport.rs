//! Transport abstraction: protocol code talks to this trait, never to the OS directly.

use std::collections::VecDeque;
use std::fmt;

use crate::report::Report;

/// Why a transport operation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    /// The keyboard is gone (unplugged, or no more scripted replies in a mock).
    Disconnected,
    /// The operating system refused to open the keyboard (on Linux: no udev rule yet).
    PermissionDenied,
    /// The operating system reported an I/O error.
    Io(String),
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disconnected => f.write_str("the keyboard is disconnected"),
            Self::PermissionDenied => f.write_str("permission to open the keyboard was denied"),
            Self::Io(message) => write!(f, "device I/O error: {message}"),
        }
    }
}

impl std::error::Error for TransportError {}

/// One open configuration channel to a keyboard.
pub trait Transport {
    /// Sends one feature report.
    ///
    /// # Errors
    ///
    /// [`TransportError`] if the device is gone or the OS reports a failure.
    fn send_feature_report(&mut self, report: &Report) -> Result<(), TransportError>;

    /// Reads one feature report.
    ///
    /// # Errors
    ///
    /// [`TransportError`] if the device is gone or the OS reports a failure.
    fn get_feature_report(&mut self) -> Result<Report, TransportError>;
}

/// A scripted transport for tests: replays prepared replies and records what was sent.
#[derive(Debug, Default)]
pub struct MockTransport {
    replies: VecDeque<Result<Report, TransportError>>,
    sent: Vec<Report>,
}

impl MockTransport {
    /// A mock that answers reads with `replies`, in order.
    #[must_use]
    pub fn with_replies(replies: impl IntoIterator<Item = Result<Report, TransportError>>) -> Self {
        Self {
            replies: replies.into_iter().collect(),
            sent: Vec::new(),
        }
    }

    /// Every report sent so far, oldest first.
    #[must_use]
    pub fn sent(&self) -> &[Report] {
        &self.sent
    }
}

impl Transport for MockTransport {
    fn send_feature_report(&mut self, report: &Report) -> Result<(), TransportError> {
        self.sent.push(report.clone());
        Ok(())
    }

    fn get_feature_report(&mut self) -> Result<Report, TransportError> {
        self.replies
            .pop_front()
            .unwrap_or(Err(TransportError::Disconnected))
    }
}

#[cfg(test)]
mod tests {
    use super::{MockTransport, Transport, TransportError};
    use crate::report::Report;

    fn report(first: u8) -> Report {
        let mut bytes = [0; 64];
        bytes[0] = first;
        Report::from_slice(&bytes).unwrap()
    }

    #[test]
    fn replays_scripted_replies_in_order_then_disconnects() {
        let mut mock = MockTransport::with_replies([Ok(report(1)), Ok(report(2))]);
        assert_eq!(mock.get_feature_report(), Ok(report(1)));
        assert_eq!(mock.get_feature_report(), Ok(report(2)));
        assert_eq!(mock.get_feature_report(), Err(TransportError::Disconnected));
    }

    #[test]
    fn can_script_an_io_failure() {
        let failure = TransportError::Io("broken pipe".to_owned());
        let mut mock = MockTransport::with_replies([Err(failure.clone())]);
        assert_eq!(mock.get_feature_report(), Err(failure));
    }

    #[test]
    fn records_what_was_sent() {
        let mut mock = MockTransport::default();
        mock.send_feature_report(&report(7)).unwrap();
        mock.send_feature_report(&report(8)).unwrap();
        assert_eq!(mock.sent(), [report(7), report(8)]);
    }

    #[test]
    fn errors_render_readable_messages() {
        assert_eq!(
            TransportError::Disconnected.to_string(),
            "the keyboard is disconnected"
        );
        assert_eq!(
            TransportError::Io("x".to_owned()).to_string(),
            "device I/O error: x"
        );
        assert_eq!(
            TransportError::PermissionDenied.to_string(),
            "permission to open the keyboard was denied"
        );
    }
}
