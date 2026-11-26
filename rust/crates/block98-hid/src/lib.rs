pub mod engine;
pub mod iokit;
pub mod store;
pub mod types;

use std::path::PathBuf;
use std::sync::Arc;

use block98_protocol::{
    compile_profile, AppProfile, Block98Config, FKeyMode, KeyAction, MacroDefinition,
};
use engine::SmartActionsEngine;
use iokit::{
    apply_service_settings, enumerate_real_devices, probe_compx_vendor_channel,
    pulse_keyboard_leds, read_service_telemetry, HidError, HidInputMonitor, LiveHidMonitorState,
};
use store::{default_config_path, load_config_from, save_config_to};

pub use iokit::{
    check_permissions, request_accessibility_permission_prompt, request_input_monitoring_permission,
};
pub use types::*;

pub fn enumerate_devices() -> Vec<Block98DeviceInfo> {
    enumerate_real_devices()
}

pub struct Block98Session {
    pub device: Block98DeviceInfo,
    pub config: Block98Config,
    config_path: Option<PathBuf>,
    hid_state: Arc<LiveHidMonitorState>,
    hid_monitor: Option<HidInputMonitor>,
    engine: SmartActionsEngine,
}

impl Block98Session {
    pub fn connect(device_id: Option<&str>) -> Result<Self, HidError> {
        let devices = enumerate_real_devices();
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

        let hid_state = LiveHidMonitorState::new();
        let hid_monitor = Some(HidInputMonitor::start(
            Some(target.clone()),
            Arc::clone(&hid_state),
        ));

        let mut session = Self {
            device: target,
            config,
            config_path,
            hid_state,
            hid_monitor,
            engine: SmartActionsEngine::new(),
        };

        if let Some(profile) = session.config.active_profile().cloned() {
            let _ = session.sync_runtime_driver(&profile);
        }

        Ok(session)
    }

    pub fn telemetry(&self) -> LiveTelemetry {
        let profile = self
            .config
            .active_profile()
            .cloned()
            .unwrap_or_else(|| Block98Config::default().profiles.remove(0));
        let compiled = compile_profile(&profile);
        read_service_telemetry(
            &self.device,
            compiled.kernel_mappings.len(),
            compiled.engine_actions_by_keycode.len(),
            self.engine.is_running(),
            self.hid_state
                .running
                .load(std::sync::atomic::Ordering::Relaxed),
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
        self.sync_runtime_driver(&active)?;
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

    fn sync_runtime_driver(&mut self, profile: &AppProfile) -> Result<(), HidError> {
        let compiled = compile_profile(profile);
        apply_service_settings(
            &self.device,
            profile.fkey_mode,
            profile.caps_lock_delay_ms,
            &compiled.kernel_mappings,
        )?;
        self.engine.sync_rules(
            self.config.smart_actions_enabled,
            profile,
            &self.config.macros,
            &self.hid_state,
        );
        Ok(())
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
