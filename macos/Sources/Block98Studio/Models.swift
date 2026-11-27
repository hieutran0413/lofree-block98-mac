import Foundation

public enum TransportKindDTO: String, Codable, Sendable {
    case bluetoothLe = "bluetooth_le"
    case usbWired = "usb_wired"
    case wireless24G = "wireless24_g"

    public var shortBadge: String {
        switch self {
        case .bluetoothLe: return "BLE"
        case .usbWired: return "USB"
        case .wireless24G: return "2.4G"
        }
    }

    public var isBluetooth: Bool { self == .bluetoothLe }
}

public struct HidCollectionSummaryDTO: Codable, Sendable, Identifiable {
    public var id: String { "\(usage_page):\(usage):\(report_ids)" }
    public let usage_page: UInt32
    public let usage: UInt32
    public let usage_page_name: String
    public let report_ids: [UInt8]
    public let has_input: Bool
    public let has_output: Bool
    public let has_feature: Bool
    public let is_vendor_defined: Bool
}

public struct DecodedReportDescriptorDTO: Codable, Sendable {
    public let byte_len: Int
    public let raw_hex: String
    public let collections: [HidCollectionSummaryDTO]
    public let has_vendor_collection: Bool
    public let has_compx_report_08: Bool
}

public struct HidInterfaceSummaryDTO: Codable, Sendable, Identifiable {
    public var id: String { "\(usage_page):\(usage):\(max_input_report_size)" }
    public let usage_page: UInt32
    public let usage: UInt32
    public let max_input_report_size: Int32
    public let max_output_report_size: Int32
    public let max_feature_report_size: Int32
    public let descriptor: DecodedReportDescriptorDTO?
}

public struct Block98DeviceInfoDTO: Codable, Sendable, Identifiable, Equatable {
    public let id: String
    public let product: String
    public let manufacturer: String
    public let transport: TransportKindDTO
    public let transport_label: String
    public let vendor_id: UInt16
    public let product_id: UInt16
    public let version_number: UInt16
    public let location_id: Int64
    public let device_address: String?
    public let unique_id: String?
    public let has_vendor_ff02: Bool
    public let interfaces: [HidInterfaceSummaryDTO]

    public static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.id == rhs.id && lhs.version_number == rhs.version_number && lhs.has_vendor_ff02 == rhs.has_vendor_ff02
    }

    public var firmwareVersionText: String {
        let major = (version_number >> 8) & 0xFF
        let minor = version_number & 0xFF
        return String(format: "v%d.%02x", major, minor)
    }

    public var displayTitle: String {
        "Lofree Block 98"
    }
}

public enum KeyPaletteDTO: String, Codable, Sendable {
    case alphanumeric
    case modifier
    case accentOrange = "accent_orange"
    case darkControl = "dark_control"
}

public struct PhysicalKeySpecDTO: Codable, Sendable, Identifiable {
    public let id: String
    public let row: UInt8
    public let col: UInt8
    public let x_u: Double
    public let y_u: Double
    public let width_u: Double
    public let height_u: Double
    public let usage_page: UInt32
    public let usage_id: UInt32
    public let mac_keycode: UInt16?
    public let label: String
    public let sub_label: String?
    public let fn_label: String?
    public let palette: KeyPaletteDTO
    public let is_fn_physical: Bool
}

public struct StandardKeyOptionDTO: Codable, Sendable, Identifiable {
    public var id: String {
        if let sys = system_action {
            return "sys:\(sys)"
        }
        return "\(usage_page):\(usage_id):\(label)"
    }
    public let label: String
    public let category: String
    public let usage_page: UInt32
    public let usage_id: UInt32
    public let mac_keycode: UInt16?
    public let system_action: String?
    public let keywords: String?
}

public struct FnComboGuideDTO: Codable, Sendable, Identifiable {
    public var id: String { combo }
    public let combo: String
    public let category: String
    public let description: String
}

public enum FKeyModeDTO: String, Codable, Sendable {
    case mediaFirst = "media_first"
    case standardFKeys = "standard_f_keys"
}

public enum KeyActionDTO: Codable, Sendable, Equatable {
    case `default`
    case standardKey(usage_page: UInt32, usage_id: UInt32, label: String)
    case systemAction(system_action: String, label: String)
    case shortcutCombo(modifiers: [String], key_usage: UInt32, label: String)
    case macro(macro_id: String, label: String)
    case textSnippet(text: String, label: String)
    case launchApp(target: String, label: String)
    case disabled

