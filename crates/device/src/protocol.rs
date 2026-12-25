//! Request framing of the configuration channel (see
//! `docs/research/protocol/feature-report-framing.md`).
//!
//! Only the framing is implemented. Individual commands are added when a capture backs them.

use crate::report::Report;

/// Number of header bytes covered by the checksum (bytes 0 to 6).
const CHECKSUM_INPUT_LEN: usize = 7;
/// Position of the checksum byte in a request.
const CHECKSUM_INDEX: usize = 7;

/// `0xFF` minus the sum of `bytes` (modulo 256): the checksum of every frame on this channel.
pub(crate) fn checksum(bytes: &[u8]) -> u8 {
    0xFF - bytes.iter().fold(0u8, |acc, b| acc.wrapping_add(*b))
}

/// Builds a request: `command`, two parameters, zero payload, and the checksum in byte 7.
///
/// The checksum is `0xFF` minus the sum of bytes 0 to 6 (modulo 256), so bytes 0 to 7 always
/// sum to `0xFF` modulo 256.
#[must_use]
pub fn build_request(command: u8, param1: u8, param2: u8) -> Report {
    let mut bytes = [0u8; crate::report::FEATURE_REPORT_LEN];
    bytes[0] = command;
    bytes[1] = param1;
    bytes[2] = param2;
    bytes[CHECKSUM_INDEX] = checksum(&bytes[..CHECKSUM_INPUT_LEN]);
    Report::from_array(bytes)
}

#[cfg(test)]
mod tests {
    use super::build_request;

    /// Every request of the recorded "Read Device Configuration" capture.
    const CAPTURE: &str = include_str!(
        "../../../docs/research/protocol/captures/2026-12-17-read-device-configuration.txt"
    );

    fn decode(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn reproduces_all_captured_requests_byte_for_byte() {
        let mut checked = 0;
        for line in CAPTURE.lines().filter(|l| !l.starts_with('#')) {
            let request = decode(line.split_whitespace().nth(1).unwrap());
            let built = build_request(request[0], request[1], request[2]);
            assert_eq!(&built.as_bytes()[..8], request.as_slice(), "line: {line}");
            assert!(built.as_bytes()[8..].iter().all(|&b| b == 0));
            checked += 1;
        }
        assert_eq!(checked, 47);
    }

    #[test]
    fn header_always_sums_to_0xff() {
        for command in [0x00, 0x85, 0x89, 0xFF] {
            for p in [0x00, 0x07, 0xFF] {
                let r = build_request(command, p, p);
                let sum = r.as_bytes()[..8]
                    .iter()
                    .fold(0u8, |a, b| a.wrapping_add(*b));
                assert_eq!(sum, 0xFF);
            }
        }
    }
}
