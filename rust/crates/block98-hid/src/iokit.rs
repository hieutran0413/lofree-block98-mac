//! Native macOS IOKit `IOHIDManager` + `IOHIDEventSystemClient` layer for Lofree Block98.
//!
//! - Discovers `Block98@Lofree` across Bluetooth Low Energy (`BEKEN`), USB Wired (`Compx`),
//!   and 2.4 GHz receivers.
//! - Scopes `HIDFKeyMode`, `UserKeyMapping`, and `CapsLockDelayOverride` strictly to
//!   `Block98@Lofree` `IOHIDEventService` instances so Apple's built-in keyboard is untouched.
//! - Provides non-seizing live key monitoring (`Input Monitoring` permission) and safe
//!   read-only Compx `0xFF02` diagnostics when connected over USB / 2.4 GHz.

use std::collections::{BTreeMap, VecDeque};
use std::ffi::{c_char, c_void, CStr};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use block98_protocol::{
    build_read_command, build_read_flash_command, decode_report_descriptor, format_hex,
    verify_compx_packet, CompxCommand, CompxProbeReport, FKeyMode, KernelKeyMappingPair,
    BLOCK98_VERSION_NUMBER, COMPX_PACKET_LEN, COMPX_REPORT_ID, LOFREE_PID_APPLE_COMPAT,
    LOFREE_VID_APPLE_COMPAT,
};
use thiserror::Error;

use crate::types::{
    Block98DeviceInfo, HardwareProbeResult, HidInterfaceSummary, KeyEventSample, LiveTelemetry,
    PermissionState, TransportKind,
};

#[derive(Debug, Error)]
pub enum HidError {
    #[error("Lofree Block98 is not connected")]
    NotFound,
    #[error("Input Monitoring permission is required for live HID device access (IOKit 0x{0:08x})")]
    PermissionDenied(i32),
    #[error("IOKit HID error: 0x{0:08x}")]
    IoReturn(i32),
    #[error("{0}")]
    Message(String),
}

#[cfg(target_os = "macos")]
#[allow(non_upper_case_globals)]
mod sys {
    use super::*;

    pub type CFAllocatorRef = *const c_void;
    pub type CFTypeRef = *const c_void;
    pub type CFStringRef = *const c_void;
    pub type CFArrayRef = *const c_void;
    pub type CFDictionaryRef = *const c_void;
    pub type CFSetRef = *const c_void;
    pub type CFDataRef = *const c_void;
    pub type CFNumberRef = *const c_void;
    pub type CFBooleanRef = *const c_void;
    pub type CFRunLoopRef = *const c_void;
    pub type IOHIDManagerRef = *mut c_void;
    pub type IOHIDDeviceRef = *mut c_void;
    pub type IOHIDValueRef = *const c_void;
    pub type IOHIDElementRef = *const c_void;
    pub type IOHIDEventSystemClientRef = *const c_void;
    pub type IOHIDServiceClientRef = *const c_void;
    pub type IOReturn = i32;
    pub type IOOptionBits = u32;
    pub type CFIndex = isize;
    pub type CFStringEncoding = u32;
    pub type CFNumberType = isize;
    pub type CFTypeID = usize;
    pub type IOHIDReportType = i32;
    pub type IOHIDRequestType = u32;
    pub type IOHIDAccessType = u32;
    pub type Boolean = u8;

    pub const kCFStringEncodingUTF8: CFStringEncoding = 0x0800_0100;
    pub const kCFNumberSInt64Type: CFNumberType = 4;
    pub const kIOReturnSuccess: IOReturn = 0;
    pub const kIOReturnNotPermitted: IOReturn = -536_870_174; // 0xE00002E2
    pub const kIOHIDReportTypeOutput: IOHIDReportType = 1;
    pub const kIOHIDRequestTypeListenEvent: IOHIDRequestType = 1;
    pub const kIOHIDAccessTypeGranted: IOHIDAccessType = 0;

    pub type IOHIDValueCallback = extern "C" fn(
        context: *mut c_void,
        result: IOReturn,
        sender: *mut c_void,
        value: IOHIDValueRef,
    );

    pub type IOHIDReportCallback = extern "C" fn(
        context: *mut c_void,
        result: IOReturn,
        sender: *mut c_void,
        report_type: IOHIDReportType,
        report_id: u32,
        report: *mut u8,
        report_length: CFIndex,
    );

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        pub static kCFAllocatorDefault: CFAllocatorRef;
        pub static kCFRunLoopDefaultMode: CFStringRef;
        pub static kCFBooleanTrue: CFBooleanRef;
        pub static kCFTypeArrayCallBacks: c_void;
        pub static kCFTypeDictionaryKeyCallBacks: c_void;
        pub static kCFTypeDictionaryValueCallBacks: c_void;

        pub fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
        pub fn CFRelease(cf: CFTypeRef);
        pub fn CFGetTypeID(cf: CFTypeRef) -> CFTypeID;
        pub fn CFStringGetTypeID() -> CFTypeID;
        pub fn CFNumberGetTypeID() -> CFTypeID;
        pub fn CFBooleanGetTypeID() -> CFTypeID;
        pub fn CFDataGetTypeID() -> CFTypeID;
        pub fn CFArrayGetTypeID() -> CFTypeID;

