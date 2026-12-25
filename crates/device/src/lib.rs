//! Device and protocol layer for the Yunzii B75 Pro.
//!
//! This crate must stay free of UI types. It currently provides device identification and
//! enumeration, a bounds-checked report type, request framing, key-write frame building (frames only: nothing here sends them), and the [`Transport`]
//! abstraction with a real ([`HidApiTransport`]) and a scripted ([`MockTransport`]) implementation. Protocol commands are added only once they are backed by captures
//! (ADR-0005).

mod apply;
mod batch;
mod enumerate;
mod hid_transport;
mod keymap;
mod lighting;
mod lighting_write;
mod model;
mod profile;
mod protocol;
mod report;
mod snapshot;
mod store;
mod transport;
mod write;

pub use apply::{ApplyError, KeyTarget, KeyWriteOutcome, Mismatch, apply_key};
pub use batch::{ChangeResult, KeyChange, apply_changes, restore_changes};
pub use enumerate::{EnumerationError, enumerate_hid_devices};
pub use hid_transport::HidApiTransport;
pub use keymap::{
    BASE_LAYERS, COLUMNS, FirmwareFunction, KeyAction, KeyTable, KeymapError, ROWS, TABLE_BYTES,
    TableId, read_table,
};
pub use lighting::{
    Direction, Effect, LightingError, LightingState, MAX_LEVEL, build_lighting_write, read_lighting,
};
pub use lighting_write::{
    LightingApplyError, LightingWriteOutcome, apply_lighting, restore_lighting,
};
pub use model::{DeviceInfo, SelectionError, select_config_interface};
pub use profile::{ProfileError, SwitchOutcome, read_active_profile, switch_profile};
pub use protocol::build_request;
pub use report::{FEATURE_REPORT_LEN, Report, ReportError};
pub use snapshot::{
    CaptureError, MAX_SNAPSHOT_BYTES, Snapshot, SnapshotError, capture, capture_with_lighting,
};
pub use store::{KEEP, LoadError, SnapshotStore, load, snapshot_dir_from};
pub use transport::{MockTransport, Transport, TransportError};
pub use write::{WriteError, WriteLayer, build_key_write, build_profile_switch};

/// Human-readable name of the supported keyboard.
pub const SUPPORTED_DEVICE_NAME: &str = "Yunzii B75 Pro";
