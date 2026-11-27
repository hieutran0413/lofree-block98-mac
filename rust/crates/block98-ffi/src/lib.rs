use std::ffi::{c_char, CStr, CString};
use std::ptr;
use std::sync::Mutex;

use block98_hid::{
    check_permissions, enumerate_devices, is_background_driver_running, notify_driver_quit,
    notify_driver_reload, read_background_driver_pid, request_accessibility_permission_prompt,
    request_input_monitoring_permission, Block98Session,
};
use block98_protocol::{
    block98_layout, fn_combos_guide, standard_key_catalog, Block98Config, FKeyMode, KeyAction,
};

pub struct Block98Handle {
    session: Mutex<Block98Session>,
}

fn alloc_cstring(s: &str) -> *mut c_char {
    let sanitized = s.replace('\0', "");
    CString::new(sanitized).unwrap_or_default().into_raw()
}

unsafe fn set_err(out_err: *mut *mut c_char, msg: &str) {
    if !out_err.is_null() {
        *out_err = alloc_cstring(msg);
    }
}

unsafe fn clear_err(out_err: *mut *mut c_char) {
    if !out_err.is_null() {
        *out_err = ptr::null_mut();
    }
}

#[no_mangle]
pub extern "C" fn block98_list_devices_json() -> *mut c_char {
    let list = enumerate_devices();
    alloc_cstring(&serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()))
}

#[no_mangle]
pub extern "C" fn block98_layout_json() -> *mut c_char {
    let layout = block98_layout();
    alloc_cstring(&serde_json::to_string(&layout).unwrap_or_else(|_| "[]".into()))
}

#[no_mangle]
pub extern "C" fn block98_standard_catalog_json() -> *mut c_char {
    let cat = standard_key_catalog();
    alloc_cstring(&serde_json::to_string(&cat).unwrap_or_else(|_| "[]".into()))
}

#[no_mangle]
pub extern "C" fn block98_fn_guide_json() -> *mut c_char {
    let guide = fn_combos_guide();
    alloc_cstring(&serde_json::to_string(&guide).unwrap_or_else(|_| "[]".into()))
}

#[no_mangle]
pub extern "C" fn block98_permissions_json() -> *mut c_char {
    let p = check_permissions();
    alloc_cstring(&serde_json::to_string(&p).unwrap_or_else(|_| "{}".into()))
}

#[no_mangle]
pub extern "C" fn block98_request_input_monitoring() -> bool {
    request_input_monitoring_permission()
}

#[no_mangle]
pub extern "C" fn block98_request_accessibility() -> bool {
    request_accessibility_permission_prompt()
}

#[no_mangle]
pub unsafe extern "C" fn block98_open_device(
    device_id: *const c_char,
    out_err: *mut *mut c_char,
) -> *mut Block98Handle {
    block98_open_device_with_mode(device_id, true, out_err)
}