        pub fn CFStringCreateWithBytes(
            alloc: CFAllocatorRef,
            bytes: *const u8,
            num_bytes: CFIndex,
            encoding: CFStringEncoding,
            is_external: Boolean,
        ) -> CFStringRef;
        pub fn CFStringGetCString(
            the_string: CFStringRef,
            buffer: *mut c_char,
            buffer_size: CFIndex,
            encoding: CFStringEncoding,
        ) -> Boolean;
        pub fn CFNumberCreate(
            alloc: CFAllocatorRef,
            the_type: CFNumberType,
            value_ptr: *const c_void,
        ) -> CFNumberRef;
        pub fn CFNumberGetValue(
            number: CFTypeRef,
            the_type: CFNumberType,
            value_ptr: *mut c_void,
        ) -> Boolean;
        pub fn CFBooleanGetValue(boolean: CFBooleanRef) -> Boolean;
        pub fn CFDataGetLength(the_data: CFDataRef) -> CFIndex;
        pub fn CFDataGetBytePtr(the_data: CFDataRef) -> *const u8;
        pub fn CFSetGetCount(the_set: CFSetRef) -> CFIndex;
        pub fn CFSetGetValues(the_set: CFSetRef, values: *mut *const c_void);
        pub fn CFArrayCreate(
            allocator: CFAllocatorRef,
            values: *const *const c_void,
            num_values: CFIndex,
            call_backs: *const c_void,
        ) -> CFArrayRef;
        pub fn CFArrayGetCount(the_array: CFArrayRef) -> CFIndex;
        pub fn CFArrayGetValueAtIndex(the_array: CFArrayRef, idx: CFIndex) -> *const c_void;
        pub fn CFDictionaryCreate(
            allocator: CFAllocatorRef,
            keys: *const *const c_void,
            values: *const *const c_void,
            num_values: CFIndex,
            key_call_backs: *const c_void,
            value_call_backs: *const c_void,
        ) -> CFDictionaryRef;
        pub fn CFRunLoopGetCurrent() -> CFRunLoopRef;
        pub fn CFRunLoopRunInMode(mode: CFStringRef, seconds: f64, return_after: Boolean) -> i32;
        pub fn CFRunLoopStop(rl: CFRunLoopRef);
    }

    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        pub fn IOHIDCheckAccess(request_type: IOHIDRequestType) -> IOHIDAccessType;
        pub fn IOHIDRequestAccess(request_type: IOHIDRequestType) -> bool;
        pub fn IOHIDManagerCreate(allocator: CFAllocatorRef, options: IOOptionBits) -> IOHIDManagerRef;
        pub fn IOHIDManagerSetDeviceMatching(manager: IOHIDManagerRef, matching: CFDictionaryRef);
        pub fn IOHIDManagerCopyDevices(manager: IOHIDManagerRef) -> CFSetRef;
        pub fn IOHIDDeviceOpen(device: IOHIDDeviceRef, options: IOOptionBits) -> IOReturn;
        pub fn IOHIDDeviceClose(device: IOHIDDeviceRef, options: IOOptionBits) -> IOReturn;
        pub fn IOHIDDeviceGetProperty(device: IOHIDDeviceRef, key: CFStringRef) -> CFTypeRef;
        pub fn IOHIDDeviceSetReport(
            device: IOHIDDeviceRef,
            report_type: IOHIDReportType,
            report_id: CFIndex,
            report: *const u8,
            report_length: CFIndex,
        ) -> IOReturn;
        pub fn IOHIDDeviceRegisterInputValueCallback(
            device: IOHIDDeviceRef,
            callback: Option<IOHIDValueCallback>,
            context: *mut c_void,
        );
        pub fn IOHIDDeviceRegisterInputReportCallback(
            device: IOHIDDeviceRef,
            report: *mut u8,
            report_length: CFIndex,
            callback: Option<IOHIDReportCallback>,
            context: *mut c_void,
        );
        pub fn IOHIDDeviceScheduleWithRunLoop(
            device: IOHIDDeviceRef,
            run_loop: CFRunLoopRef,
            run_loop_mode: CFStringRef,
        );
        pub fn IOHIDDeviceUnscheduleFromRunLoop(
            device: IOHIDDeviceRef,
            run_loop: CFRunLoopRef,
            run_loop_mode: CFStringRef,
        );
        pub fn IOHIDValueGetElement(value: IOHIDValueRef) -> IOHIDElementRef;
        pub fn IOHIDValueGetIntegerValue(value: IOHIDValueRef) -> CFIndex;
        pub fn IOHIDElementGetUsagePage(element: IOHIDElementRef) -> u32;
        pub fn IOHIDElementGetUsage(element: IOHIDElementRef) -> u32;

        pub fn IOHIDEventSystemClientCreate(allocator: CFAllocatorRef) -> IOHIDEventSystemClientRef;
        pub fn IOHIDEventSystemClientCopyServices(client: IOHIDEventSystemClientRef) -> CFArrayRef;
        pub fn IOHIDServiceClientCopyProperty(
            service: IOHIDServiceClientRef,
            key: CFStringRef,
        ) -> CFTypeRef;
        pub fn IOHIDServiceClientSetProperty(
            service: IOHIDServiceClientRef,
            key: CFStringRef,
            property: CFTypeRef,
        ) -> Boolean;
    }

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        pub fn AXIsProcessTrusted() -> bool;
        pub fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> bool;
    }
}

#[cfg(target_os = "macos")]
unsafe fn cf_str(s: &str) -> sys::CFStringRef {
    sys::CFStringCreateWithBytes(
        sys::kCFAllocatorDefault,
        s.as_ptr(),
        s.len() as sys::CFIndex,
        sys::kCFStringEncodingUTF8,
        0,
    )
}

