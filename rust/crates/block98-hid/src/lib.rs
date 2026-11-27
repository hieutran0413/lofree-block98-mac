pub mod engine;
pub mod iokit;
pub mod store;
pub mod types;

use std::path::PathBuf;
use std::sync::Arc;

use block98_protocol::{
    compile_profile_with_global, AppProfile, Block98Config, FKeyMode, KeyAction, MacroDefinition,
};
use engine::SmartActionsEngine;
use iokit::{
    apply_service_settings, enumerate_real_devices, enumerate_real_devices_lite,
    has_active_event_tap_for_pid, post_darwin_notification, probe_compx_vendor_channel,
    pulse_keyboard_leds, read_service_telemetry, verify_service_settings, HidError,
    DARWIN_NOTIFY_RELOAD,
};
use store::{default_config_path, load_config_from, save_config_to};

pub use iokit::{
    acquire_driver_lock, check_permissions, driver_lock_path, frontmost_bundle_id,
    frontmost_psn_u64, is_background_driver_running, read_background_driver_pid,
    request_accessibility_permission_prompt, request_input_monitoring_permission,
    trim_malloc_memory, with_autorelease_pool, DaemonRunLoopSupport, DriverLockGuard,
    HidInputMonitor, LiveHidMonitorState, DARWIN_NOTIFY_QUIT_DRIVER,
    DARWIN_NOTIFY_RELOAD as NOTIFY_RELOAD,
};
pub use types::*;

#[derive(Debug, Clone, Copy)]
pub struct Block98ConnectOptions {
    pub manage_driver: bool,
    pub record_samples: bool,
}

pub fn notify_driver_reload() -> bool {
    post_darwin_notification(DARWIN_NOTIFY_RELOAD)
}

pub fn notify_driver_quit() -> bool {
    post_darwin_notification(DARWIN_NOTIFY_QUIT_DRIVER)
}

pub fn enumerate_devices() -> Vec<Block98DeviceInfo> {
    enumerate_real_devices()
}

pub fn enumerate_devices_lite() -> Vec<Block98DeviceInfo> {
    enumerate_real_devices_lite()
}

pub struct Block98Session {
    pub device: Block98DeviceInfo,
    pub config: Block98Config,
    config_path: Option<PathBuf>,
    manage_driver: bool,
    hid_state: Arc<LiveHidMonitorState>,
    hid_monitor: Option<HidInputMonitor>,
    engine: SmartActionsEngine,
    last_device_generation: u64,
}

impl Block98Session {
    pub fn connect(device_id: Option<&str>) -> Result<Self, HidError> {
        Self::connect_with_options(device_id, true, true)
    }

    pub fn connect_with_options(
        device_id: Option<&str>,
        manage_driver: bool,
        record_samples: bool,
    ) -> Result<Self, HidError> {
        let devices = if record_samples {
            enumerate_real_devices()
        } else {
            enumerate_real_devices_lite()
        };
        let target = if let Some(id) = device_id {
            devices
                .into_iter()
                .find(|d| d.id == id)
                .ok_or(HidError::NotFound)?
        } else {
            devices.into_iter().next().ok_or(HidError::NotFound)?
        };

        let config_path = default_config_path().ok();
        let config = config_path
            .as_ref()
            .and_then(|p| load_config_from(p).ok())
            .unwrap_or_default();

        let hid_state = LiveHidMonitorState::new_with_recording(record_samples);
        let hid_monitor = if manage_driver || record_samples {
            Some(HidInputMonitor::start(
                Some(target.clone()),
                Arc::clone(&hid_state),
            ))
        } else {
            None
        };

        let initial_gen = hid_state
            .device_generation
            .load(std::sync::atomic::Ordering::Relaxed);
        let mut session = Self {
            device: target,
            config,
            config_path,
            manage_driver,
            hid_state,
            hid_monitor,
            engine: SmartActionsEngine::new(),
            last_device_generation: initial_gen,
        };

        if manage_driver {
            if let Some(profile) = session.config.active_profile().cloned() {
                let _ = session.sync_runtime_driver(&profile);
            }
        }

        Ok(session)
    }

    pub fn set_manage_driver(&mut self, manage: bool) {
        if self.manage_driver == manage {
            return;
        }
        self.manage_driver = manage;
        if manage {
            if let Some(profile) = self.config.active_profile().cloned() {
                let _ = self.sync_runtime_driver(&profile);
            }
        } else {
            self.engine.stop_tap();
        }
    }

