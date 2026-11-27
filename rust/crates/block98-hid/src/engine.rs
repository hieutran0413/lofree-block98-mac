//! Active macOS Smart Actions & Macro driver engine (`CGEventTap` + `CGEventPost`).
//!
//! Correlates `CGEvent` keyboard events with `LiveHidMonitorState` so only physical
//! keystrokes coming from `Block98@Lofree` trigger custom shortcuts, macros, text
//! snippets, or app launches, leaving Apple's built-in keyboard untouched.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;
use std::process::Command;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use block98_protocol::{
    hid_usage_to_mac_keycode, AppProfile, KeyAction, MacroDefinition, MacroStep, SystemActionKind,
};

use crate::iokit::{check_permissions, LiveHidMonitorState};

const BLOCK98_INJECTED_MAGIC: i64 = 0x4C4F_4652_4239; // "LOFRB9"

#[inline]
fn is_action_active(action: &KeyAction, smart_actions_enabled: bool) -> bool {
    matches!(action, KeyAction::SystemAction { .. }) || smart_actions_enabled
}

#[derive(Clone)]
struct EngineRules {
    enabled: bool,
    actions_by_keycode: BTreeMap<u16, KeyAction>,
    macros_by_id: BTreeMap<String, MacroDefinition>,
}

#[cfg(target_os = "macos")]
#[allow(non_upper_case_globals)]
mod cg {
    use super::*;

    pub type CFAllocatorRef = *const c_void;
    pub type CFMachPortRef = *mut c_void;
    pub type CFRunLoopSourceRef = *mut c_void;
    pub type CFRunLoopRef = *const c_void;
    pub type CFStringRef = *const c_void;
    pub type CGEventTapProxy = *mut c_void;
    pub type CGEventRef = *mut c_void;

    pub const kCGHIDEventTap: u32 = 0;
    pub const kCGHeadInsertEventTap: u32 = 0;
    pub const kCGEventTapOptionDefault: u32 = 0;
    pub const kCGEventKeyDown: u32 = 10;
    pub const kCGEventKeyUp: u32 = 11;
    pub const kCGEventTapDisabledByTimeout: u32 = 0xFFFF_FFFE;
    pub const kCGEventTapDisabledByUserInput: u32 = 0xFFFF_FFFF;

    pub const kCGKeyboardEventKeycode: u32 = 9;
    pub const kCGKeyboardEventAutorepeat: u32 = 8;
    pub const kCGEventSourceUserData: u32 = 42;

    pub const kCGEventFlagMaskShift: u64 = 0x0002_0000;
    pub const kCGEventFlagMaskControl: u64 = 0x0004_0000;
    pub const kCGEventFlagMaskAlternate: u64 = 0x0008_0000;
    pub const kCGEventFlagMaskCommand: u64 = 0x0010_0000;
    pub const kCGEventFlagMaskNumericPad: u64 = 0x0020_0000;
    pub const kCGEventFlagMaskSecondaryFn: u64 = 0x0080_0000;

    pub type CGEventTapCallBack = extern "C" fn(
        proxy: CGEventTapProxy,
        event_type: u32,
        event: CGEventRef,
        user_info: *mut c_void,
    ) -> CGEventRef;

    pub const kCFStringEncodingUTF8: u32 = 0x0800_0100;
    pub const RTLD_LAZY: c_int = 0x1;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        pub static kCFAllocatorDefault: CFAllocatorRef;
        pub static kCFRunLoopDefaultMode: CFStringRef;
        pub static kCFRunLoopCommonModes: CFStringRef;