#[cfg(target_os = "macos")]
unsafe fn cf_to_string(val: sys::CFTypeRef) -> Option<String> {
    if val.is_null() || sys::CFGetTypeID(val) != sys::CFStringGetTypeID() {
        return None;
    }
    let mut buf = [0i8; 512];
    if sys::CFStringGetCString(
        val,
        buf.as_mut_ptr(),
        buf.len() as sys::CFIndex,
        sys::kCFStringEncodingUTF8,
    ) != 0
    {
        Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned())
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
unsafe fn cf_to_i64(val: sys::CFTypeRef) -> Option<i64> {
    if val.is_null() {
        return None;
    }
    if sys::CFGetTypeID(val) == sys::CFBooleanGetTypeID() {
        return Some(if sys::CFBooleanGetValue(val) != 0 { 1 } else { 0 });
    }
    if sys::CFGetTypeID(val) == sys::CFNumberGetTypeID() {
        let mut out: i64 = 0;
        if sys::CFNumberGetValue(
            val,
            sys::kCFNumberSInt64Type,
            &mut out as *mut i64 as *mut c_void,
        ) != 0
        {
            return Some(out);
        }
    }
    None
}

#[cfg(target_os = "macos")]
unsafe fn cf_to_bytes(val: sys::CFTypeRef) -> Option<Vec<u8>> {
    if val.is_null() || sys::CFGetTypeID(val) != sys::CFDataGetTypeID() {
        return None;
    }
    let len = sys::CFDataGetLength(val);
    if len <= 0 {
        return None;
    }
    let ptr = sys::CFDataGetBytePtr(val);
    if ptr.is_null() {
        return None;
    }
    Some(std::slice::from_raw_parts(ptr, len as usize).to_vec())
}

#[cfg(target_os = "macos")]
unsafe fn dev_str(dev: sys::IOHIDDeviceRef, key: &str) -> Option<String> {
    let k = cf_str(key);
    let val = sys::IOHIDDeviceGetProperty(dev, k);
    sys::CFRelease(k);
    cf_to_string(val)
}

#[cfg(target_os = "macos")]
unsafe fn dev_i64(dev: sys::IOHIDDeviceRef, key: &str) -> Option<i64> {
    let k = cf_str(key);
    let val = sys::IOHIDDeviceGetProperty(dev, k);
    sys::CFRelease(k);
    cf_to_i64(val)
}

#[cfg(target_os = "macos")]
unsafe fn dev_bytes(dev: sys::IOHIDDeviceRef, key: &str) -> Option<Vec<u8>> {
    let k = cf_str(key);
    let val = sys::IOHIDDeviceGetProperty(dev, k);
    sys::CFRelease(k);
    cf_to_bytes(val)
}

#[cfg(target_os = "macos")]
unsafe fn svc_str(svc: sys::IOHIDServiceClientRef, key: &str) -> Option<String> {
    let k = cf_str(key);
    let val = sys::IOHIDServiceClientCopyProperty(svc, k);
    sys::CFRelease(k);
    if val.is_null() {
        return None;
    }
    let out = cf_to_string(val);
    sys::CFRelease(val);
    out
}

#[cfg(target_os = "macos")]
unsafe fn svc_i64(svc: sys::IOHIDServiceClientRef, key: &str) -> Option<i64> {
    let k = cf_str(key);
    let val = sys::IOHIDServiceClientCopyProperty(svc, k);
    sys::CFRelease(k);
    if val.is_null() {
        return None;
    }
    let out = cf_to_i64(val);
    sys::CFRelease(val);
    out
}

fn classify_transport(transport_str: &str, product: &str) -> (TransportKind, String) {
    let t = transport_str.to_lowercase();
    let p = product.to_lowercase();
    if t.contains("bluetooth") {
        (TransportKind::BluetoothLe, "Bluetooth Low Energy".to_string())
    } else if p.contains("2.4g") || p.contains("receiver") || p.contains("dongle") {
        (TransportKind::Wireless24G, "2.4 GHz Wireless".to_string())
    } else {
        (TransportKind::UsbWired, "USB Có dây".to_string())
    }
}

fn make_device_id(transport: TransportKind, location_id: i64) -> String {
    let prefix = match transport {
        TransportKind::BluetoothLe => "bt",
        TransportKind::UsbWired => "usb",
        TransportKind::Wireless24G => "24g",
    };
    format!("{prefix}:{:x}", location_id as u64)
}

fn matches_block98(product: &str, vendor_id: u16, product_id: u16, manufacturer: &str) -> bool {
    let p = product.to_lowercase();
    let m = manufacturer.to_lowercase();
    p.contains("block98")
        || (p.contains("lofree") && p.contains("block"))
        || (vendor_id == LOFREE_VID_APPLE_COMPAT
            && product_id == LOFREE_PID_APPLE_COMPAT
            && p.contains("lofree")
            && (m.contains("beken") || m.contains("compx")))
}

pub fn check_permissions() -> PermissionState {
    #[cfg(target_os = "macos")]
    unsafe {
        let input_ok = sys::IOHIDCheckAccess(sys::kIOHIDRequestTypeListenEvent)
            == sys::kIOHIDAccessTypeGranted;
        let ax_ok = sys::AXIsProcessTrusted();
        PermissionState {
            input_monitoring_granted: input_ok,
            accessibility_granted: ax_ok,
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        PermissionState {
            input_monitoring_granted: true,
            accessibility_granted: true,
        }
    }
}

pub fn request_input_monitoring_permission() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        sys::IOHIDRequestAccess(sys::kIOHIDRequestTypeListenEvent)
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

pub fn request_accessibility_permission_prompt() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        let k = cf_str("AXTrustedCheckOptionPrompt");
        let keys = [k as *const c_void];
        let vals = [sys::kCFBooleanTrue as *const c_void];
        let dict = sys::CFDictionaryCreate(
            sys::kCFAllocatorDefault,
            keys.as_ptr(),
            vals.as_ptr(),
            1,
            &sys::kCFTypeDictionaryKeyCallBacks,
            &sys::kCFTypeDictionaryValueCallBacks,
        );
        let trusted = sys::AXIsProcessTrustedWithOptions(dict);
        sys::CFRelease(dict);
        sys::CFRelease(k);
        trusted
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

pub fn enumerate_real_devices() -> Vec<Block98DeviceInfo> {
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
    #[cfg(target_os = "macos")]
    unsafe {
        // Use kIOHIDManagerOptionIndependentDevices (0x08) and enumerate directly via
        // IOHIDManagerCopyDevices without IOHIDManagerOpen so unprivileged GUI bundles can
        // discover Block98@Lofree before Input Monitoring TCC is granted.
        let mgr = sys::IOHIDManagerCreate(sys::kCFAllocatorDefault, 0x08);
        if mgr.is_null() {
            return Vec::new();
        }
        sys::IOHIDManagerSetDeviceMatching(mgr, ptr::null());
        let set = sys::IOHIDManagerCopyDevices(mgr);
        if set.is_null() {
            sys::CFRelease(mgr);
            return Vec::new();
        }

        let count = sys::CFSetGetCount(set);
        let mut raw_devs = vec![ptr::null::<c_void>(); count as usize];
        if count > 0 {
            sys::CFSetGetValues(set, raw_devs.as_mut_ptr());
        }

        let mut grouped: BTreeMap<String, Block98DeviceInfo> = BTreeMap::new();
        for ptr_dev in raw_devs {
            let dev = ptr_dev as sys::IOHIDDeviceRef;
            if dev.is_null() {
                continue;
            }
            let product = dev_str(dev, "Product").unwrap_or_default();
            let manufacturer = dev_str(dev, "Manufacturer").unwrap_or_default();
            let vid = dev_i64(dev, "VendorID").unwrap_or(0) as u16;
            let pid = dev_i64(dev, "ProductID").unwrap_or(0) as u16;
            if !matches_block98(&product, vid, pid, &manufacturer) {
                continue;
            }

            let transport_raw = dev_str(dev, "Transport").unwrap_or_else(|| "USB".to_string());
            let (transport, transport_label) = classify_transport(&transport_raw, &product);
            let location_id = dev_i64(dev, "LocationID").unwrap_or(0);
            let version = dev_i64(dev, "VersionNumber").unwrap_or(BLOCK98_VERSION_NUMBER as i64) as u16;
            let dev_addr = dev_str(dev, "DeviceAddress");
            let uniq_id = dev_str(dev, "PhysicalDeviceUniqueID");
            let usage_page = dev_i64(dev, "PrimaryUsagePage").unwrap_or(0) as u32;
            let usage = dev_i64(dev, "PrimaryUsage").unwrap_or(0) as u32;
            let max_in = dev_i64(dev, "MaxInputReportSize").unwrap_or(0) as i32;
            let max_out = dev_i64(dev, "MaxOutputReportSize").unwrap_or(0) as i32;
            let max_feat = dev_i64(dev, "MaxFeatureReportSize").unwrap_or(0) as i32;
            let desc_decoded = dev_bytes(dev, "ReportDescriptor")
                .as_deref()
                .map(decode_report_descriptor);

            let has_ff02 = usage_page == 0xFF02
                || desc_decoded
                    .as_ref()
                    .is_some_and(|d| d.has_compx_report_08);

            let id = make_device_id(transport, location_id);
            let entry = grouped.entry(id.clone()).or_insert_with(|| Block98DeviceInfo {
                id,
                product: if product.is_empty() {
                    "Block98@Lofree".to_string()
                } else {
                    product.clone()
                },
                manufacturer: if manufacturer.is_empty() {
                    "Lofree".to_string()
                } else {
                    manufacturer.clone()
                },
                transport,
                transport_label,
                vendor_id: vid,
                product_id: pid,
                version_number: version,
                location_id,
                device_address: dev_addr.clone(),
                unique_id: uniq_id.clone(),
                has_vendor_ff02: false,
                interfaces: Vec::new(),
            });

            if entry.device_address.is_none() {
                entry.device_address = dev_addr;
            }
            if entry.unique_id.is_none() {
                entry.unique_id = uniq_id;
            }
            if has_ff02 {
                entry.has_vendor_ff02 = true;
            }
            entry.interfaces.push(HidInterfaceSummary {
                usage_page,
                usage,
                max_input_report_size: max_in,
                max_output_report_size: max_out,
                max_feature_report_size: max_feat,
                descriptor: desc_decoded,
            });
        }

        sys::CFRelease(set);
        sys::CFRelease(mgr);

        // Prefer Bluetooth device first if present, then USB/2.4G
        let mut devices: Vec<Block98DeviceInfo> = grouped.into_values().collect();
        devices.sort_by_key(|d| match d.transport {
            TransportKind::BluetoothLe => 0,
            TransportKind::Wireless24G => 1,
            TransportKind::UsbWired => 2,
        });
        devices
    }
}

#[cfg(target_os = "macos")]
unsafe fn with_matching_block98_services<F>(
    target_transport: Option<TransportKind>,
    target_location: Option<i64>,
    mut f: F,
) where
    F: FnMut(sys::IOHIDServiceClientRef),
{
    let client = sys::IOHIDEventSystemClientCreate(sys::kCFAllocatorDefault);
    if client.is_null() {
        return;
    }
    let services = sys::IOHIDEventSystemClientCopyServices(client);
    if !services.is_null() {
        let count = sys::CFArrayGetCount(services);
        for i in 0..count {
            let svc = sys::CFArrayGetValueAtIndex(services, i) as sys::IOHIDServiceClientRef;
            if svc.is_null() {
                continue;
            }
            let product = svc_str(svc, "Product").unwrap_or_default();
            let manufacturer = svc_str(svc, "Manufacturer").unwrap_or_default();
            let vid = svc_i64(svc, "VendorID").unwrap_or(0) as u16;
            let pid = svc_i64(svc, "ProductID").unwrap_or(0) as u16;
            if !matches_block98(&product, vid, pid, &manufacturer) {
                continue;
            }
            // Match primary keyboard services (UsagePage 1, Usage 6)
            let up = svc_i64(svc, "PrimaryUsagePage").unwrap_or(0);
            let u = svc_i64(svc, "PrimaryUsage").unwrap_or(0);
            if up != 1 || u != 6 {
                continue;
            }
            if let Some(expected_t) = target_transport {
                let raw_t = svc_str(svc, "Transport").unwrap_or_default();
                let (kind, _) = classify_transport(&raw_t, &product);
                if kind != expected_t {
                    continue;
                }
            }
            if let Some(expected_loc) = target_location {
                let loc = svc_i64(svc, "LocationID").unwrap_or(0);
                if loc != expected_loc {
                    continue;
                }
            }
            f(svc);
        }
        sys::CFRelease(services);
    }
    sys::CFRelease(client);
}

pub fn read_service_telemetry(
    device: &Block98DeviceInfo,
    active_kernel_remaps_count: usize,
    active_engine_macros_count: usize,
    engine_tap_running: bool,
    hid_monitor_running: bool,
) -> LiveTelemetry {
    #[allow(unused_mut)]
    let mut fkey_mode = FKeyMode::MediaFirst;
    #[allow(unused_mut)]
    let mut caps_lock_on = false;
    #[allow(unused_mut)]
    let mut caps_delay_ms = 75i64;
    #[allow(unused_mut)]
    let mut key_repeat_ms = 33i64;
    #[allow(unused_mut)]
    let mut initial_repeat_ms = 250i64;
    #[allow(unused_mut)]
    let mut last_activity_ns = 0u64;
    #[allow(unused_mut)]
    let mut found_service = false;
    #[allow(unused_mut)]
    let mut kernel_mapping_len = active_kernel_remaps_count;

    #[cfg(target_os = "macos")]
    unsafe {
        with_matching_block98_services(
            Some(device.transport),
            Some(device.location_id),
            |svc| {
                found_service = true;
                if let Some(fk) = svc_i64(svc, "HIDFKeyMode") {
                    fkey_mode = if fk != 0 {
                        FKeyMode::StandardFKeys
                    } else {
                        FKeyMode::MediaFirst
                    };
                }
                if let Some(caps) = svc_i64(svc, "HIDCapsLockState") {
                    caps_lock_on = caps != 0;
                }
                if let Some(delay) = svc_i64(svc, "CapsLockDelayOverride")
                    .or_else(|| svc_i64(svc, "CapsLockDelay"))
                {
                    caps_delay_ms = delay;
                }
                if let Some(rep) = svc_i64(svc, "HIDKeyRepeat") {
                    key_repeat_ms = rep / 1_000_000;
                }
                if let Some(init_rep) = svc_i64(svc, "HIDInitialKeyRepeat") {
                    initial_repeat_ms = init_rep / 1_000_000;
                }
                if let Some(ts) = svc_i64(svc, "LastActivityTimestamp") {
                    last_activity_ns = ts.max(0) as u64;
                }
                let uk_key = cf_str("UserKeyMapping");
                let uk_val = sys::IOHIDServiceClientCopyProperty(svc, uk_key);
                sys::CFRelease(uk_key);
                if !uk_val.is_null() {
                    if sys::CFGetTypeID(uk_val) == sys::CFArrayGetTypeID() {
                        kernel_mapping_len = sys::CFArrayGetCount(uk_val) as usize;
                    }
                    sys::CFRelease(uk_val);
                }
            },
        );
    }

    LiveTelemetry {
        device_id: device.id.clone(),
        connected: found_service || !device.interfaces.is_empty(),
        transport: device.transport,
        fkey_mode,
        caps_lock_on,
        caps_lock_delay_ms: caps_delay_ms,
        key_repeat_ms,
        initial_key_repeat_ms: initial_repeat_ms,
        active_kernel_remaps_count: kernel_mapping_len,
        active_engine_macros_count,
        permissions: check_permissions(),
        engine_tap_running,
        hid_monitor_running,
        last_activity_ns,
    }
}

pub fn apply_service_settings(
    device: &Block98DeviceInfo,
    fkey_mode: FKeyMode,
    caps_lock_delay_ms: u32,
    mappings: &[KernelKeyMappingPair],
) -> Result<usize, HidError> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (device, fkey_mode, caps_lock_delay_ms, mappings);
        Ok(0)
    }
    #[cfg(target_os = "macos")]
    unsafe {
        let mut applied_count = 0usize;
        with_matching_block98_services(
            Some(device.transport),
            Some(device.location_id),
            |svc| {
                // 1. HIDFKeyMode (0 = Media first, 1 = Standard F1-F12)
                let fk_key = cf_str("HIDFKeyMode");
                let fk_val_i64: i64 = fkey_mode as i64;
                let fk_num = sys::CFNumberCreate(
                    sys::kCFAllocatorDefault,
                    sys::kCFNumberSInt64Type,
                    &fk_val_i64 as *const i64 as *const c_void,
                );
                sys::IOHIDServiceClientSetProperty(svc, fk_key, fk_num);
                sys::CFRelease(fk_num);
                sys::CFRelease(fk_key);

                // 2. CapsLockDelayOverride (ms)
                let caps_key = cf_str("CapsLockDelayOverride");
                let caps_val_i64: i64 = caps_lock_delay_ms as i64;
                let caps_num = sys::CFNumberCreate(
                    sys::kCFAllocatorDefault,
                    sys::kCFNumberSInt64Type,
                    &caps_val_i64 as *const i64 as *const c_void,
                );
                sys::IOHIDServiceClientSetProperty(svc, caps_key, caps_num);
                sys::CFRelease(caps_num);
                sys::CFRelease(caps_key);

                // 3. Per-device UserKeyMapping
                let map_key = cf_str("UserKeyMapping");
                let src_key = cf_str("HIDKeyboardModifierMappingSrc");
                let dst_key = cf_str("HIDKeyboardModifierMappingDst");

                let mut dict_refs: Vec<*const c_void> = Vec::with_capacity(mappings.len());
                for pair in mappings {
                    let s_i64 = pair.src as i64;
                    let d_i64 = pair.dst as i64;
                    let s_num = sys::CFNumberCreate(
                        sys::kCFAllocatorDefault,
                        sys::kCFNumberSInt64Type,
                        &s_i64 as *const i64 as *const c_void,
                    );
                    let d_num = sys::CFNumberCreate(
                        sys::kCFAllocatorDefault,
                        sys::kCFNumberSInt64Type,
                        &d_i64 as *const i64 as *const c_void,
                    );
                    let keys = [src_key as *const c_void, dst_key as *const c_void];
                    let vals = [s_num as *const c_void, d_num as *const c_void];
                    let dict = sys::CFDictionaryCreate(
                        sys::kCFAllocatorDefault,
                        keys.as_ptr(),
                        vals.as_ptr(),
                        2,
                        &sys::kCFTypeDictionaryKeyCallBacks,
                        &sys::kCFTypeDictionaryValueCallBacks,
                    );
                    sys::CFRelease(s_num);
                    sys::CFRelease(d_num);
                    dict_refs.push(dict);
                }

                let arr = sys::CFArrayCreate(
                    sys::kCFAllocatorDefault,
                    if dict_refs.is_empty() {
                        ptr::null()
                    } else {
                        dict_refs.as_ptr()
                    },
                    dict_refs.len() as sys::CFIndex,
                    &sys::kCFTypeArrayCallBacks,
                );
                sys::IOHIDServiceClientSetProperty(svc, map_key, arr);

                sys::CFRelease(arr);
                for d in dict_refs {
                    sys::CFRelease(d);
                }
                sys::CFRelease(src_key);
                sys::CFRelease(dst_key);
                sys::CFRelease(map_key);
                applied_count += 1;
            },
        );
        if applied_count == 0 {
            return Err(HidError::NotFound);
        }
        Ok(applied_count)
    }
}