    enum CodingKeys: String, CodingKey {
        case kind, usage_page, usage_id, system_action, label, modifiers, key_usage, macro_id, text, target
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let kind = try c.decode(String.self, forKey: .kind)
        switch kind {
        case "default":
            self = .default
        case "standard_key":
            self = .standardKey(
                usage_page: try c.decode(UInt32.self, forKey: .usage_page),
                usage_id: try c.decode(UInt32.self, forKey: .usage_id),
                label: try c.decode(String.self, forKey: .label)
            )
        case "system_action":
            self = .systemAction(
                system_action: try c.decode(String.self, forKey: .system_action),
                label: try c.decode(String.self, forKey: .label)
            )
        case "shortcut_combo":
            self = .shortcutCombo(
                modifiers: try c.decode([String].self, forKey: .modifiers),
                key_usage: try c.decode(UInt32.self, forKey: .key_usage),
                label: try c.decode(String.self, forKey: .label)
            )
        case "macro":
            self = .macro(
                macro_id: try c.decode(String.self, forKey: .macro_id),
                label: try c.decode(String.self, forKey: .label)
            )
        case "text_snippet":
            self = .textSnippet(
                text: try c.decode(String.self, forKey: .text),
                label: try c.decode(String.self, forKey: .label)
            )
        case "launch_app":
            self = .launchApp(
                target: try c.decode(String.self, forKey: .target),
                label: try c.decode(String.self, forKey: .label)
            )
        case "disabled":
            self = .disabled
        default:
            self = .default
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .default:
            try c.encode("default", forKey: .kind)
        case .standardKey(let up, let uid, let label):
            try c.encode("standard_key", forKey: .kind)
            try c.encode(up, forKey: .usage_page)
            try c.encode(uid, forKey: .usage_id)
            try c.encode(label, forKey: .label)
        case .systemAction(let sysAct, let label):
            try c.encode("system_action", forKey: .kind)
            try c.encode(sysAct, forKey: .system_action)
            try c.encode(label, forKey: .label)
        case .shortcutCombo(let modifiers, let keyUsage, let label):
            try c.encode("shortcut_combo", forKey: .kind)
            try c.encode(modifiers, forKey: .modifiers)
            try c.encode(keyUsage, forKey: .key_usage)
            try c.encode(label, forKey: .label)
        case .macro(let macroId, let label):
            try c.encode("macro", forKey: .kind)
            try c.encode(macroId, forKey: .macro_id)
            try c.encode(label, forKey: .label)
        case .textSnippet(let text, let label):
            try c.encode("text_snippet", forKey: .kind)
            try c.encode(text, forKey: .text)
            try c.encode(label, forKey: .label)
        case .launchApp(let target, let label):
            try c.encode("launch_app", forKey: .kind)
            try c.encode(target, forKey: .target)
            try c.encode(label, forKey: .label)
        case .disabled:
            try c.encode("disabled", forKey: .kind)
        }
    }

    public var isCustomized: Bool {
        if case .default = self { return false }
        return true
    }

    public var requiresAccessibility: Bool {
        switch self {
        case .systemAction, .shortcutCombo, .macro, .textSnippet, .launchApp:
            return true
        case .default, .standardKey, .disabled:
            return false
        }
    }

    public var shortSummary: String {
        switch self {
        case .default: return "Mặc định"
        case .standardKey(_, _, let label): return label
        case .systemAction(_, let label): return label
        case .shortcutCombo(_, _, let label): return label
        case .macro(_, let label): return "Macro: \(label)"
        case .textSnippet(_, let label): return "Văn bản: \(label)"
        case .launchApp(_, let label): return "Mở: \(label)"
        case .disabled: return "Đã khóa"
        }
    }
}

public enum MacroStepDTO: Codable, Sendable, Equatable, Identifiable {
    case keyPress(usage_id: UInt32, modifiers: [String], label: String)
    case delayMs(ms: UInt32)
    case text(text: String)

    public var id: String {
        switch self {
        case .keyPress(let u, let m, let l): return "kp-\(u)-\(m.joined())-\(l)"
        case .delayMs(let ms): return "dl-\(ms)"
        case .text(let t): return "tx-\(t)"
        }
    }

    enum CodingKeys: String, CodingKey {
        case step_type, usage_id, modifiers, label, ms, text
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let st = try c.decode(String.self, forKey: .step_type)
        switch st {
        case "key_press":
            self = .keyPress(
                usage_id: try c.decode(UInt32.self, forKey: .usage_id),
                modifiers: try c.decode([String].self, forKey: .modifiers),
                label: try c.decode(String.self, forKey: .label)
            )
        case "delay_ms":
            self = .delayMs(ms: try c.decode(UInt32.self, forKey: .ms))
        default:
            self = .text(text: try c.decode(String.self, forKey: .text))
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .keyPress(let u, let m, let l):
            try c.encode("key_press", forKey: .step_type)
            try c.encode(u, forKey: .usage_id)
            try c.encode(m, forKey: .modifiers)
            try c.encode(l, forKey: .label)
        case .delayMs(let ms):
            try c.encode("delay_ms", forKey: .step_type)
            try c.encode(ms, forKey: .ms)
        case .text(let t):
            try c.encode("text", forKey: .step_type)
            try c.encode(t, forKey: .text)
        }
    }
}

public struct MacroDefinitionDTO: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var name: String
    public var steps: [MacroStepDTO]
}

