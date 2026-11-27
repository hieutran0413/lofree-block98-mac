import CBlock98FFI
import Foundation

public enum Block98BridgeError: LocalizedError, Sendable {
    case ffi(String)
    case encoding(String)
    case disconnected

    public var errorDescription: String? {
        switch self {
        case .ffi(let msg): return msg
        case .encoding(let msg): return msg
        case .disconnected: return "Chưa kết nối Lofree Block 98."
        }
    }
}

private func takeOwnedCString(_ ptr: UnsafeMutablePointer<CChar>?) -> String {
    guard let ptr else { return "" }
    defer { block98_free_string(ptr) }
    return String(cString: ptr)
}

private func consumeError(_ ptr: UnsafeMutablePointer<CChar>?) -> String {
    guard let ptr else { return "Lỗi FFI không xác định" }
    defer { block98_free_string(ptr) }
    return String(cString: ptr)
}

private final class HandleBox: @unchecked Sendable {
    let raw: OpaquePointer

    init(_ raw: OpaquePointer) {
        self.raw = raw
    }

    deinit {
        block98_close_device(raw)
    }
}

public final class Block98Bridge: @unchecked Sendable {
    private let queue = DispatchQueue(label: "com.lofree.block98.bridge", qos: .userInitiated)
    private var box: HandleBox?
    private let decoder = JSONDecoder()
    private let encoder = JSONEncoder()

    public init() {}