    pub fn reload_from_disk(&mut self) -> Result<(), HidError> {
        if let Some(ref path) = self.config_path {
            if let Ok(mut disk_cfg) = load_config_from(path) {
                if disk_cfg.auto_switch_by_app {
                    if let Some(bid) = frontmost_bundle_id() {
                        if let Some(target_id) = disk_cfg.profile_for_bundle(&bid).map(|p| p.id.clone()) {
                            disk_cfg.active_profile_id = target_id;
                        }
                    }
                }
                self.config = disk_cfg;
            }
        }
        if self.manage_driver {
            if let Some(profile) = self.config.active_profile().cloned() {
                self.sync_runtime_driver(&profile)?;
            }
        }
        trim_malloc_memory();
        Ok(())
    }

    pub fn telemetry(&self) -> LiveTelemetry {
        let profile = self
            .config
            .active_profile()
            .cloned()
            .unwrap_or_else(|| Block98Config::default().profiles.remove(0));
        let global = self.global_profile_for(&profile);
        let compiled = compile_profile_with_global(&profile, global.as_ref());
        let (tap_running, hid_running) = if self.manage_driver {
            (
                self.engine.is_running(),
                self.hid_state
                    .running
                    .load(std::sync::atomic::Ordering::Relaxed),
            )
        } else {
            let driver_pid = read_background_driver_pid();
            let tap_ok = driver_pid.is_some_and(has_active_event_tap_for_pid);
            let hid_ok = self
                .hid_state
                .running
                .load(std::sync::atomic::Ordering::Relaxed)
                || (driver_pid.is_some() && check_permissions().input_monitoring_granted);
            (tap_ok, hid_ok)
        };
        read_service_telemetry(
            &self.device,
            compiled.kernel_mappings.len(),
            compiled.engine_actions_by_keycode.len(),
            tap_running,
            hid_running,
        )
    }

    pub fn apply_config(&mut self, mut next_config: Block98Config) -> Result<Block98Config, HidError> {
        if next_config.profiles.is_empty() {
            next_config.profiles = Block98Config::default().profiles;
        }
        if !next_config
            .profiles
            .iter()
            .any(|p| p.id == next_config.active_profile_id)
        {
            next_config.active_profile_id = next_config.profiles[0].id.clone();
        }

        let active = next_config
            .active_profile()
            .cloned()
            .ok_or_else(|| HidError::Message("No active profile".into()))?;

        self.config = next_config.clone();
        if let Some(ref path) = self.config_path {
            save_config_to(path, &self.config)
                .map_err(|e| HidError::Message(format!("Failed to persist config: {e}")))?;
        }
        if self.manage_driver {
            self.sync_runtime_driver(&active)?;
        } else if is_background_driver_running() {
            post_darwin_notification(DARWIN_NOTIFY_RELOAD);
        } else {
            self.sync_runtime_driver(&active)?;
        }
        Ok(self.config.clone())
    }

    pub fn switch_profile(&mut self, profile_id: &str) -> Result<Block98Config, HidError> {
        let mut next = self.config.clone();
        if !next.profiles.iter().any(|p| p.id == profile_id) {
            return Err(HidError::Message(format!("Unknown profile: {profile_id}")));
        }
        next.active_profile_id = profile_id.to_string();
        self.apply_config(next)
    }

    pub fn notify_frontmost_bundle(&mut self, bundle_id: &str) -> Result<Option<String>, HidError> {
        if !self.config.auto_switch_by_app {
            return Ok(None);
        }
        let Some(target) = self.config.profile_for_bundle(bundle_id).cloned() else {
            return Ok(None);
        };
        if target.id == self.config.active_profile_id {
            return Ok(None);
        }
        if !self.manage_driver {
            return Ok(Some(target.id));
        }
        self.config.active_profile_id = target.id.clone();
        self.sync_runtime_driver(&target)?;
        Ok(Some(target.id))
    }

    pub fn set_fkey_mode(&mut self, mode: FKeyMode) -> Result<Block98Config, HidError> {
        let mut next = self.config.clone();
        if let Some(p) = next
            .profiles
            .iter_mut()
            .find(|p| p.id == next.active_profile_id)
        {
            p.fkey_mode = mode;
        }
        self.apply_config(next)
    }

    pub fn clear_kernel_remaps(&mut self) -> Result<(), HidError> {
        let mut next = self.config.clone();
        if let Some(p) = next
            .profiles
            .iter_mut()
            .find(|p| p.id == next.active_profile_id)
        {
            p.swap_win_mac_modifiers = false;
            p.key_bindings.clear();
        }
        self.apply_config(next)?;
        Ok(())
    }