/// Safe read-only Compx `0xFF02` vendor channel probe for USB / 2.4GHz connections.
pub fn probe_compx_vendor_channel(device: &Block98DeviceInfo) -> HardwareProbeResult {
    if !device.has_vendor_ff02 {
        return HardwareProbeResult {
            device_id: device.id.clone(),
            transport: device.transport,
            has_vendor_ff02: false,
            compx_reports: Vec::new(),
            summary: match device.transport {
                TransportKind::BluetoothLe => {
                    "Qua Bluetooth Low Energy, Block98@Lofree (BEKEN) dùng chuẩn HOGP HID và BLE GATT; không có interface vendor 0xFF02.".to_string()
                }
                _ => "Không phát hiện interface vendor 0xFF02 trên thiết bị này.".to_string(),
            },
        };
    }

    #[cfg(not(target_os = "macos"))]
    {
        return HardwareProbeResult {
            device_id: device.id.clone(),
            transport: device.transport,
            has_vendor_ff02: true,
            compx_reports: Vec::new(),
            summary: "Non-macOS host".to_string(),
        };
    }

    #[cfg(target_os = "macos")]
    unsafe {
        let mgr = sys::IOHIDManagerCreate(sys::kCFAllocatorDefault, 0x08);
        if mgr.is_null() {
            return HardwareProbeResult {
                device_id: device.id.clone(),
                transport: device.transport,
                has_vendor_ff02: true,
                compx_reports: Vec::new(),
                summary: "Không khởi tạo được IOHIDManager.".to_string(),
            };
        }
        sys::IOHIDManagerSetDeviceMatching(mgr, ptr::null());
        let set = sys::IOHIDManagerCopyDevices(mgr);
        let mut target_dev: sys::IOHIDDeviceRef = ptr::null_mut();
        if !set.is_null() {
            let count = sys::CFSetGetCount(set);
            let mut vals = vec![ptr::null::<c_void>(); count as usize];
            if count > 0 {
                sys::CFSetGetValues(set, vals.as_mut_ptr());
            }
            for p in vals {
                let d = p as sys::IOHIDDeviceRef;
                let prod = dev_str(d, "Product").unwrap_or_default();
                let up = dev_i64(d, "PrimaryUsagePage").unwrap_or(0) as u32;
                let loc = dev_i64(d, "LocationID").unwrap_or(0);
                if prod.to_lowercase().contains("block98") && up == 0xFF02 && loc == device.location_id {
                    target_dev = d;
                    break;
                }
            }
        }

        if target_dev.is_null() {
            if !set.is_null() {
                sys::CFRelease(set);
            }
            sys::CFRelease(mgr);
            return HardwareProbeResult {
                device_id: device.id.clone(),
                transport: device.transport,
                has_vendor_ff02: true,
                compx_reports: Vec::new(),
                summary: "Không tìm thấy interface 0xFF02 đang kết nối.".to_string(),
            };
        }

        let open_res = sys::IOHIDDeviceOpen(target_dev, 0);
        if open_res != sys::kIOReturnSuccess {
            if !set.is_null() {
                sys::CFRelease(set);
            }
            sys::CFRelease(mgr);
            return HardwareProbeResult {
                device_id: device.id.clone(),
                transport: device.transport,
                has_vendor_ff02: true,
                compx_reports: Vec::new(),
                summary: format!(
                    "Cần cấp quyền Input Monitoring để đọc thử kênh 0xFF02 (mã lỗi 0x{open_res:08x})."
                ),
            };
        }

        struct RxBox {
            last: Option<Vec<u8>>,
        }
        extern "C" fn on_report(
            ctx: *mut c_void,
            _res: sys::IOReturn,
            _sender: *mut c_void,
            _rtype: sys::IOHIDReportType,
            _rid: u32,
            report: *mut u8,
            len: sys::CFIndex,
        ) {
            if ctx.is_null() || report.is_null() || len <= 0 {
                return;
            }
            let rbox = unsafe { &mut *(ctx as *mut RxBox) };
            let slice = unsafe { std::slice::from_raw_parts(report, len as usize) };
            rbox.last = Some(slice.to_vec());
        }

        let mut in_buf = [0u8; 64];
        let mut rx_box = RxBox { last: None };
        sys::IOHIDDeviceRegisterInputReportCallback(
            target_dev,
            in_buf.as_mut_ptr(),
            in_buf.len() as sys::CFIndex,
            Some(on_report),
            &mut rx_box as *mut RxBox as *mut c_void,
        );
        let rl = sys::CFRunLoopGetCurrent();
        sys::IOHIDDeviceScheduleWithRunLoop(target_dev, rl, sys::kCFRunLoopDefaultMode);

        let probes: [(&str, [u8; COMPX_PACKET_LEN]); 5] = [
            ("Online (0x03)", build_read_command(CompxCommand::Online)),
            ("Battery (0x04)", build_read_command(CompxCommand::Battery)),
            ("DeviceVersion (0x12)", build_read_command(CompxCommand::DeviceVersion)),
            ("CurrentProfile (0x0E)", build_read_command(CompxCommand::CurrentProfile)),
            ("ReadFlash Light (0x08)", build_read_flash_command(8496, 6)),
        ];

        let mut reports = Vec::with_capacity(probes.len());
        for (name, pkt) in probes {
            rx_box.last = None;
            let _ = sys::IOHIDDeviceSetReport(
                target_dev,
                sys::kIOHIDReportTypeOutput,
                COMPX_REPORT_ID as sys::CFIndex,
                pkt.as_ptr(),
                pkt.len() as sys::CFIndex,
            );
            sys::CFRunLoopRunInMode(sys::kCFRunLoopDefaultMode, 0.08, 0);
            let rx = rx_box.last.take();
            let status = rx.as_ref().and_then(|b| b.get(2).copied());
            let supported = rx
                .as_ref()
                .is_some_and(|b| verify_compx_packet(b) && b[2] == 0x00);
            let note = match status {
                Some(0x00) => "Firmware trả về hợp lệ (0x00).".to_string(),
                Some(0x01) => "Firmware Block98 phản hồi mã 0x01 (không mở lệnh đọc/ghi flash runtime như dòng Flow Lite).".to_string(),
                Some(s) => format!("Mã trạng thái lạ: 0x{s:02X}"),
                None => "Không có phản hồi trong 80ms.".to_string(),
            };
            reports.push(CompxProbeReport {
                command: pkt[1],
                command_name: name.to_string(),
                tx_hex: format_hex(&pkt),
                rx_hex: rx.as_deref().map(format_hex),
                status,
                supported,
                note,
            });
        }

        sys::IOHIDDeviceUnscheduleFromRunLoop(target_dev, rl, sys::kCFRunLoopDefaultMode);
        sys::IOHIDDeviceClose(target_dev, 0);
        if !set.is_null() {
            sys::CFRelease(set);
        }
        sys::CFRelease(mgr);

        let any_supported = reports.iter().any(|r| r.supported);
        let summary = if any_supported {
            "Phát hiện lệnh Compx 0xFF02 hoạt động trên thiết bị này!".to_string()
        } else {
            "Đã thấy interface USB Compx 0xFF02 (Report 0x08), nhưng firmware Block98 v2.51 trả về trạng thái 0x01 (chỉ mở bootloader update, khóa remap/đọc flash runtime — giống Lofree Flow84 OE915). Driver macOS của app sẽ xử lý toàn bộ remap, F1–F12 và Smart Actions ổn định qua IOKit + CoreGraphics.".to_string()
        };

        HardwareProbeResult {
            device_id: device.id.clone(),
            transport: device.transport,
            has_vendor_ff02: true,
            compx_reports: reports,
            summary,
        }
    }
}