        pub fn CFStringCreateWithCString(
            alloc: CFAllocatorRef,
            c_str: *const c_char,
            encoding: u32,
        ) -> CFStringRef;
        pub fn CFRelease(cf: *const c_void);
        pub fn CFMachPortCreateRunLoopSource(
            allocator: CFAllocatorRef,
            port: CFMachPortRef,
            order: isize,
        ) -> CFRunLoopSourceRef;
        pub fn CFMachPortInvalidate(port: CFMachPortRef);
        pub fn CFRunLoopGetCurrent() -> CFRunLoopRef;
        pub fn CFRunLoopAddSource(
            rl: CFRunLoopRef,
            source: CFRunLoopSourceRef,
            mode: CFStringRef,
        );
        pub fn CFRunLoopRunInMode(mode: CFStringRef, seconds: f64, return_after: u8) -> i32;
        pub fn CFRunLoopStop(rl: CFRunLoopRef);
    }

    extern "C" {
        pub fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
        pub fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        pub fn CGEventTapCreate(
            tap: u32,
            place: u32,
            options: u32,
            events_of_interest: u64,
            callback: CGEventTapCallBack,
            user_info: *mut c_void,
        ) -> CFMachPortRef;
        pub fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
        pub fn CGEventTapIsEnabled(tap: CFMachPortRef) -> bool;
        pub fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
        pub fn CGEventSetIntegerValueField(event: CGEventRef, field: u32, value: i64);
        pub fn CGEventCreateKeyboardEvent(
            source: *const c_void,
            virtual_key: u16,
            key_down: bool,
        ) -> CGEventRef;
        pub fn CGEventSetFlags(event: CGEventRef, flags: u64);
        pub fn CGEventKeyboardSetUnicodeString(
            event: CGEventRef,
            string_length: usize,
            unicode_string: *const u16,
        );
        pub fn CGEventPost(tap_location: u32, event: CGEventRef);
    }
}

struct TapContext {
    rules: Arc<Mutex<EngineRules>>,
    hid_state: Arc<LiveHidMonitorState>,
    suppressed_keycodes: Mutex<BTreeSet<u16>>,
    tap_port: Mutex<usize>,
}

pub struct SmartActionsEngine {
    rules: Arc<Mutex<EngineRules>>,
    running: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    run_loop: Arc<Mutex<usize>>,
    thread: Option<JoinHandle<()>>,
}

