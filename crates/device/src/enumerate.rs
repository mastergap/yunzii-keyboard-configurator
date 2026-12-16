//! Read-only listing of the HID interfaces known to the operating system.
//!
//! Enumeration reads OS metadata only; it never opens a device or sends a report.

use std::fmt;

use hidapi::HidApi;

use crate::model::DeviceInfo;

/// The OS HID layer could not be initialised or queried.
#[derive(Debug)]
pub struct EnumerationError(String);

impl fmt::Display for EnumerationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot list HID devices: {}", self.0)
    }
}

impl std::error::Error for EnumerationError {}

/// Lists every HID interface currently visible to the OS.
///
/// # Errors
///
/// [`EnumerationError`] if the platform HID backend fails to initialise.
pub fn enumerate_hid_devices() -> Result<Vec<DeviceInfo>, EnumerationError> {
    let api = HidApi::new().map_err(|e| EnumerationError(e.to_string()))?;
    Ok(api
        .device_list()
        .map(|d| DeviceInfo {
            path: d.path().to_string_lossy().into_owned(),
            vendor_id: d.vendor_id(),
            product_id: d.product_id(),
            usage_page: d.usage_page(),
            usage: d.usage(),
            interface_number: u8::try_from(d.interface_number()).ok(),
            product_name: d.product_string().map(str::to_owned),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::enumerate_hid_devices;
    use crate::model::select_config_interface;

    /// Hardware test: needs a B75 Pro connected over USB. Run with `cargo test -- --ignored`.
    #[test]
    #[ignore = "hardware test: requires a connected Yunzii B75 Pro"]
    fn finds_a_connected_keyboard() {
        let devices = enumerate_hid_devices().unwrap();
        let config = select_config_interface(&devices).unwrap();
        assert_eq!(config.interface_number, Some(2));
    }
}
