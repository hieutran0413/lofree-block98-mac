use block98_protocol::{CompxProbeReport, DecodedReportDescriptor, FKeyMode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportKind {
    BluetoothLe,
    UsbWired,
    Wireless24G,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HidInterfaceSummary {
    pub usage_page: u32,
    pub usage: u32,
    pub max_input_report_size: i32,
    pub max_output_report_size: i32,
    pub max_feature_report_size: i32,
    pub descriptor: Option<DecodedReportDescriptor>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Block98DeviceInfo {
    pub id: String,
    pub product: String,
    pub manufacturer: String,
    pub transport: TransportKind,
    pub transport_label: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub version_number: u16,
    pub location_id: i64,
    pub device_address: Option<String>,
    pub unique_id: Option<String>,
    pub has_vendor_ff02: bool,
    pub interfaces: Vec<HidInterfaceSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PermissionState {
    pub input_monitoring_granted: bool,
    pub accessibility_granted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LiveTelemetry {
    pub device_id: String,
    pub connected: bool,
    pub transport: TransportKind,
    pub fkey_mode: FKeyMode,
    pub caps_lock_on: bool,
    pub caps_lock_delay_ms: i64,
    pub key_repeat_ms: i64,
    pub initial_key_repeat_ms: i64,
    pub active_kernel_remaps_count: usize,
    pub active_engine_macros_count: usize,
    pub permissions: PermissionState,
    pub engine_tap_running: bool,
    pub hid_monitor_running: bool,
    pub last_activity_ns: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeyEventSample {
    pub seq: u64,
    pub usage_page: u32,
    pub usage_id: u32,
    pub pressed: bool,
    pub timestamp_ms: u64,
    pub interval_ms: u64,
    pub chatter_warning: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HardwareProbeResult {
    pub device_id: String,
    pub transport: TransportKind,
    pub has_vendor_ff02: bool,
    pub compx_reports: Vec<CompxProbeReport>,
    pub summary: String,
}