#[no_mangle]
pub unsafe extern "C" fn block98_open_device_with_mode(
    device_id: *const c_char,
    manage_driver: bool,
    out_err: *mut *mut c_char,
) -> *mut Block98Handle {
    clear_err(out_err);
    let target = if device_id.is_null() {
        None
    } else {
        match CStr::from_ptr(device_id).to_str() {
            Ok("") => None,
            Ok(s) => Some(s),
            Err(e) => {
                set_err(out_err, &format!("invalid UTF-8 device_id: {e}"));
                return ptr::null_mut();
            }
        }
    };

    match Block98Session::connect_with_options(target, manage_driver, true) {
        Ok(session) => Box::into_raw(Box::new(Block98Handle {
            session: Mutex::new(session),
        })),
        Err(e) => {
            set_err(out_err, &e.to_string());
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn block98_set_session_manages_driver(
    handle: *mut Block98Handle,
    manage: bool,
) {
    if let Some(h) = handle.as_ref() {
        let mut guard = h.session.lock().unwrap();
        guard.set_manage_driver(manage);
    }
}

#[no_mangle]
pub extern "C" fn block98_is_background_driver_running() -> bool {
    is_background_driver_running()
}

#[no_mangle]
pub extern "C" fn block98_background_driver_pid() -> i32 {
    read_background_driver_pid().unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn block98_notify_driver_reload() -> bool {
    notify_driver_reload()
}

#[no_mangle]
pub extern "C" fn block98_notify_driver_quit() -> bool {
    notify_driver_quit()
}

#[no_mangle]
pub unsafe extern "C" fn block98_close_device(handle: *mut Block98Handle) {
    if !handle.is_null() {
        drop(Box::from_raw(handle));
    }
}

#[no_mangle]
pub unsafe extern "C" fn block98_load_config_json(
    handle: *mut Block98Handle,
    out_err: *mut *mut c_char,
) -> *mut c_char {
    clear_err(out_err);
    let Some(h) = handle.as_ref() else {
        set_err(out_err, "null handle");
        return ptr::null_mut();
    };
    let guard = h.session.lock().unwrap();
    alloc_cstring(&serde_json::to_string(&guard.config).unwrap_or_else(|_| "{}".into()))
}

#[no_mangle]
pub unsafe extern "C" fn block98_apply_config_json(
    handle: *mut Block98Handle,
    config_json: *const c_char,
    out_err: *mut *mut c_char,
) -> *mut c_char {
    clear_err(out_err);
    let Some(h) = handle.as_ref() else {
        set_err(out_err, "null handle");
        return ptr::null_mut();
    };
    if config_json.is_null() {
        set_err(out_err, "null config_json");
        return ptr::null_mut();
    }
    let Ok(raw) = CStr::from_ptr(config_json).to_str() else {
        set_err(out_err, "invalid UTF-8 config_json");
        return ptr::null_mut();
    };
    let parsed: Block98Config = match serde_json::from_str(raw) {
        Ok(c) => c,
        Err(e) => {
            set_err(out_err, &format!("invalid config JSON: {e}"));
            return ptr::null_mut();
        }
    };
    let mut guard = h.session.lock().unwrap();
    match guard.apply_config(parsed) {
        Ok(saved) => alloc_cstring(&serde_json::to_string(&saved).unwrap_or_else(|_| "{}".into())),
        Err(e) => {
            set_err(out_err, &e.to_string());
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn block98_poll_telemetry_json(
    handle: *mut Block98Handle,
    out_err: *mut *mut c_char,
) -> *mut c_char {
    clear_err(out_err);
    let Some(h) = handle.as_ref() else {
        set_err(out_err, "null handle");
        return ptr::null_mut();
    };
    let guard = h.session.lock().unwrap();
    let telem = guard.telemetry();
    alloc_cstring(&serde_json::to_string(&telem).unwrap_or_else(|_| "{}".into()))
}

#[no_mangle]
pub unsafe extern "C" fn block98_drain_key_events_json(
    handle: *mut Block98Handle,
    after_seq: u64,
    out_err: *mut *mut c_char,
) -> *mut c_char {
    clear_err(out_err);
    let Some(h) = handle.as_ref() else {
        set_err(out_err, "null handle");
        return ptr::null_mut();
    };
    let guard = h.session.lock().unwrap();
    let events = guard.drain_key_events(after_seq);
    alloc_cstring(&serde_json::to_string(&events).unwrap_or_else(|_| "[]".into()))
}

#[no_mangle]
pub unsafe extern "C" fn block98_switch_profile_json(
    handle: *mut Block98Handle,
    profile_id: *const c_char,
    out_err: *mut *mut c_char,
) -> *mut c_char {
    clear_err(out_err);
    let Some(h) = handle.as_ref() else {
        set_err(out_err, "null handle");
        return ptr::null_mut();
    };
    let Ok(pid) = CStr::from_ptr(profile_id).to_str() else {
        set_err(out_err, "invalid profile_id");
        return ptr::null_mut();
    };
    let mut guard = h.session.lock().unwrap();
    match guard.switch_profile(pid) {
        Ok(cfg) => alloc_cstring(&serde_json::to_string(&cfg).unwrap_or_else(|_| "{}".into())),
        Err(e) => {
            set_err(out_err, &e.to_string());
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn block98_notify_frontmost_bundle(
    handle: *mut Block98Handle,
    bundle_id: *const c_char,
    out_err: *mut *mut c_char,
) -> *mut c_char {
    clear_err(out_err);
    let Some(h) = handle.as_ref() else {
        set_err(out_err, "null handle");
        return ptr::null_mut();
    };
    let Ok(bid) = CStr::from_ptr(bundle_id).to_str() else {
        return ptr::null_mut();
    };
    let mut guard = h.session.lock().unwrap();
    match guard.notify_frontmost_bundle(bid) {
        Ok(Some(switched_to)) => alloc_cstring(&switched_to),
        Ok(None) => ptr::null_mut(),
        Err(e) => {
            set_err(out_err, &e.to_string());
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn block98_set_fkey_mode_json(
    handle: *mut Block98Handle,
    mode: u8,
    out_err: *mut *mut c_char,
) -> *mut c_char {
    clear_err(out_err);
    let Some(h) = handle.as_ref() else {
        set_err(out_err, "null handle");
        return ptr::null_mut();
    };
    let fkey_mode = if mode == 0 {
        FKeyMode::MediaFirst
    } else {
        FKeyMode::StandardFKeys
    };
    let mut guard = h.session.lock().unwrap();
    match guard.set_fkey_mode(fkey_mode) {
        Ok(cfg) => alloc_cstring(&serde_json::to_string(&cfg).unwrap_or_else(|_| "{}".into())),
        Err(e) => {
            set_err(out_err, &e.to_string());
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn block98_probe_hardware_json(
    handle: *mut Block98Handle,
    out_err: *mut *mut c_char,
) -> *mut c_char {
    clear_err(out_err);
    let Some(h) = handle.as_ref() else {
        set_err(out_err, "null handle");
        return ptr::null_mut();
    };
    let guard = h.session.lock().unwrap();
    let probe = guard.probe_hardware();
    alloc_cstring(&serde_json::to_string(&probe).unwrap_or_else(|_| "{}".into()))
}

#[no_mangle]
pub unsafe extern "C" fn block98_set_leds(
    handle: *mut Block98Handle,
    bitmask: u8,
    out_err: *mut *mut c_char,
) -> bool {
    clear_err(out_err);
    let Some(h) = handle.as_ref() else {
        set_err(out_err, "null handle");
        return false;
    };
    let guard = h.session.lock().unwrap();
    match guard.set_leds(bitmask) {
        Ok(()) => true,
        Err(e) => {
            set_err(out_err, &e.to_string());
            false
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn block98_restart_hid_monitor(handle: *mut Block98Handle) {
    if let Some(h) = handle.as_ref() {
        let mut guard = h.session.lock().unwrap();
        guard.restart_hid_monitor();
    }
}

#[no_mangle]
pub unsafe extern "C" fn block98_sync_health(handle: *mut Block98Handle, force_reapply: bool) -> bool {
    let Some(h) = handle.as_ref() else {
        return false;
    };
    let mut guard = h.session.lock().unwrap();
    guard.sync_health(force_reapply)
}

#[no_mangle]
pub unsafe extern "C" fn block98_trigger_action_json(
    handle: *mut Block98Handle,
    action_json: *const c_char,
    out_err: *mut *mut c_char,
) -> bool {
    clear_err(out_err);
    let Some(h) = handle.as_ref() else {
        set_err(out_err, "null handle");
        return false;
    };
    let Ok(raw) = CStr::from_ptr(action_json).to_str() else {
        set_err(out_err, "invalid action_json");
        return false;
    };
    let action: KeyAction = match serde_json::from_str(raw) {
        Ok(a) => a,
        Err(e) => {
            set_err(out_err, &format!("invalid action JSON: {e}"));
            return false;
        }
    };
    let guard = h.session.lock().unwrap();
    guard.trigger_action(&action);
    true
}

#[no_mangle]
pub unsafe extern "C" fn block98_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}
