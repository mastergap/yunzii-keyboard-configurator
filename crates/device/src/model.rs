//! Device identification and selection of the configuration interface.

use std::fmt;

/// USB vendor ID of the B75 Pro.
pub const VENDOR_ID: u16 = 0x3151;
/// USB product ID of the B75 Pro (wired mode).
pub const PRODUCT_ID: u16 = 0x4015;
/// Vendor-defined usage page of the configuration interface.
pub const CONFIG_USAGE_PAGE: u16 = 0xFFFF;
/// Usage of the configuration interface within [`CONFIG_USAGE_PAGE`].
pub const CONFIG_USAGE: u16 = 0x0002;

/// A HID interface reported by the operating system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    /// OS-specific path used to open the interface.
    pub path: String,
    /// USB vendor ID.
    pub vendor_id: u16,
    /// USB product ID.
    pub product_id: u16,
    /// HID usage page of the top-level collection.
    pub usage_page: u16,
    /// HID usage of the top-level collection.
    pub usage: u16,
    /// USB interface number, if the OS reports one.
    pub interface_number: Option<u8>,
    /// Product string, if the device provides one.
    pub product_name: Option<String>,
}

impl DeviceInfo {
    fn is_b75_pro_config_interface(&self) -> bool {
        self.vendor_id == VENDOR_ID
            && self.product_id == PRODUCT_ID
            && self.usage_page == CONFIG_USAGE_PAGE
            && self.usage == CONFIG_USAGE
    }
}

/// Why no configuration interface could be selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionError {
    /// No B75 Pro configuration interface is connected.
    NotFound,
    /// More than one matching interface was found (for example two keyboards).
    Ambiguous,
}

impl fmt::Display for SelectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("no Yunzii B75 Pro configuration interface found"),
            Self::Ambiguous => f.write_str("more than one Yunzii B75 Pro is connected"),
        }
    }
}

impl std::error::Error for SelectionError {}

/// Picks the single B75 Pro configuration interface out of all HID interfaces.
///
/// # Errors
///
/// [`SelectionError::NotFound`] when there is none, [`SelectionError::Ambiguous`] when there are
/// several: we never guess which keyboard to write to.
pub fn select_config_interface(devices: &[DeviceInfo]) -> Result<&DeviceInfo, SelectionError> {
    let mut matches = devices.iter().filter(|d| d.is_b75_pro_config_interface());
    match (matches.next(), matches.next()) {
        (None, _) => Err(SelectionError::NotFound),
        (Some(device), None) => Ok(device),
        (Some(_), Some(_)) => Err(SelectionError::Ambiguous),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CONFIG_USAGE, CONFIG_USAGE_PAGE, DeviceInfo, PRODUCT_ID, SelectionError, VENDOR_ID,
        select_config_interface,
    };

    fn info(
        path: &str,
        vendor_id: u16,
        product_id: u16,
        usage_page: u16,
        usage: u16,
    ) -> DeviceInfo {
        DeviceInfo {
            path: path.to_owned(),
            vendor_id,
            product_id,
            usage_page,
            usage,
            interface_number: None,
            product_name: None,
        }
    }

    fn config(path: &str) -> DeviceInfo {
        info(path, VENDOR_ID, PRODUCT_ID, CONFIG_USAGE_PAGE, CONFIG_USAGE)
    }

    // Recorded from a real B75 Pro: the three HID interfaces of the keyboard.
    fn recorded_keyboard() -> Vec<DeviceInfo> {
        vec![
            info("hidraw1", VENDOR_ID, PRODUCT_ID, 0x0001, 0x0006),
            info("hidraw2", VENDOR_ID, PRODUCT_ID, 0x000C, 0x0001),
            config("hidraw3"),
        ]
    }

    #[test]
    fn selects_the_configuration_interface_among_the_keyboards_interfaces() {
        let devices = recorded_keyboard();
        assert_eq!(select_config_interface(&devices).unwrap().path, "hidraw3");
    }

    #[test]
    fn ignores_other_devices() {
        let mut devices = recorded_keyboard();
        devices.push(info(
            "hidraw9",
            0x2F0E,
            0x0203,
            CONFIG_USAGE_PAGE,
            CONFIG_USAGE,
        ));
        assert_eq!(select_config_interface(&devices).unwrap().path, "hidraw3");
    }

    #[test]
    fn reports_not_found_without_the_configuration_interface() {
        let devices = &recorded_keyboard()[..2];
        assert_eq!(
            select_config_interface(devices),
            Err(SelectionError::NotFound)
        );
        assert_eq!(select_config_interface(&[]), Err(SelectionError::NotFound));
    }

    #[test]
    fn refuses_to_guess_between_two_keyboards() {
        let mut devices = recorded_keyboard();
        devices.push(config("hidraw8"));
        assert_eq!(
            select_config_interface(&devices),
            Err(SelectionError::Ambiguous)
        );
    }

    #[test]
    fn same_usage_with_another_product_id_is_not_selected() {
        let devices = [info(
            "hidraw4",
            VENDOR_ID,
            0x4016,
            CONFIG_USAGE_PAGE,
            CONFIG_USAGE,
        )];
        assert_eq!(
            select_config_interface(&devices),
            Err(SelectionError::NotFound)
        );
    }
}
