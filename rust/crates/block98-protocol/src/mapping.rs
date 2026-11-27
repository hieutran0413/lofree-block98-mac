use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::layout::{block98_layout, PhysicalKeySpec};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FKeyMode {
    MediaFirst = 0,
    StandardFKeys = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemActionKind {
    AppExpose,
    MissionControl,
    ShowDesktop,
    Launchpad,
    Spotlight,
    LockScreen,
    ScreenshotSelection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum KeyAction {
    Default,
    StandardKey {
        usage_page: u32,
        usage_id: u32,
        label: String,
    },
    SystemAction {
        system_action: SystemActionKind,
        label: String,
    },
    ShortcutCombo {
        /// Supported tokens: "cmd", "ctrl", "opt", "shift"
        modifiers: Vec<String>,
        key_usage: u32,
        label: String,
    },
    Macro {
        macro_id: String,
        label: String,
    },
    TextSnippet {
        text: String,
        label: String,
    },
    LaunchApp {
        target: String,
        label: String,
    },
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step_type", rename_all = "snake_case")]
pub enum MacroStep {
    KeyPress {
        usage_id: u32,
        modifiers: Vec<String>,
        label: String,
    },
    DelayMs {
        ms: u32,
    },
    Text {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroDefinition {
    pub id: String,
    pub name: String,
    pub steps: Vec<MacroStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppProfile {
    pub id: String,
    pub name: String,
    /// Empty for global default profile; e.g. "com.microsoft.VSCode", "com.figma.Desktop"
    pub app_bundle_ids: Vec<String>,
    pub fkey_mode: FKeyMode,
    pub swap_win_mac_modifiers: bool,
    pub caps_lock_delay_ms: u32,
    pub key_bindings: BTreeMap<String, KeyAction>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block98Config {
    pub active_profile_id: String,
    pub auto_switch_by_app: bool,
    pub smart_actions_enabled: bool,
    #[serde(default = "default_true")]
    pub keep_driver_in_background: bool,
    pub profiles: Vec<AppProfile>,
    pub macros: Vec<MacroDefinition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KernelKeyMappingPair {
    pub src: u64,
    pub dst: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledProfileActions {
    pub kernel_mappings: Vec<KernelKeyMappingPair>,
    /// Keyed by macOS CGKeyCode (`mac_keycode`) -> action for active driver engine
    pub engine_actions_by_keycode: BTreeMap<u16, KeyAction>,
}

impl Default for Block98Config {
    fn default() -> Self {
        Self {
            active_profile_id: "default".to_string(),
            auto_switch_by_app: true,
            smart_actions_enabled: true,
            keep_driver_in_background: true,
            profiles: vec![
                AppProfile {
                    id: "default".to_string(),
                    name: "Mặc định (Global)".to_string(),
                    app_bundle_ids: Vec::new(),
                    fkey_mode: FKeyMode::MediaFirst,
                    swap_win_mac_modifiers: false,
                    caps_lock_delay_ms: 75,
                    key_bindings: BTreeMap::new(),
                },
                AppProfile {
                    id: "coding".to_string(),
                    name: "Lập trình (IDE / Terminal)".to_string(),
                    app_bundle_ids: vec![
                        "com.apple.dt.Xcode".to_string(),
                        "com.microsoft.VSCode".to_string(),
                        "com.todesktop.230313mzl4w4u92".to_string(),
                        "com.apple.Terminal".to_string(),
                        "com.googlecode.iterm2".to_string(),
                    ],
                    fkey_mode: FKeyMode::StandardFKeys,
                    swap_win_mac_modifiers: false,
                    caps_lock_delay_ms: 0,
                    key_bindings: BTreeMap::new(),
                },
                AppProfile {
                    id: "design".to_string(),
                    name: "Thiết kế (Figma / Creative)".to_string(),
                    app_bundle_ids: vec![
                        "com.figma.Desktop".to_string(),
                        "com.bohemiancoding.sketch3".to_string(),
                    ],
                    fkey_mode: FKeyMode::MediaFirst,
                    swap_win_mac_modifiers: false,
                    caps_lock_delay_ms: 75,
                    key_bindings: BTreeMap::new(),
                },
            ],
            macros: vec![
                MacroDefinition {
                    id: "macro-screenshot".to_string(),
                    name: "Chụp vùng màn hình (Cmd+Shift+4)".to_string(),
                    steps: vec![MacroStep::KeyPress {
                        usage_id: 0x21,
                        modifiers: vec!["cmd".to_string(), "shift".to_string()],
                        label: "4".to_string(),
                    }],
                },
                MacroDefinition {
                    id: "macro-lock-screen".to_string(),
                    name: "Khóa màn hình Mac (Ctrl+Cmd+Q)".to_string(),
                    steps: vec![MacroStep::KeyPress {
                        usage_id: 0x14,
                        modifiers: vec!["ctrl".to_string(), "cmd".to_string()],
                        label: "Q".to_string(),
                    }],
                },
            ],
        }
    }
}

impl Block98Config {
    pub fn active_profile(&self) -> Option<&AppProfile> {
        self.profiles
            .iter()
            .find(|p| p.id == self.active_profile_id)
            .or_else(|| self.profiles.first())
    }

    pub fn profile_for_bundle(&self, bundle_id: &str) -> Option<&AppProfile> {
        if !self.auto_switch_by_app || bundle_id.is_empty() {
            return self.active_profile();
        }
        self.profiles
            .iter()
            .find(|p| p.app_bundle_ids.iter().any(|b| b.eq_ignore_ascii_case(bundle_id)))
            .or_else(|| self.profiles.iter().find(|p| p.id == "default"))
            .or_else(|| self.active_profile())
    }
}

pub fn compile_profile(profile: &AppProfile) -> CompiledProfileActions {
    compile_profile_with_global(profile, None)
}

/// Compiles `profile` while inheriting any custom `key_bindings` from `global` that `profile`
/// has not explicitly overridden (setting a key to `KeyAction::Default` in `profile` reverts
/// that specific key back to factory behavior for that app).
pub fn compile_profile_with_global(
    profile: &AppProfile,
    global: Option<&AppProfile>,
) -> CompiledProfileActions {
    let layout: BTreeMap<String, PhysicalKeySpec> = block98_layout()
        .into_iter()
        .map(|k| (k.id.clone(), k))
        .collect();

    let mut effective_bindings: BTreeMap<String, KeyAction> = BTreeMap::new();
    if let Some(g) = global {
        if g.id != profile.id {
            for (k, v) in &g.key_bindings {
                effective_bindings.insert(k.clone(), v.clone());
            }
        }
    }
    for (k, v) in &profile.key_bindings {
        effective_bindings.insert(k.clone(), v.clone());
    }

    let mut kernel_map: BTreeMap<u64, u64> = BTreeMap::new();
    let mut engine_actions = BTreeMap::new();

    if profile.swap_win_mac_modifiers {
        // Swap Left Opt/Alt (0xE2) <-> Left Cmd/Win (0xE3) and Right Cmd (0xE7) <-> Right Ctrl/Opt
        kernel_map.insert(0x7_0000_00E2, 0x7_0000_00E3);
        kernel_map.insert(0x7_0000_00E3, 0x7_0000_00E2);
        kernel_map.insert(0x7_0000_00E7, 0x7_0000_00E6);
        kernel_map.insert(0x7_0000_00E6, 0x7_0000_00E7);
    }

    for (key_id, action) in &effective_bindings {
        let Some(spec) = layout.get(key_id) else {
            continue;
        };
        if spec.is_fn_physical {
            continue;
        }
        let src_hid = spec.apple_hid_code();
        match action {
            KeyAction::Default => {}
            KeyAction::StandardKey {
                usage_page,
                usage_id,
                ..
            } => {
                let dst = ((*usage_page as u64) << 32) | (*usage_id as u64);
                kernel_map.insert(src_hid, dst);
            }
            KeyAction::Disabled => {
                // In macOS UserKeyMapping, mapping to 0x700000000 disables the key at driver level
                kernel_map.insert(src_hid, 0x7_0000_0000);
            }
            KeyAction::SystemAction { .. }
            | KeyAction::ShortcutCombo { .. }
            | KeyAction::Macro { .. }
            | KeyAction::TextSnippet { .. }
            | KeyAction::LaunchApp { .. } => {
                if let Some(kc) = spec.mac_keycode {
                    engine_actions.insert(kc, action.clone());
                }
            }
        }
    }

    let kernel_mappings = kernel_map
        .into_iter()
        .map(|(src, dst)| KernelKeyMappingPair { src, dst })
        .collect();

    CompiledProfileActions {
        kernel_mappings,
        engine_actions_by_keycode: engine_actions,
    }
}

/// Maps USB HID Usage ID (Page 0x07) to macOS `CGKeyCode` (`kVK_*`) for `CGEventPost`.
pub fn hid_usage_to_mac_keycode(usage_id: u32) -> Option<u16> {
    for k in block98_layout() {
        if k.usage_page == 0x07 && k.usage_id == usage_id {
            if let Some(kc) = k.mac_keycode {
                return Some(kc);
            }
        }
    }
    match usage_id {
        0x49 => Some(114), // Help/Insert
        0x4D => Some(119), // End
        0xE6 => Some(61),  // Right Option
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_kernel_and_engine_bindings_separately() {
        let mut profile = Block98Config::default().profiles.remove(0);
        profile.swap_win_mac_modifiers = true;
        profile.key_bindings.insert(
            "caps".into(),
            KeyAction::StandardKey {
                usage_page: 0x07,
                usage_id: 0x29,
                label: "Esc".into(),
            },
        );
        profile.key_bindings.insert(
            "home".into(),
            KeyAction::ShortcutCombo {
                modifiers: vec!["cmd".into(), "shift".into()],
                key_usage: 0x21,
                label: "Cmd+Shift+4".into(),
            },
        );
        profile.key_bindings.insert(
            "pgdn".into(),
            KeyAction::SystemAction {
                system_action: SystemActionKind::AppExpose,
                label: "App Exposé".into(),
            },
        );
        let compiled = compile_profile(&profile);
        assert!(compiled
            .kernel_mappings
            .iter()
            .any(|p| p.src == 0x7_0000_0039 && p.dst == 0x7_0000_0029));
        assert!(compiled
            .kernel_mappings
            .iter()
            .any(|p| p.src == 0x7_0000_00E2 && p.dst == 0x7_0000_00E3));
        assert!(compiled.engine_actions_by_keycode.contains_key(&115));
        assert!(compiled.engine_actions_by_keycode.contains_key(&121));
    }

    #[test]
    fn app_profile_inherits_global_key_bindings_unless_overridden() {
        let mut cfg = Block98Config::default();
        cfg.profiles[0].key_bindings.insert(
            "pgdn".into(),
            KeyAction::SystemAction {
                system_action: SystemActionKind::AppExpose,
                label: "App Exposé".into(),
            },
        );
        cfg.profiles[0].key_bindings.insert(
            "pgup".into(),
            KeyAction::StandardKey {
                usage_page: 0xFF01,
                usage_id: 0x0010,
                label: "Mission Control".into(),
            },
        );

        // Switching to "coding" (which has empty key_bindings by default) must keep pgup & pgdn active!
        let coding = &cfg.profiles[1];
        let compiled_coding = compile_profile_with_global(coding, Some(&cfg.profiles[0]));
        assert!(compiled_coding
            .kernel_mappings
            .iter()
            .any(|p| p.src == 0x7_0000_004B && p.dst == 0xFF01_0000_0010));
        assert!(compiled_coding.engine_actions_by_keycode.contains_key(&121));
    }
}