    pub fn hid_device_generation(&self) -> u64 {
        self.hid_state
            .device_generation
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn hid_monitor_running(&self) -> bool {
        self.hid_state
            .running
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn set_notify_run_loop(&self, rl: usize) {
        self.hid_state.set_notify_run_loop(rl);
    }

    pub fn drain_key_events(&self, after_seq: u64) -> Vec<KeyEventSample> {
        self.hid_state.drain_events_since(after_seq)
    }

    pub fn restart_hid_monitor(&mut self) {
        if let Some(mut m) = self.hid_monitor.take() {
            m.stop();
        }
        self.hid_monitor = Some(HidInputMonitor::start(
            Some(self.device.clone()),
            Arc::clone(&self.hid_state),
        ));
    }

    pub fn probe_hardware(&self) -> HardwareProbeResult {
        probe_compx_vendor_channel(&self.device)
    }

    pub fn set_leds(&self, bitmask: u8) -> Result<(), HidError> {
        pulse_keyboard_leds(&self.device, bitmask)
    }

    pub fn trigger_action(&self, action: &KeyAction) {
        self.engine.execute_action_now(action, &self.config.macros);
    }

    pub fn trigger_macro(&self, macro_def: &MacroDefinition) {
        self.engine.execute_action_now(
            &KeyAction::Macro {
                macro_id: macro_def.id.clone(),
                label: macro_def.name.clone(),
            },
            std::slice::from_ref(macro_def),
        );
    }

    fn global_profile_for(&self, profile: &AppProfile) -> Option<AppProfile> {
        if profile.id == "default" {
            None
        } else {
            self.config
                .profiles
                .iter()
                .find(|p| p.id == "default")
                .cloned()
        }
    }

    fn sync_runtime_driver(&mut self, profile: &AppProfile) -> Result<(), HidError> {
        let global = self.global_profile_for(profile);
        let compiled = compile_profile_with_global(profile, global.as_ref());
        apply_service_settings(
            &self.device,
            profile.fkey_mode,
            profile.caps_lock_delay_ms,
            &compiled.kernel_mappings,
        )?;
        self.last_device_generation = self
            .hid_state
            .device_generation
            .load(std::sync::atomic::Ordering::Relaxed);
        self.engine.sync_rules(
            self.config.smart_actions_enabled,
            profile,
            global.as_ref(),
            &self.config.macros,
            &self.hid_state,
        );
        Ok(())
    }

    /// Detects IOKit service resets (e.g. after hours of Bluetooth idle or macOS sleep/wake),
    /// re-applies `HIDFKeyMode` + `UserKeyMapping` when drifted, and keeps `CGEventTap` healthy.
    pub fn sync_health(&mut self, force_reapply: bool) -> bool {
        if !self.manage_driver {
            let perms = check_permissions();
            if perms.input_monitoring_granted
                && !self
                    .hid_state
                    .running
                    .load(std::sync::atomic::Ordering::Relaxed)
            {
                self.restart_hid_monitor();
            }
            return false;
        }

        let perms = check_permissions();
        if perms.input_monitoring_granted
            && !self
                .hid_state
                .running
                .load(std::sync::atomic::Ordering::Relaxed)
        {
            self.restart_hid_monitor();
        }

        let Some(profile) = self.config.active_profile().cloned() else {
            return false;
        };
        let global = self.global_profile_for(&profile);
        let compiled = compile_profile_with_global(&profile, global.as_ref());
        let cur_gen = self
            .hid_state
            .device_generation
            .load(std::sync::atomic::Ordering::Relaxed);
        let service_valid =
            verify_service_settings(&self.device, profile.fkey_mode, &compiled.kernel_mappings);

        let needs_reapply = force_reapply || cur_gen != self.last_device_generation || !service_valid;
        if needs_reapply {
            let _ = apply_service_settings(
                &self.device,
                profile.fkey_mode,
                profile.caps_lock_delay_ms,
                &compiled.kernel_mappings,
            );
            self.last_device_generation = cur_gen;
        }

        self.engine.ensure_tap_healthy(
            force_reapply,
            self.config.smart_actions_enabled,
            &profile,
            global.as_ref(),
            &self.config.macros,
            &self.hid_state,
        );
        needs_reapply
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_roundtrip_temp_file() {
        let dir = std::env::temp_dir().join(format!("block98-test-{}", std::process::id()));
        let path = dir.join("config.json");
        let mut cfg = Block98Config::default();
        cfg.profiles[0].key_bindings.insert(
            "caps".into(),
            KeyAction::StandardKey {
                usage_page: 0x07,
                usage_id: 0x29,
                label: "Esc".into(),
            },
        );
        save_config_to(&path, &cfg).unwrap();
        let loaded = load_config_from(&path).unwrap();
        assert_eq!(loaded, cfg);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
