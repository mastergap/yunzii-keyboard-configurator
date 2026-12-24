//! Keyboard connection state shown in the top bar.

use yunzii_device::{
    DeviceInfo, EnumerationError, HidApiTransport, SUPPORTED_DEVICE_NAME, SelectionError,
    TransportError, select_config_interface,
};

/// What the app knows about the keyboard right now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Connection {
    /// No B75 Pro was found.
    #[default]
    NotFound,
    /// Exactly one B75 Pro was found and its configuration channel can be opened.
    Detected,
    /// One B75 Pro was found, but the operating system refuses to open it (ADR-0007).
    NoPermission,
    /// More than one B75 Pro was found: we do not guess which one to use.
    Multiple,
    /// The HID layer failed; the message says why.
    Unavailable(String),
}

impl Connection {
    /// Derives the state from a HID enumeration result. `probe` tries to open the single
    /// keyboard found, so that a permission refusal is told apart from a working connection.
    pub fn from_enumeration(
        result: Result<Vec<DeviceInfo>, EnumerationError>,
        probe: impl FnOnce(&DeviceInfo) -> Result<(), TransportError>,
    ) -> Self {
        match result {
            Err(error) => Self::Unavailable(error.to_string()),
            Ok(devices) => match select_config_interface(&devices) {
                Ok(info) => match probe(info) {
                    Ok(()) => Self::Detected,
                    Err(TransportError::PermissionDenied) => Self::NoPermission,
                    Err(error) => Self::Unavailable(format!("cannot open the keyboard: {error}")),
                },
                Err(SelectionError::NotFound) => Self::NotFound,
                Err(SelectionError::Ambiguous) => Self::Multiple,
            },
        }
    }

    /// Lists the HID devices, opens the keyboard once to check access, and derives the state.
    pub fn scan() -> Self {
        Self::from_enumeration(yunzii_device::enumerate_hid_devices(), |info| {
            HidApiTransport::open(info).map(drop)
        })
    }

    /// Whether a single keyboard is ready to be used.
    pub fn is_detected(&self) -> bool {
        matches!(self, Self::Detected)
    }

    /// Short text for the top-bar chip.
    pub fn label(&self) -> String {
        match self {
            Self::Detected => format!("{SUPPORTED_DEVICE_NAME} · USB connected"),
            Self::NoPermission => format!("{SUPPORTED_DEVICE_NAME} · found, no permission"),
            Self::NotFound => "No keyboard found".to_owned(),
            Self::Multiple => "More than one keyboard connected".to_owned(),
            Self::Unavailable(reason) => format!("Cannot list devices: {reason}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Connection;
    use yunzii_device::{DeviceInfo, TransportError};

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
        let state = Connection::from_enumeration(Ok(vec![config_interface("a")]), |_| Ok(()));
        assert_eq!(state, Connection::Detected);
        assert!(state.is_detected());
        assert_eq!(state.label(), "Yunzii B75 Pro · USB connected");
    }

    #[test]
    fn no_keyboard_is_reported_as_not_found() {
        let state = Connection::from_enumeration(Ok(Vec::new()), |_| Ok(()));
        assert_eq!(state, Connection::NotFound);
        assert!(!state.is_detected());
    }

    #[test]
    fn two_keyboards_are_not_guessed_between() {
        let state = Connection::from_enumeration(
            Ok(vec![config_interface("a"), config_interface("b")]),
            |_| Ok(()),
        );
        assert_eq!(state, Connection::Multiple);
        assert!(!state.is_detected());
    }

    #[test]
    fn a_refused_open_is_reported_as_missing_permission() {
        let state = Connection::from_enumeration(Ok(vec![config_interface("a")]), |_| {
            Err(TransportError::PermissionDenied)
        });
        assert_eq!(state, Connection::NoPermission);
        assert!(!state.is_detected());
        assert_eq!(state.label(), "Yunzii B75 Pro · found, no permission");
    }

    #[test]
    fn another_open_failure_is_reported_with_its_reason() {
        let state = Connection::from_enumeration(Ok(vec![config_interface("a")]), |_| {
            Err(TransportError::Io("busy".to_owned()))
        });
        assert!(matches!(state, Connection::Unavailable(m) if m.contains("busy")));
    }

    #[test]
    fn the_keyboard_is_only_opened_when_exactly_one_is_found() {
        let probe = |_: &DeviceInfo| -> Result<(), TransportError> {
            panic!("must not open when none or several keyboards are found")
        };
        assert_eq!(
            Connection::from_enumeration(Ok(Vec::new()), probe),
            Connection::NotFound
        );
        assert_eq!(
            Connection::from_enumeration(
                Ok(vec![config_interface("a"), config_interface("b")]),
                probe
            ),
            Connection::Multiple
        );
    }
}
