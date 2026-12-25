//! Recorded keyboard replies shared by the app's tests.

use yunzii_device::{KeyTable, MockTransport, Report};

use crate::assignments::{Keymap, read_keymap};

const CAPTURE: &str = include_str!(
    "../../../docs/research/protocol/captures/2026-12-17-read-device-configuration.txt"
);

fn decode_hex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

/// The recorded replies of the first read of each page of `command` / `layer`.
pub fn captured_pages(command: u8, layer: u8) -> Vec<Report> {
    let mut pages: Vec<Option<Report>> = vec![None; 6];
    for line in CAPTURE.lines().filter(|l| !l.starts_with('#')) {
        let mut fields = line.split_whitespace().skip(1);
        let request = decode_hex(fields.next().unwrap());
        let mut reply = decode_hex(fields.next().unwrap_or(""));
        reply.resize(64, 0);
        if request[0] == command && request[1] == layer && usize::from(request[2]) < 6 {
            pages[usize::from(request[2])]
                .get_or_insert_with(|| Report::from_slice(&reply).unwrap());
        }
    }
    pages.into_iter().map(Option::unwrap).collect()
}

/// Base layer 0 as recorded from the keyboard.
pub fn captured_base_table() -> KeyTable {
    KeyTable::from_pages(&captured_pages(0x89, 0)).unwrap()
}

/// The recorded base layer 0 and Fn layer as a read keymap.
pub fn captured_keymap() -> Keymap {
    let replies = captured_pages(0x89, 0)
        .into_iter()
        .chain(captured_pages(0x90, 0))
        .map(Ok);
    read_keymap(&mut MockTransport::with_replies(replies)).unwrap()
}
