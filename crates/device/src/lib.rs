//! Device and protocol layer for the Yunzii B75 Pro.
//!
//! This crate must stay free of UI types. Transport, protocol encoding/decoding and the device
//! model are added by later steps of ADR-0002 and the protocol ADR.

/// Human-readable name of the supported keyboard.
pub const SUPPORTED_DEVICE_NAME: &str = "Yunzii B75 Pro";

#[cfg(test)]
mod tests {
    use super::SUPPORTED_DEVICE_NAME;

    #[test]
    fn supported_device_name_is_set() {
        assert_eq!(SUPPORTED_DEVICE_NAME, "Yunzii B75 Pro");
    }
}
