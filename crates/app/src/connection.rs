//! Keyboard connection state shown in the top bar.

use yunzii_device::{
    DeviceInfo, EnumerationError, SUPPORTED_DEVICE_NAME, SelectionError, select_config_interface,
};

/// What the app knows about the keyboard right now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Connection {
    /// No B75 Pro was found.
    #[default]
    NotFound,
    /// Exactly one B75 Pro was found.
    Detected,
    /// More than one B75 Pro was found: we do not guess which one to use.
    Multiple,
    /// The HID layer failed; the message says why.
    Unavailable(String),
}

impl Connection {
    /// Derives the state from a HID enumeration result.
    pub fn from_enumeration(result: Result<Vec<DeviceInfo>, EnumerationError>) -> Self {
        match result {
            Err(error) => Self::Unavailable(error.to_string()),
            Ok(devices) => match select_config_interface(&devices) {
                Ok(_) => Self::Detected,
                Err(SelectionError::NotFound) => Self::NotFound,
                Err(SelectionError::Ambiguous) => Self::Multiple,
            },
        }
    }

    /// Lists the HID devices and derives the state.
    pub fn scan() -> Self {
        Self::from_enumeration(yunzii_device::enumerate_hid_devices())
    }

    /// Whether a single keyboard is ready to be used.
    pub fn is_detected(&self) -> bool {
        matches!(self, Self::Detected)
    }

    /// Short text for the top-bar chip.
    pub fn label(&self) -> String {
        match self {
            Self::Detected => format!("{SUPPORTED_DEVICE_NAME} · USB connected"),
            Self::NotFound => "No keyboard found".to_owned(),
            Self::Multiple => "More than one keyboard connected".to_owned(),
            Self::Unavailable(reason) => format!("Cannot list devices: {reason}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Connection;
    use yunzii_device::DeviceInfo;

    fn config_interface(path: &str) -> DeviceInfo {
        DeviceInfo {
            path: path.to_owned(),
            vendor_id: 0x3151,
            product_id: 0x4015,
            usage_page: 0xFFFF,
            usage: 0x0002,
            interface_number: Some(2),
            product_name: None,
        }
    }

    #[test]
    fn one_keyboard_is_detected() {
        let state = Connection::from_enumeration(Ok(vec![config_interface("a")]));
        assert_eq!(state, Connection::Detected);
        assert!(state.is_detected());
        assert_eq!(state.label(), "Yunzii B75 Pro · USB connected");
    }

    #[test]
    fn no_keyboard_is_reported_as_not_found() {
        let state = Connection::from_enumeration(Ok(Vec::new()));
        assert_eq!(state, Connection::NotFound);
        assert!(!state.is_detected());
    }

    #[test]
    fn two_keyboards_are_not_guessed_between() {
        let state =
            Connection::from_enumeration(Ok(vec![config_interface("a"), config_interface("b")]));
        assert_eq!(state, Connection::Multiple);
        assert!(!state.is_detected());
    }
}
