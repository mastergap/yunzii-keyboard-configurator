//! Fixed-size HID feature report with strict length validation.

use std::fmt;

/// Length in bytes of a configuration feature report (see `docs/research/protocol/`).
pub const FEATURE_REPORT_LEN: usize = 64;

/// A 64-byte feature report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report([u8; FEATURE_REPORT_LEN]);

/// A byte slice that is not a valid report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportError {
    /// The length that was supplied.
    pub actual: usize,
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "report must be {FEATURE_REPORT_LEN} bytes, got {}",
            self.actual
        )
    }
}

impl std::error::Error for ReportError {}

impl Report {
    /// A report of zeroes.
    #[must_use]
    pub const fn zeroed() -> Self {
        Self([0; FEATURE_REPORT_LEN])
    }

    /// Wraps bytes whose length is already guaranteed by the type.
    pub(crate) const fn from_array(bytes: [u8; FEATURE_REPORT_LEN]) -> Self {
        Self(bytes)
    }

    /// Builds a report from device or caller bytes.
    ///
    /// # Errors
    ///
    /// [`ReportError`] unless `bytes` is exactly [`FEATURE_REPORT_LEN`] long: device input is
    /// never truncated or padded silently.
    pub fn from_slice(bytes: &[u8]) -> Result<Self, ReportError> {
        <[u8; FEATURE_REPORT_LEN]>::try_from(bytes)
            .map(Self)
            .map_err(|_| ReportError {
                actual: bytes.len(),
            })
    }

    /// The report bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; FEATURE_REPORT_LEN] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::{FEATURE_REPORT_LEN, Report, ReportError};

    #[test]
    fn accepts_exactly_64_bytes() {
        let bytes: Vec<u8> = (0..64).collect();
        let report = Report::from_slice(&bytes).unwrap();
        assert_eq!(report.as_bytes().as_slice(), bytes.as_slice());
    }

    #[test]
    fn rejects_every_other_length_without_panicking() {
        for len in [0, 1, 63, 65, 1024, usize::from(u16::MAX)] {
            let bytes = vec![0xAB; len];
            assert_eq!(Report::from_slice(&bytes), Err(ReportError { actual: len }));
        }
    }

    #[test]
    fn zeroed_report_has_the_expected_length() {
        assert_eq!(Report::zeroed().as_bytes().len(), FEATURE_REPORT_LEN);
        assert!(Report::zeroed().as_bytes().iter().all(|&b| b == 0));
    }

    #[test]
    fn error_message_names_both_lengths() {
        assert_eq!(
            ReportError { actual: 3 }.to_string(),
            "report must be 64 bytes, got 3"
        );
    }
}