public struct AppProfileDTO: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var name: String
    public var app_bundle_ids: [String]
    public var fkey_mode: FKeyModeDTO
    public var swap_win_mac_modifiers: Bool
    public var caps_lock_delay_ms: UInt32
    public var key_bindings: [String: KeyActionDTO]
}

public struct Block98ConfigDTO: Codable, Sendable, Equatable {
    public var active_profile_id: String
    public var auto_switch_by_app: Bool
    public var smart_actions_enabled: Bool
    public var keep_driver_in_background: Bool
    public var profiles: [AppProfileDTO]
    public var macros: [MacroDefinitionDTO]

    enum CodingKeys: String, CodingKey {
        case active_profile_id
        case auto_switch_by_app
        case smart_actions_enabled
        case keep_driver_in_background
        case profiles
        case macros
    }

    public init(
        active_profile_id: String,
        auto_switch_by_app: Bool,
        smart_actions_enabled: Bool,
        keep_driver_in_background: Bool = true,
        profiles: [AppProfileDTO],
        macros: [MacroDefinitionDTO]
    ) {
        self.active_profile_id = active_profile_id
        self.auto_switch_by_app = auto_switch_by_app
        self.smart_actions_enabled = smart_actions_enabled
        self.keep_driver_in_background = keep_driver_in_background
        self.profiles = profiles
        self.macros = macros
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.active_profile_id = try c.decode(String.self, forKey: .active_profile_id)
        self.auto_switch_by_app = try c.decode(Bool.self, forKey: .auto_switch_by_app)
        self.smart_actions_enabled = try c.decode(Bool.self, forKey: .smart_actions_enabled)
        self.keep_driver_in_background = try c.decodeIfPresent(Bool.self, forKey: .keep_driver_in_background) ?? true
        self.profiles = try c.decode([AppProfileDTO].self, forKey: .profiles)
        self.macros = try c.decode([MacroDefinitionDTO].self, forKey: .macros)
    }
}

public struct PermissionStateDTO: Codable, Sendable, Equatable {
    public let input_monitoring_granted: Bool
    public let accessibility_granted: Bool
}

public struct LiveTelemetryDTO: Codable, Sendable, Equatable {
    public let device_id: String
    public let connected: Bool
    public let transport: TransportKindDTO
    public let fkey_mode: FKeyModeDTO
    public let caps_lock_on: Bool
    public let caps_lock_delay_ms: Int64
    public let key_repeat_ms: Int64
    public let initial_key_repeat_ms: Int64
    public let active_kernel_remaps_count: Int
    public let active_engine_macros_count: Int
    public let permissions: PermissionStateDTO
    public let engine_tap_running: Bool
    public let hid_monitor_running: Bool
    public let last_activity_ns: UInt64
}

public struct KeyEventSampleDTO: Codable, Sendable, Identifiable {
    public var id: UInt64 { seq }
    public let seq: UInt64
    public let usage_page: UInt32
    public let usage_id: UInt32
    public let pressed: Bool
    public let timestamp_ms: UInt64
    public let interval_ms: UInt64
    public let chatter_warning: Bool
}

public struct CompxProbeReportDTO: Codable, Sendable, Identifiable {
    public var id: UInt8 { command }
    public let command: UInt8
    public let command_name: String
    public let tx_hex: String
    public let rx_hex: String?
    public let status: UInt8?
    public let supported: Bool
    public let note: String
}

public struct HardwareProbeResultDTO: Codable, Sendable {
    public let device_id: String
    public let transport: TransportKindDTO
    public let has_vendor_ff02: Bool
    public let compx_reports: [CompxProbeReportDTO]
    public let summary: String
}

public struct BleGattServiceDTO: Sendable, Identifiable {
    public var id: String { uuid }
    public let uuid: String
    public let name: String
    public let characteristics: [String]
}

public struct BleTelemetryDTO: Sendable {
    public var batteryPercent: Int?
    public var manufacturerName: String?
    public var modelNumber: String?
    public var firmwareRevision: String?
    public var hardwareRevision: String?
    public var discoveredServices: [BleGattServiceDTO] = []
    public var stateDescription: String = "Đang chờ Bluetooth"
    public var lastUpdated: Date?
}

public enum StudioTab: String, CaseIterable, Identifiable {
    case keys = "Phím & Tác vụ"
    case smartActions = "Smart Actions"
    case fnAndLights = "Fn & Đèn nền"
    case profiles = "Hồ sơ Ứng dụng"
    case diagnostics = "Pin & Chẩn đoán"

    public var id: String { rawValue }

    public var icon: String {
        switch self {
        case .keys: return "keyboard"
        case .smartActions: return "bolt.badge.a"
        case .fnAndLights: return "sun.max.fill"
        case .profiles: return "square.stack.3d.up.fill"
        case .diagnostics: return "antenna.radiowaves.left.and.right"
        }
    }
}
