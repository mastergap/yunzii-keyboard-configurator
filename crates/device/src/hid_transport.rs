//! [`Transport`] over the operating system's HID layer (`hidapi`).

use std::ffi::CString;

use hidapi::{HidApi, HidDevice};

use crate::model::DeviceInfo;
use crate::report::{FEATURE_REPORT_LEN, Report};
use crate::transport::{Transport, TransportError};

/// Report ID of the configuration channel: the interface does not use report IDs.
const REPORT_ID: u8 = 0;
/// hidapi frames a feature report as the report ID byte followed by the payload.
const FRAMED_LEN: usize = FEATURE_REPORT_LEN + 1;

/// An open configuration channel to a real keyboard.
pub struct HidApiTransport {
    device: HidDevice,
}

impl HidApiTransport {
    /// Opens the interface described by `info`.
    ///
    /// # Errors
    ///
    /// [`TransportError::Io`] if the HID layer cannot start or the interface cannot be opened
    /// (for example missing permissions: see `docs/linux-udev.md`).
    pub fn open(info: &DeviceInfo) -> Result<Self, TransportError> {
        let path = CString::new(info.path.as_bytes())
            .map_err(|_| TransportError::Io("device path contains a NUL byte".to_owned()))?;
        let api = HidApi::new().map_err(|e| TransportError::Io(e.to_string()))?;
        let device = api
            .open_path(&path)
            .map_err(|e| TransportError::Io(e.to_string()))?;
        Ok(Self { device })
    }
}

impl Transport for HidApiTransport {
    fn send_feature_report(&mut self, report: &Report) -> Result<(), TransportError> {
        let mut framed = [0u8; FRAMED_LEN];
        framed[0] = REPORT_ID;
        framed[1..].copy_from_slice(report.as_bytes());
        self.device
            .send_feature_report(&framed)
            .map_err(|e| TransportError::Io(e.to_string()))
    }

    fn get_feature_report(&mut self) -> Result<Report, TransportError> {
        let mut framed = [0u8; FRAMED_LEN];
        framed[0] = REPORT_ID;
        let read = self
            .device
            .get_feature_report(&mut framed)
            .map_err(|e| TransportError::Io(e.to_string()))?;
        if read != FRAMED_LEN || framed[0] != REPORT_ID {
            return Err(TransportError::Io(format!(
                "unexpected feature report framing: {read} bytes, report id {}",
                framed[0]
            )));
        }
        Report::from_slice(&framed[1..]).map_err(|e| TransportError::Io(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::HidApiTransport;
    use crate::enumerate::enumerate_hid_devices;
    use crate::model::select_config_interface;
    use crate::protocol::build_request;
    use crate::transport::Transport;

    /// Hardware test: replays the vendor app's own read bracket (`0x85`, one query, `0x86`) and
    /// checks the replies against the recorded capture. Needs a connected B75 Pro and access to
    /// its hidraw node. Run with `cargo test -- --ignored`.
    #[test]
    #[ignore = "hardware test: requires a connected Yunzii B75 Pro"]
    fn replays_a_recorded_read_exchange() {
        let devices = enumerate_hid_devices().unwrap();
        let info = select_config_interface(&devices).unwrap();
        let mut transport = HidApiTransport::open(info).unwrap();

        let expect = |request: [u8; 3], response_prefix: &[u8], transport: &mut HidApiTransport| {
            transport
                .send_feature_report(&build_request(request[0], request[1], request[2]))
                .unwrap();
            let reply = transport.get_feature_report().unwrap();
            assert_eq!(&reply.as_bytes()[..response_prefix.len()], response_prefix);
        };

        expect(
            [0x85, 0, 0],
            &[0x85, 0, 0, 0, 0, 0, 0, 0x7A],
            &mut transport,
        );
        expect(
            [0x88, 0, 0],
            &[0x88, 0x04, 0x02, 0x04, 0x00, 0xFF, 0xFF, 0xFF],
            &mut transport,
        );
        expect(
            [0x86, 0, 0],
            &[0x86, 0, 0, 0, 0, 0, 0, 0x79],
            &mut transport,
        );
    }
}