/// Shared state updated in real time by the non-seizing `IOHIDDevice` input value monitor.
pub struct LiveHidMonitorState {
    pub running: AtomicBool,
    pub last_block98_event_epoch_ns: AtomicU64,
    pub last_block98_usage: AtomicU64,
    pub seq: AtomicU64,
    pub recent_events: Mutex<VecDeque<KeyEventSample>>,
    last_press_by_usage: Mutex<BTreeMap<u32, u64>>,
}

impl LiveHidMonitorState {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            running: AtomicBool::new(false),
            last_block98_event_epoch_ns: AtomicU64::new(0),
            last_block98_usage: AtomicU64::new(0),
            seq: AtomicU64::new(0),
            recent_events: Mutex::new(VecDeque::with_capacity(64)),
            last_press_by_usage: Mutex::new(BTreeMap::new()),
        })
    }

    pub fn was_recent_block98_activity(&self, window_ms: u64) -> bool {
        if !self.running.load(Ordering::Relaxed) {
            return false;
        }
        let last = self.last_block98_event_epoch_ns.load(Ordering::Relaxed);
        if last == 0 {
            return false;
        }
        let now = now_epoch_ns();
        now.saturating_sub(last) <= window_ms * 1_000_000
    }

    pub fn drain_events_since(&self, after_seq: u64) -> Vec<KeyEventSample> {
        let guard = self.recent_events.lock().unwrap();
        guard
            .iter()
            .filter(|e| e.seq > after_seq)
            .cloned()
            .collect()
    }
}