impl SmartActionsEngine {
    pub fn new() -> Self {
        Self {
            rules: Arc::new(Mutex::new(EngineRules {
                enabled: false,
                actions_by_keycode: BTreeMap::new(),
                macros_by_id: BTreeMap::new(),
            })),
            running: Arc::new(AtomicBool::new(false)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            run_loop: Arc::new(Mutex::new(0usize)),
            thread: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn sync_rules(
        &mut self,
        enabled: bool,
        profile: &AppProfile,
        global_profile: Option<&AppProfile>,
        macros: &[MacroDefinition],
        hid_state: &Arc<LiveHidMonitorState>,
    ) {
        let compiled = block98_protocol::compile_profile_with_global(profile, global_profile);
        let macros_by_id: BTreeMap<String, MacroDefinition> =
            macros.iter().cloned().map(|m| (m.id.clone(), m)).collect();
        let has_system_actions = compiled
            .engine_actions_by_keycode
            .values()
            .any(|act| matches!(act, KeyAction::SystemAction { .. }));
        let has_custom_actions = compiled
            .engine_actions_by_keycode
            .values()
            .any(|act| !matches!(act, KeyAction::SystemAction { .. }));
        let need_tap = has_system_actions || (enabled && has_custom_actions);

        {
            let mut guard = self.rules.lock().unwrap();
            guard.enabled = enabled;
            guard.actions_by_keycode = compiled.engine_actions_by_keycode;
            guard.macros_by_id = macros_by_id;
        }

        if need_tap && check_permissions().accessibility_granted {
            if self.thread.is_none() {
                self.start_tap(Arc::clone(hid_state));
            }
        } else {
            self.stop_tap();
        }
    }

    pub fn ensure_tap_healthy(
        &mut self,
        force_restart: bool,
        enabled: bool,
        profile: &AppProfile,
        global_profile: Option<&AppProfile>,
        macros: &[MacroDefinition],
        hid_state: &Arc<LiveHidMonitorState>,
    ) {
        let compiled = block98_protocol::compile_profile_with_global(profile, global_profile);
        let macros_by_id: BTreeMap<String, MacroDefinition> =
            macros.iter().cloned().map(|m| (m.id.clone(), m)).collect();
        let has_system_actions = compiled
            .engine_actions_by_keycode
            .values()
            .any(|act| matches!(act, KeyAction::SystemAction { .. }));
        let has_custom_actions = compiled
            .engine_actions_by_keycode
            .values()
            .any(|act| !matches!(act, KeyAction::SystemAction { .. }));
        let need_tap = has_system_actions || (enabled && has_custom_actions);

        {
            let mut guard = self.rules.lock().unwrap();
            guard.enabled = enabled;
            guard.actions_by_keycode = compiled.engine_actions_by_keycode;
            guard.macros_by_id = macros_by_id;
        }

        if need_tap && check_permissions().accessibility_granted {
            if force_restart || self.thread.is_none() || !self.running.load(Ordering::Relaxed) {
                self.stop_tap();
                self.start_tap(Arc::clone(hid_state));
            }
        } else {
            self.stop_tap();
        }
    }

    pub fn execute_action_now(&self, action: &KeyAction, macros: &[MacroDefinition]) {
        let map: BTreeMap<String, MacroDefinition> =
            macros.iter().cloned().map(|m| (m.id.clone(), m)).collect();
        dispatch_action(action.clone(), map);
    }

    fn start_tap(&mut self, hid_state: Arc<LiveHidMonitorState>) {
        self.stop_flag.store(false, Ordering::SeqCst);
        #[cfg(target_os = "macos")]
        {
            let rules = Arc::clone(&self.rules);
            let running = Arc::clone(&self.running);
            let stop = Arc::clone(&self.stop_flag);
            let rl_slot = Arc::clone(&self.run_loop);
            let builder = thread::Builder::new()
                .name("b98-tap".into())
                .stack_size(128 * 1024);
            self.thread = builder
                .spawn(move || {
                    run_event_tap(rules, hid_state, running, stop, rl_slot);
                })
                .ok();
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = hid_state;
        }
    }

    pub fn stop_tap(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        #[cfg(target_os = "macos")]
        {
            let rl = *self.run_loop.lock().unwrap();
            if rl != 0 {
                unsafe {
                    cg::CFRunLoopStop(rl as cg::CFRunLoopRef);
                }
            }
        }
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
        self.running.store(false, Ordering::Relaxed);
    }
}

impl Drop for SmartActionsEngine {
    fn drop(&mut self) {
        self.stop_tap();
    }
}

#[cfg(target_os = "macos")]
fn modifiers_to_cg_flags(modifiers: &[String]) -> u64 {
    let mut flags = 0u64;
    for m in modifiers {
        match m.to_lowercase().as_str() {
            "cmd" | "command" | "gui" => flags |= cg::kCGEventFlagMaskCommand,
            "ctrl" | "control" => flags |= cg::kCGEventFlagMaskControl,
            "opt" | "alt" | "option" => flags |= cg::kCGEventFlagMaskAlternate,
            "shift" => flags |= cg::kCGEventFlagMaskShift,
            _ => {}
        }
    }
    flags
}

#[cfg(target_os = "macos")]
fn post_key_combo(keycode: u16, flags: u64) {
    unsafe {
        let mut effective_flags = flags;
        if matches!(keycode, 123..=126) {
            effective_flags |= cg::kCGEventFlagMaskNumericPad | cg::kCGEventFlagMaskSecondaryFn;
        }
        if let Some(down) = NonNullEvent::new(cg::CGEventCreateKeyboardEvent(ptr::null(), keycode, true)) {
            cg::CGEventSetFlags(down.0, effective_flags);
            cg::CGEventSetIntegerValueField(down.0, cg::kCGEventSourceUserData, BLOCK98_INJECTED_MAGIC);
            cg::CGEventPost(cg::kCGHIDEventTap, down.0);
        }
        thread::sleep(Duration::from_millis(8));
        if let Some(up) = NonNullEvent::new(cg::CGEventCreateKeyboardEvent(ptr::null(), keycode, false)) {
            cg::CGEventSetFlags(up.0, effective_flags);
            cg::CGEventSetIntegerValueField(up.0, cg::kCGEventSourceUserData, BLOCK98_INJECTED_MAGIC);
            cg::CGEventPost(cg::kCGHIDEventTap, up.0);
        }
    }
}

#[cfg(target_os = "macos")]
fn post_unicode_text(text: &str) {
    let utf16: Vec<u16> = text.encode_utf16().collect();
    if utf16.is_empty() {
        return;
    }
    unsafe {
        for chunk in utf16.chunks(20) {
            if let Some(ev) = NonNullEvent::new(cg::CGEventCreateKeyboardEvent(ptr::null(), 0, true)) {
                cg::CGEventKeyboardSetUnicodeString(ev.0, chunk.len(), chunk.as_ptr());
                cg::CGEventSetIntegerValueField(ev.0, cg::kCGEventSourceUserData, BLOCK98_INJECTED_MAGIC);
                cg::CGEventPost(cg::kCGHIDEventTap, ev.0);
            }
            if let Some(up) = NonNullEvent::new(cg::CGEventCreateKeyboardEvent(ptr::null(), 0, false)) {
                cg::CGEventSetIntegerValueField(up.0, cg::kCGEventSourceUserData, BLOCK98_INJECTED_MAGIC);
                cg::CGEventPost(cg::kCGHIDEventTap, up.0);
            }
            thread::sleep(Duration::from_millis(4));
        }
    }
}

#[cfg(target_os = "macos")]
struct NonNullEvent(cg::CGEventRef);

#[cfg(target_os = "macos")]
impl NonNullEvent {
    fn new(ptr: cg::CGEventRef) -> Option<Self> {
        if ptr.is_null() {
            None
        } else {
            Some(Self(ptr))
        }
    }
}

#[cfg(target_os = "macos")]
impl Drop for NonNullEvent {
    fn drop(&mut self) {
        unsafe {
            cg::CFRelease(self.0);
        }
    }
}

#[cfg(target_os = "macos")]
fn send_dock_notification(name: &str) -> bool {
    type CoreDockSendNotificationFn = unsafe extern "C" fn(*const c_void, *mut c_void);

    let Ok(lib_path) = CString::new(
        "/System/Library/Frameworks/ApplicationServices.framework/Versions/A/Frameworks/HIServices.framework/Versions/A/HIServices",
    ) else {
        return false;
    };
    let Ok(sym_name) = CString::new("CoreDockSendNotification") else {
        return false;
    };
    let Ok(notif_c) = CString::new(name) else {
        return false;
    };

    unsafe {
        let handle = cg::dlopen(lib_path.as_ptr(), cg::RTLD_LAZY);
        if handle.is_null() {
            return false;
        }
        let sym = cg::dlsym(handle, sym_name.as_ptr());
        if sym.is_null() {
            return false;
        }
        let func: CoreDockSendNotificationFn = std::mem::transmute(sym);
        let cf_str = cg::CFStringCreateWithCString(
            cg::kCFAllocatorDefault,
            notif_c.as_ptr(),
            cg::kCFStringEncodingUTF8,
        );
        if cf_str.is_null() {
            return false;
        }
        func(cf_str, ptr::null_mut());
        cg::CFRelease(cf_str);
        true
    }
}

#[cfg(target_os = "macos")]
fn execute_system_action(kind: SystemActionKind) {
    match kind {
        SystemActionKind::AppExpose => {
            if !send_dock_notification("com.apple.expose.front.awake") {
                if Command::new("/System/Applications/Mission Control.app/Contents/MacOS/Mission Control")
                    .arg("2")
                    .spawn()
                    .is_err()
                {
                    post_key_combo(125, cg::kCGEventFlagMaskControl);
                }
            }
        }
        SystemActionKind::MissionControl => {
            if !send_dock_notification("com.apple.expose.awake") {
                let _ = Command::new("/usr/bin/open")
                    .arg("/System/Applications/Mission Control.app")
                    .spawn();
            }
        }
        SystemActionKind::ShowDesktop => {
            if !send_dock_notification("com.apple.showdesktop.awake") {
                let _ = Command::new("/System/Applications/Mission Control.app/Contents/MacOS/Mission Control")
                    .arg("1")
                    .spawn();
            }
        }
        SystemActionKind::Launchpad => {
            if Path::new("/System/Applications/Apps.app").exists() {
                let _ = Command::new("/usr/bin/open")
                    .arg("/System/Applications/Apps.app")
                    .spawn();
            } else {
                let _ = send_dock_notification("com.apple.launchpad.toggle");
            }
        }
        SystemActionKind::Spotlight => {
            post_key_combo(49, cg::kCGEventFlagMaskCommand);
        }
        SystemActionKind::LockScreen => {
            post_key_combo(12, cg::kCGEventFlagMaskControl | cg::kCGEventFlagMaskCommand);
        }
        SystemActionKind::ScreenshotSelection => {
            post_key_combo(21, cg::kCGEventFlagMaskCommand | cg::kCGEventFlagMaskShift);
        }
    }
}

fn dispatch_action(action: KeyAction, macros_by_id: BTreeMap<String, MacroDefinition>) {
    thread::spawn(move || match action {
        KeyAction::SystemAction { system_action, .. } => {
            #[cfg(target_os = "macos")]
            execute_system_action(system_action);
            #[cfg(not(target_os = "macos"))]
            let _ = system_action;
        }
        KeyAction::ShortcutCombo {
            modifiers,
            key_usage,
            ..
        } => {
            #[cfg(target_os = "macos")]
            if let Some(kc) = hid_usage_to_mac_keycode(key_usage) {
                post_key_combo(kc, modifiers_to_cg_flags(&modifiers));
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (modifiers, key_usage);
        }
        KeyAction::Macro { macro_id, .. } => {
            if let Some(def) = macros_by_id.get(&macro_id) {
                for step in &def.steps {
                    match step {
                        MacroStep::KeyPress {
                            usage_id,
                            modifiers,
                            ..
                        } => {
                            #[cfg(target_os = "macos")]
                            if let Some(kc) = hid_usage_to_mac_keycode(*usage_id) {
                                post_key_combo(kc, modifiers_to_cg_flags(modifiers));
                            }
                            #[cfg(not(target_os = "macos"))]
                            let _ = (usage_id, modifiers);
                        }
                        MacroStep::DelayMs { ms } => {
                            thread::sleep(Duration::from_millis((*ms).min(5000) as u64));
                        }
                        MacroStep::Text { text } => {
                            #[cfg(target_os = "macos")]
                            post_unicode_text(text);
                            #[cfg(not(target_os = "macos"))]
                            let _ = text;
                        }
                    }
                }
            }
        }
        KeyAction::TextSnippet { text, .. } => {
            #[cfg(target_os = "macos")]
            post_unicode_text(&text);
            #[cfg(not(target_os = "macos"))]
            let _ = text;
        }
        KeyAction::LaunchApp { target, .. } => {
            let trimmed = target.trim();
            if !trimmed.is_empty() {
                if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                    let _ = Command::new("/usr/bin/open").arg(trimmed).spawn();
                } else {
                    let _ = Command::new("/usr/bin/open").arg("-a").arg(trimmed).spawn();
                }
            }
        }
        _ => {}
    });
}

#[cfg(target_os = "macos")]
fn run_event_tap(
    rules: Arc<Mutex<EngineRules>>,
    hid_state: Arc<LiveHidMonitorState>,
    running: Arc<AtomicBool>,
    stop_flag: Arc<AtomicBool>,
    run_loop_slot: Arc<Mutex<usize>>,
) {
    unsafe {
        let ctx = Arc::new(TapContext {
            rules,
            hid_state,
            suppressed_keycodes: Mutex::new(BTreeSet::new()),
            tap_port: Mutex::new(0),
        });

        extern "C" fn callback(
            _proxy: cg::CGEventTapProxy,
            event_type: u32,
            event: cg::CGEventRef,
            user_info: *mut c_void,
        ) -> cg::CGEventRef {
            if user_info.is_null() {
                return event;
            }
            let ctx = unsafe { &*(user_info as *const TapContext) };
            if event_type == cg::kCGEventTapDisabledByTimeout
                || event_type == cg::kCGEventTapDisabledByUserInput
            {
                let tap = *ctx.tap_port.lock().unwrap();
                if tap != 0 {
                    unsafe { cg::CGEventTapEnable(tap as cg::CFMachPortRef, true) };
                }
                return event;
            }
            if event.is_null() {
                return event;
            }

            let user_data =
                unsafe { cg::CGEventGetIntegerValueField(event, cg::kCGEventSourceUserData) };
            if user_data == BLOCK98_INJECTED_MAGIC {
                return event;
            }

            let keycode =
                unsafe { cg::CGEventGetIntegerValueField(event, cg::kCGKeyboardEventKeycode) }
                    as u16;

            if event_type == cg::kCGEventKeyUp {
                let was_suppressed = ctx.suppressed_keycodes.lock().unwrap().remove(&keycode);
                return if was_suppressed { ptr::null_mut() } else { event };
            }
            if event_type != cg::kCGEventKeyDown {
                return event;
            }

            let is_repeat =
                unsafe { cg::CGEventGetIntegerValueField(event, cg::kCGKeyboardEventAutorepeat) }
                    != 0;
            if is_repeat && ctx.suppressed_keycodes.lock().unwrap().contains(&keycode) {
                return ptr::null_mut();
            }

            let (action, macros) = {
                let rules_guard = ctx.rules.lock().unwrap();
                let Some(act) = rules_guard.actions_by_keycode.get(&keycode).cloned() else {
                    return event;
                };
                if !is_action_active(&act, rules_guard.enabled) {
                    return event;
                }
                (act, rules_guard.macros_by_id.clone())
            };

            // Give the async IOHIDManager input callback a tiny window to land if
            // WindowServer's CGEventTap fired first on an isolated keypress.
            if !ctx.hid_state.was_recent_block98_activity(250) {
                if ctx.hid_state.running.load(Ordering::Relaxed) {
                    for _ in 0..36 {
                        thread::sleep(Duration::from_micros(500));
                        if ctx.hid_state.was_recent_block98_activity(250) {
                            break;
                        }
                    }
                }
                if !ctx.hid_state.was_recent_block98_activity(250) {
                    return event;
                }
            }

            ctx.suppressed_keycodes.lock().unwrap().insert(keycode);
            dispatch_action(action, macros);
            ptr::null_mut()
        }

        let mask = (1u64 << cg::kCGEventKeyDown) | (1u64 << cg::kCGEventKeyUp);
        let ctx_ptr = Arc::as_ptr(&ctx) as *mut c_void;
        let port = cg::CGEventTapCreate(
            cg::kCGHIDEventTap,
            cg::kCGHeadInsertEventTap,
            cg::kCGEventTapOptionDefault,
            mask,
            callback,
            ctx_ptr,
        );
        if port.is_null() {
            running.store(false, Ordering::Relaxed);
            return;
        }
        *ctx.tap_port.lock().unwrap() = port as usize;

        let src = cg::CFMachPortCreateRunLoopSource(cg::kCFAllocatorDefault, port, 0);
        if src.is_null() {
            cg::CFMachPortInvalidate(port);
            cg::CFRelease(port);
            running.store(false, Ordering::Relaxed);
            return;
        }

        let rl = cg::CFRunLoopGetCurrent();
        *run_loop_slot.lock().unwrap() = rl as usize;
        cg::CFRunLoopAddSource(rl, src, cg::kCFRunLoopCommonModes);
        cg::CGEventTapEnable(port, true);
        running.store(true, Ordering::Relaxed);

        while !stop_flag.load(Ordering::Relaxed) {
            cg::CFRunLoopRunInMode(cg::kCFRunLoopDefaultMode, 2.0, 0);
            if !stop_flag.load(Ordering::Relaxed) && !cg::CGEventTapIsEnabled(port) {
                cg::CGEventTapEnable(port, true);
            }
        }

        running.store(false, Ordering::Relaxed);
        *run_loop_slot.lock().unwrap() = 0;
        cg::CGEventTapEnable(port, false);
        cg::CFMachPortInvalidate(port);
        cg::CFRelease(src);
        cg::CFRelease(port);
        drop(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_actions_stay_active_even_when_smart_actions_disabled() {
        let sys_act = KeyAction::SystemAction {
            system_action: SystemActionKind::AppExpose,
            label: "App Exposé".into(),
        };
        let combo_act = KeyAction::ShortcutCombo {
            modifiers: vec!["cmd".into()],
            key_usage: 0x06,
            label: "Cmd+C".into(),
        };
        assert!(is_action_active(&sys_act, false));
        assert!(is_action_active(&sys_act, true));
        assert!(!is_action_active(&combo_act, false));
        assert!(is_action_active(&combo_act, true));
    }
}