    private func runOnQueue<T: Sendable>(_ work: @escaping @Sendable () throws -> T) async throws -> T {
        try await withCheckedThrowingContinuation { continuation in
            queue.async {
                do {
                    continuation.resume(returning: try work())
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    public static func listDevices() async throws -> [Block98DeviceInfoDTO] {
        try await withCheckedThrowingContinuation { cont in
            DispatchQueue.global(qos: .userInitiated).async {
                do {
                    guard let ptr = block98_list_devices_json() else {
                        cont.resume(returning: [])
                        return
                    }
                    let json = takeOwnedCString(ptr)
                    let data = Data(json.utf8)
                    cont.resume(returning: try JSONDecoder().decode([Block98DeviceInfoDTO].self, from: data))
                } catch {
                    cont.resume(throwing: error)
                }
            }
        }
    }

    public static func loadLayout() -> [PhysicalKeySpecDTO] {
        guard let ptr = block98_layout_json() else { return [] }
        let json = takeOwnedCString(ptr)
        return (try? JSONDecoder().decode([PhysicalKeySpecDTO].self, from: Data(json.utf8))) ?? []
    }

    public static func loadStandardCatalog() -> [StandardKeyOptionDTO] {
        guard let ptr = block98_standard_catalog_json() else { return [] }
        let json = takeOwnedCString(ptr)
        return (try? JSONDecoder().decode([StandardKeyOptionDTO].self, from: Data(json.utf8))) ?? []
    }

    public static func loadFnGuide() -> [FnComboGuideDTO] {
        guard let ptr = block98_fn_guide_json() else { return [] }
        let json = takeOwnedCString(ptr)
        return (try? JSONDecoder().decode([FnComboGuideDTO].self, from: Data(json.utf8))) ?? []
    }

    public static func checkPermissions() -> PermissionStateDTO {
        guard let ptr = block98_permissions_json() else {
            return PermissionStateDTO(input_monitoring_granted: false, accessibility_granted: false)
        }
        let json = takeOwnedCString(ptr)
        return (try? JSONDecoder().decode(PermissionStateDTO.self, from: Data(json.utf8)))
            ?? PermissionStateDTO(input_monitoring_granted: false, accessibility_granted: false)
    }

    public static func requestInputMonitoring() -> Bool {
        block98_request_input_monitoring()
    }

    public static func requestAccessibility() -> Bool {
        block98_request_accessibility()
    }

    public static func isBackgroundDriverRunning() -> Bool {
        block98_is_background_driver_running()
    }

    public static func backgroundDriverPID() -> Int32? {
        let pid = block98_background_driver_pid()
        return pid > 0 ? pid : nil
    }

    @discardableResult
    public static func notifyDriverReload() -> Bool {
        block98_notify_driver_reload()
    }

    @discardableResult
    public static func notifyDriverQuit() -> Bool {
        block98_notify_driver_quit()
    }

    public func open(deviceID: String?, manageDriver: Bool = true) async throws {
        try await runOnQueue {
            self.box = nil
            var errPtr: UnsafeMutablePointer<CChar>?
            let opened: OpaquePointer? = if let deviceID {
                deviceID.withCString { block98_open_device_with_mode($0, manageDriver, &errPtr) }
            } else {
                block98_open_device_with_mode(nil, manageDriver, &errPtr)
            }
            guard let opened else {
                throw Block98BridgeError.ffi(consumeError(errPtr))
            }
            self.box = HandleBox(opened)
        }
    }

    public func setManageDriver(_ manage: Bool) async {
        _ = try? await runOnQueue {
            if let raw = self.box?.raw {
                block98_set_session_manages_driver(raw, manage)
            }
        }
    }

    public func close() async {
        _ = try? await runOnQueue {
            self.box = nil
        }
    }

    public func loadConfig() async throws -> Block98ConfigDTO {
        try await runOnQueue {
            guard let raw = self.box?.raw else { throw Block98BridgeError.disconnected }
            var errPtr: UnsafeMutablePointer<CChar>?
            guard let ptr = block98_load_config_json(raw, &errPtr) else {
                throw Block98BridgeError.ffi(consumeError(errPtr))
            }
            let json = takeOwnedCString(ptr)
            return try self.decoder.decode(Block98ConfigDTO.self, from: Data(json.utf8))
        }
    }

    public func applyConfig(_ cfg: Block98ConfigDTO) async throws -> Block98ConfigDTO {
        try await runOnQueue {
            guard let raw = self.box?.raw else { throw Block98BridgeError.disconnected }
            let encoded = try self.encoder.encode(cfg)
            guard let body = String(data: encoded, encoding: .utf8) else {
                throw Block98BridgeError.encoding("Không mã hóa được JSON cấu hình")
            }
            var errPtr: UnsafeMutablePointer<CChar>?
            let outPtr = body.withCString { block98_apply_config_json(raw, $0, &errPtr) }
            guard let outPtr else {
                throw Block98BridgeError.ffi(consumeError(errPtr))
            }
            let outJson = takeOwnedCString(outPtr)
            return try self.decoder.decode(Block98ConfigDTO.self, from: Data(outJson.utf8))
        }
    }

    public func pollTelemetry() async throws -> LiveTelemetryDTO {
        try await runOnQueue {
            guard let raw = self.box?.raw else { throw Block98BridgeError.disconnected }
            var errPtr: UnsafeMutablePointer<CChar>?
            guard let ptr = block98_poll_telemetry_json(raw, &errPtr) else {
                throw Block98BridgeError.ffi(consumeError(errPtr))
            }
            let json = takeOwnedCString(ptr)
            return try self.decoder.decode(LiveTelemetryDTO.self, from: Data(json.utf8))
        }
    }

    public func drainKeyEvents(afterSeq: UInt64) async throws -> [KeyEventSampleDTO] {
        try await runOnQueue {
            guard let raw = self.box?.raw else { throw Block98BridgeError.disconnected }
            var errPtr: UnsafeMutablePointer<CChar>?
            guard let ptr = block98_drain_key_events_json(raw, afterSeq, &errPtr) else {
                throw Block98BridgeError.ffi(consumeError(errPtr))
            }
            let json = takeOwnedCString(ptr)
            return try self.decoder.decode([KeyEventSampleDTO].self, from: Data(json.utf8))
        }
    }

    public func setFKeyMode(_ mode: FKeyModeDTO) async throws -> Block98ConfigDTO {
        try await runOnQueue {
            guard let raw = self.box?.raw else { throw Block98BridgeError.disconnected }
            var errPtr: UnsafeMutablePointer<CChar>?
            let val: UInt8 = (mode == .standardFKeys) ? 1 : 0
            guard let ptr = block98_set_fkey_mode_json(raw, val, &errPtr) else {
                throw Block98BridgeError.ffi(consumeError(errPtr))
            }
            let json = takeOwnedCString(ptr)
            return try self.decoder.decode(Block98ConfigDTO.self, from: Data(json.utf8))
        }
    }

    public func notifyFrontmostBundle(_ bundleID: String) async -> String? {
        try? await runOnQueue {
            guard let raw = self.box?.raw else { return nil }
            var errPtr: UnsafeMutablePointer<CChar>?
            let ptr = bundleID.withCString { block98_notify_frontmost_bundle(raw, $0, &errPtr) }
            if let errPtr {
                block98_free_string(errPtr)
            }
            guard let ptr else { return nil }
            let id = takeOwnedCString(ptr)
            return id.isEmpty ? nil : id
        }
    }

    public func probeHardware() async throws -> HardwareProbeResultDTO {
        try await runOnQueue {
            guard let raw = self.box?.raw else { throw Block98BridgeError.disconnected }
            var errPtr: UnsafeMutablePointer<CChar>?
            guard let ptr = block98_probe_hardware_json(raw, &errPtr) else {
                throw Block98BridgeError.ffi(consumeError(errPtr))
            }
            let json = takeOwnedCString(ptr)
            return try self.decoder.decode(HardwareProbeResultDTO.self, from: Data(json.utf8))
        }
    }

    public func setLEDs(bitmask: UInt8) async throws {
        try await runOnQueue {
            guard let raw = self.box?.raw else { throw Block98BridgeError.disconnected }
            var errPtr: UnsafeMutablePointer<CChar>?
            let ok = block98_set_leds(raw, bitmask, &errPtr)
            if !ok {
                throw Block98BridgeError.ffi(consumeError(errPtr))
            }
        }
    }

    public func restartHidMonitor() async {
        _ = try? await runOnQueue {
            if let raw = self.box?.raw {
                block98_restart_hid_monitor(raw)
            }
        }
    }

    @discardableResult
    public func syncHealth(forceReapply: Bool = false) async -> Bool {
        (try? await runOnQueue {
            guard let raw = self.box?.raw else { return false }
            return block98_sync_health(raw, forceReapply)
        }) ?? false
    }

    public func triggerAction(_ action: KeyActionDTO) async throws {
        try await runOnQueue {
            guard let raw = self.box?.raw else { throw Block98BridgeError.disconnected }
            let encoded = try self.encoder.encode(action)
            guard let body = String(data: encoded, encoding: .utf8) else {
                throw Block98BridgeError.encoding("Không mã hóa được action JSON")
            }
            var errPtr: UnsafeMutablePointer<CChar>?
            let ok = body.withCString { block98_trigger_action_json(raw, $0, &errPtr) }
            if !ok {
                throw Block98BridgeError.ffi(consumeError(errPtr))
            }
        }
    }
}