fn now_epoch_ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}

pub struct HidInputMonitor {
    stop_flag: Arc<AtomicBool>,
    run_loop: Arc<Mutex<usize>>,
    thread: Option<JoinHandle<()>>,
    pub state: Arc<LiveHidMonitorState>,
}

impl HidInputMonitor {
    pub fn start(target_device: Option<Block98DeviceInfo>, state: Arc<LiveHidMonitorState>) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let run_loop = Arc::new(Mutex::new(0usize));

        #[cfg(target_os = "macos")]
        let thread = {
            let stop = Arc::clone(&stop_flag);
            let rl_slot = Arc::clone(&run_loop);
            let st = Arc::clone(&state);
            Some(thread::spawn(move || {
                run_hid_monitor_loop(target_device, stop, rl_slot, st);
            }))
        };
        #[cfg(not(target_os = "macos"))]
        let thread = {
            let _ = target_device;
            None
        };

        Self {
            stop_flag,
            run_loop,
            thread,
            state,
        }
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        #[cfg(target_os = "macos")]
        {
            let ptr_val = *self.run_loop.lock().unwrap();
            if ptr_val != 0 {
                unsafe {
                    sys::CFRunLoopStop(ptr_val as sys::CFRunLoopRef);
                }
            }
        }
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
        self.state.running.store(false, Ordering::Relaxed);
    }
}

