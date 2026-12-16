//! Device and protocol layer for the Yunzii B75 Pro.
//!
//! This crate must stay free of UI types. It currently provides device identification and
//! enumeration, a bounds-checked report type, and the [`Transport`] abstraction with a scripted
//! [`MockTransport`]. Protocol commands are added only once they are backed by captures
//! (ADR-0005).

mod enumerate;
mod model;
mod report;
mod transport;

pub use enumerate::{EnumerationError, enumerate_hid_devices};
pub use model::{DeviceInfo, SelectionError, select_config_interface};
pub use report::{FEATURE_REPORT_LEN, Report, ReportError};
pub use transport::{MockTransport, Transport, TransportError};

/// Human-readable name of the supported keyboard.
pub const SUPPORTED_DEVICE_NAME: &str = "Yunzii B75 Pro";
