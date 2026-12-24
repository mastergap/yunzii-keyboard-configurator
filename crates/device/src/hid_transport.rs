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
    /// [`TransportError::PermissionDenied`] if the OS refuses access (on Linux: the udev rule is
    /// missing, see `docs/linux-udev.md`); [`TransportError::Io`] for any other failure to start
    /// the HID layer or open the interface.
    pub fn open(info: &DeviceInfo) -> Result<Self, TransportError> {
        let path = CString::new(info.path.as_bytes())
            .map_err(|_| TransportError::Io("device path contains a NUL byte".to_owned()))?;
        let api = HidApi::new().map_err(|e| TransportError::Io(e.to_string()))?;
        let device = api
            .open_path(&path)
            .map_err(|e| classify_open_error(&e.to_string()))?;
        Ok(Self { device })
    }
}

/// Maps hidapi's open failure text to an error. hidapi appends the C `strerror` text of the
/// failing call, so `EACCES` and `EPERM` are recognised by their standard English messages.
fn classify_open_error(message: &str) -> TransportError {
    let lower = message.to_ascii_lowercase();
    if lower.contains("permission denied") || lower.contains("operation not permitted") {
        TransportError::PermissionDenied
    } else {
        TransportError::Io(message.to_owned())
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
    use super::{HidApiTransport, classify_open_error};
    use crate::enumerate::enumerate_hid_devices;
    use crate::model::select_config_interface;
    use crate::protocol::build_request;
    use crate::transport::Transport;
    use crate::transport::TransportError;

    #[test]
    fn permission_failures_are_recognised() {
        let eacces =
            "hidapi error: Failed to open a device with path '/dev/hidraw3': Permission denied";
        assert_eq!(
            classify_open_error(eacces),
            TransportError::PermissionDenied
        );
        let eperm = "Failed to open a device with path '/dev/hidraw3': Operation not permitted";
        assert_eq!(classify_open_error(eperm), TransportError::PermissionDenied);
    }

    #[test]
    fn other_open_failures_stay_io_errors() {
        let gone = "Failed to open a device with path '/dev/hidraw3': No such file or directory";
        assert_eq!(
            classify_open_error(gone),
            TransportError::Io(gone.to_owned())
        );
    }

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