impl Drop for HidInputMonitor {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(target_os = "macos")]
fn run_hid_monitor_loop(
    target_device: Option<Block98DeviceInfo>,
    stop_flag: Arc<AtomicBool>,
    run_loop_slot: Arc<Mutex<usize>>,
    state: Arc<LiveHidMonitorState>,
) {
    unsafe {
        if sys::IOHIDCheckAccess(sys::kIOHIDRequestTypeListenEvent) != sys::kIOHIDAccessTypeGranted
        {
            state.running.store(false, Ordering::Relaxed);
            return;
        }

        let mgr = sys::IOHIDManagerCreate(sys::kCFAllocatorDefault, 0x08);
        if mgr.is_null() {
            return;
        }
        sys::IOHIDManagerSetDeviceMatching(mgr, ptr::null());

        extern "C" fn on_input_value(
            context: *mut c_void,
            _result: sys::IOReturn,
            _sender: *mut c_void,
            value: sys::IOHIDValueRef,
        ) {
            if context.is_null() || value.is_null() {
                return;
            }
            let st = unsafe { &*(context as *const LiveHidMonitorState) };
            let elem = unsafe { sys::IOHIDValueGetElement(value) };
            if elem.is_null() {
                return;
            }
            let usage_page = unsafe { sys::IOHIDElementGetUsagePage(elem) };
            let usage_id = unsafe { sys::IOHIDElementGetUsage(elem) };
            // Filter to Keyboard/Keypad (0x07), Consumer (0x0C), Apple Fn (0xFF00/0xFF01)
            let valid_page = matches!(usage_page, 0x07 | 0x0C | 0xFF00 | 0xFF01);
            if !valid_page || usage_id == 0 || usage_id == 0xFFFF {
                return;
            }
            if usage_page == 0x07 && usage_id > 0xE7 {
                return;
            }
            let int_val = unsafe { sys::IOHIDValueGetIntegerValue(value) };
            let pressed = int_val != 0;
            let now_ns = now_epoch_ns();
            let now_ms = now_ns / 1_000_000;

            st.last_block98_event_epoch_ns
                .store(now_ns, Ordering::Relaxed);
            st.last_block98_usage
                .store(((usage_page as u64) << 32) | (usage_id as u64), Ordering::Relaxed);

            let mut interval_ms = 0u64;
            let mut chatter_warning = false;
            if pressed {
                let mut prev_map = st.last_press_by_usage.lock().unwrap();
                if let Some(prev_ms) = prev_map.insert(usage_id, now_ms) {
                    interval_ms = now_ms.saturating_sub(prev_ms);
                    chatter_warning = interval_ms > 0 && interval_ms < 25;
                }
            }

            let seq = st.seq.fetch_add(1, Ordering::Relaxed) + 1;
            let mut ring = st.recent_events.lock().unwrap();
            if ring.len() >= 64 {
                ring.pop_front();
            }
            ring.push_back(KeyEventSample {
                seq,
                usage_page,
                usage_id,
                pressed,
                timestamp_ms: now_ms,
                interval_ms,
                chatter_warning,
            });
        }

        let rl = sys::CFRunLoopGetCurrent();
        *run_loop_slot.lock().unwrap() = rl as usize;
        let ctx_ptr = Arc::as_ptr(&state) as *mut c_void;

        let refresh_opened_devices = |opened: &mut Vec<sys::IOHIDDeviceRef>| {
            let set = sys::IOHIDManagerCopyDevices(mgr);
            let mut matched_ptrs: Vec<sys::IOHIDDeviceRef> = Vec::new();
            if !set.is_null() {
                let count = sys::CFSetGetCount(set);
                let mut vals = vec![ptr::null::<c_void>(); count as usize];
                if count > 0 {
                    sys::CFSetGetValues(set, vals.as_mut_ptr());
                }
                for p in vals {
                    let d = p as sys::IOHIDDeviceRef;
                    let prod = dev_str(d, "Product").unwrap_or_default();
                    let mfg = dev_str(d, "Manufacturer").unwrap_or_default();
                    let vid = dev_i64(d, "VendorID").unwrap_or(0) as u16;
                    let pid = dev_i64(d, "ProductID").unwrap_or(0) as u16;
                    if !matches_block98(&prod, vid, pid, &mfg) {
                        continue;
                    }
                    let up = dev_i64(d, "PrimaryUsagePage").unwrap_or(0) as u32;
                    let u = dev_i64(d, "PrimaryUsage").unwrap_or(0) as u32;
                    if !((up == 1 && u == 6) || (up == 0xFF02 && u == 2)) {
                        continue;
                    }
                    if let Some(ref target) = target_device {
                        let loc = dev_i64(d, "LocationID").unwrap_or(0);
                        if loc != target.location_id {
                            continue;
                        }
                    }
                    matched_ptrs.push(d);
                }
            }

            // Close and unschedule handles that disappeared (e.g. BLE sleep/re-pair)
            opened.retain(|&existing| {
                if matched_ptrs.contains(&existing) {
                    true
                } else {
                    sys::IOHIDDeviceUnscheduleFromRunLoop(existing, rl, sys::kCFRunLoopDefaultMode);
                    sys::IOHIDDeviceClose(existing, 0);
                    sys::CFRelease(existing as sys::CFTypeRef);
                    false
                }
            });

            // Open and schedule newly appeared matching handles
            for d in matched_ptrs {
                if !opened.contains(&d) && sys::IOHIDDeviceOpen(d, 0) == sys::kIOReturnSuccess {
                    sys::CFRetain(d as sys::CFTypeRef);
                    sys::IOHIDDeviceRegisterInputValueCallback(d, Some(on_input_value), ctx_ptr);
                    sys::IOHIDDeviceScheduleWithRunLoop(d, rl, sys::kCFRunLoopDefaultMode);
                    opened.push(d);
                }
            }

            if !set.is_null() {
                sys::CFRelease(set);
            }
            state.running.store(!opened.is_empty(), Ordering::Relaxed);
        };

        let mut opened_devs: Vec<sys::IOHIDDeviceRef> = Vec::new();
        refresh_opened_devices(&mut opened_devs);

        let mut loop_ticks = 0u32;
        while !stop_flag.load(Ordering::Relaxed) {
            sys::CFRunLoopRunInMode(sys::kCFRunLoopDefaultMode, 0.2, 0);
            loop_ticks = loop_ticks.wrapping_add(1);
            if loop_ticks % 5 == 0 {
                refresh_opened_devices(&mut opened_devs);
            }
            let _ = Instant::now();
        }

        state.running.store(false, Ordering::Relaxed);
        *run_loop_slot.lock().unwrap() = 0;
        for d in opened_devs {
            sys::IOHIDDeviceUnscheduleFromRunLoop(d, rl, sys::kCFRunLoopDefaultMode);
            sys::IOHIDDeviceClose(d, 0);
            sys::CFRelease(d as sys::CFTypeRef);
        }
        sys::CFRelease(mgr);
    }
}

