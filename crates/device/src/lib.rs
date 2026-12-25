//! Device and protocol layer for the Yunzii B75 Pro.
//!
//! This crate must stay free of UI types. It currently provides device identification and
//! enumeration, a bounds-checked report type, request framing, and the [`Transport`]
//! abstraction with a real ([`HidApiTransport`]) and a scripted ([`MockTransport`]) implementation. Protocol commands are added only once they are backed by captures
//! (ADR-0005).

mod enumerate;
mod hid_transport;
mod keymap;
mod model;
mod protocol;
mod report;
mod transport;

pub use enumerate::{EnumerationError, enumerate_hid_devices};
pub use hid_transport::HidApiTransport;
pub use keymap::{
    BASE_LAYERS, COLUMNS, FirmwareFunction, KeyAction, KeyTable, KeymapError, ROWS, TableId,
    read_table,
};
pub use model::{DeviceInfo, SelectionError, select_config_interface};
pub use protocol::build_request;
pub use report::{FEATURE_REPORT_LEN, Report, ReportError};
pub use transport::{MockTransport, Transport, TransportError};

/// Human-readable name of the supported keyboard.
pub const SUPPORTED_DEVICE_NAME: &str = "Yunzii B75 Pro";