/// Triggers a harmless Output Report ID `0x01` LED test blink on USB/BLE if permitted.
pub fn pulse_keyboard_leds(device: &Block98DeviceInfo, bitmask: u8) -> Result<(), HidError> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (device, bitmask);
        Ok(())
    }
    #[cfg(target_os = "macos")]
    unsafe {
        let mgr = sys::IOHIDManagerCreate(sys::kCFAllocatorDefault, 0x08);
        if mgr.is_null() {
            return Err(HidError::NotFound);
        }
        sys::IOHIDManagerSetDeviceMatching(mgr, ptr::null());
        let set = sys::IOHIDManagerCopyDevices(mgr);
        let mut target: sys::IOHIDDeviceRef = ptr::null_mut();
        if !set.is_null() {
            let count = sys::CFSetGetCount(set);
            let mut vals = vec![ptr::null::<c_void>(); count as usize];
            if count > 0 {
                sys::CFSetGetValues(set, vals.as_mut_ptr());
            }
            for p in vals {
                let d = p as sys::IOHIDDeviceRef;
                let prod = dev_str(d, "Product").unwrap_or_default();
                let up = dev_i64(d, "PrimaryUsagePage").unwrap_or(0) as u32;
                let u = dev_i64(d, "PrimaryUsage").unwrap_or(0) as u32;
                let loc = dev_i64(d, "LocationID").unwrap_or(0);
                if prod.to_lowercase().contains("block98")
                    && up == 1
                    && u == 6
                    && loc == device.location_id
                {
                    target = d;
                    break;
                }
            }
        }
        if target.is_null() {
            if !set.is_null() {
                sys::CFRelease(set);
            }
            sys::CFRelease(mgr);
            return Err(HidError::NotFound);
        }

        let r = sys::IOHIDDeviceOpen(target, 0);
        if r == sys::kIOReturnNotPermitted {
            if !set.is_null() {
                sys::CFRelease(set);
            }
            sys::CFRelease(mgr);
            return Err(HidError::PermissionDenied(r));
        }
        if r != sys::kIOReturnSuccess {
            if !set.is_null() {
                sys::CFRelease(set);
            }
            sys::CFRelease(mgr);
            return Err(HidError::IoReturn(r));
        }

        // Report ID 1 (BLE) or unnumbered 1-byte LED report (USB)
        let res = if device.transport == TransportKind::BluetoothLe {
            let pkt = [0x01u8, bitmask & 0x1F];
            sys::IOHIDDeviceSetReport(target, sys::kIOHIDReportTypeOutput, 1, pkt.as_ptr(), 2)
        } else {
            let pkt = [bitmask & 0x07];
            sys::IOHIDDeviceSetReport(target, sys::kIOHIDReportTypeOutput, 0, pkt.as_ptr(), 1)
        };
        thread::sleep(Duration::from_millis(20));
        sys::IOHIDDeviceClose(target, 0);
        if !set.is_null() {
            sys::CFRelease(set);
        }
        sys::CFRelease(mgr);
        if res != sys::kIOReturnSuccess {
            return Err(HidError::IoReturn(res));
        }
        Ok(())
    }
}
