import AppKit
import Foundation
import Observation
import ServiceManagement

@MainActor
@Observable
final class Block98Store {
    var devices: [Block98DeviceInfoDTO] = []
    var activeDevice: Block98DeviceInfoDTO?
    var telemetry: LiveTelemetryDTO?
    var bleTelemetry = BleTelemetryDTO()
    var config: Block98ConfigDTO?
    var draftConfig: Block98ConfigDTO?
    var hardwareProbe: HardwareProbeResultDTO?

    let physicalKeys: [PhysicalKeySpecDTO]
    let standardCatalog: [StandardKeyOptionDTO]
    let fnGuide: [FnComboGuideDTO]

    var selectedTab: StudioTab = .keys
    var isTabTransitionLoading: Bool = false
    var selectedKeyId: String? = "caps"
    var pressedUsageIds: Set<UInt32> = []
    var recentKeyEvents: [KeyEventSampleDTO] = []
    var lastChatterKeyLabel: String?

    var isBusy: Bool = false
    var statusMessage: String?
    var errorMessage: String?
    var permissions = PermissionStateDTO(input_monitoring_granted: false, accessibility_granted: false)

    var language: AppLanguage = UserDefaults.standard.string(forKey: "block98.language")
        .flatMap(AppLanguage.init(rawValue:)) ?? AppLanguage.systemDefault {
        didSet {
            UserDefaults.standard.set(language.rawValue, forKey: "block98.language")
        }
    }

    var launchAtLoginEnabled: Bool = SMAppService.mainApp.status == .enabled

    func tr(_ en: String, _ vi: String, _ zh: String) -> String {
        L10n.t(language, en: en, vi: vi, zh: zh)
    }

    @ObservationIgnored private let bridge = Block98Bridge()
    @ObservationIgnored private var rawDevices: [Block98DeviceInfoDTO] = []
    @ObservationIgnored private var bleMonitor: BluetoothGattMonitor?
    @ObservationIgnored private var hotReloadTask: Task<Void, Never>?
    @ObservationIgnored private var keyStreamTask: Task<Void, Never>?
    @ObservationIgnored private var tabLoadTask: Task<Void, Never>?
    @ObservationIgnored private var statusClearTask: Task<Void, Never>?
    @ObservationIgnored private var workspaceObserver: NSObjectProtocol?
    @ObservationIgnored private var lastEventSeq: UInt64 = 0
    @ObservationIgnored private var started = false

    init() {
        self.physicalKeys = Block98Bridge.loadLayout()
        self.standardCatalog = Block98Bridge.loadStandardCatalog()
        self.fnGuide = Block98Bridge.loadFnGuide()
    }

    var activeProfile: AppProfileDTO? {
        guard let cfg = draftConfig else { return nil }
        return cfg.profiles.first(where: { $0.id == cfg.active_profile_id }) ?? cfg.profiles.first
    }

    var selectedKeySpec: PhysicalKeySpecDTO? {
        guard let id = selectedKeyId else { return nil }
        return physicalKeys.first(where: { $0.id == id })
    }

    var hasPendingChanges: Bool {
        guard let c = config, let d = draftConfig else { return false }
        return c != d
    }

    var resolvedBatteryPercent: Int? {
        bleTelemetry.batteryPercent
    }

    func selectTab(_ tab: StudioTab) {
        guard tab != selectedTab else { return }
        tabLoadTask?.cancel()
        selectedTab = tab
        isTabTransitionLoading = true
        let target = tab
        tabLoadTask = Task {
            if activeDevice != nil && !isBusy {
                if let latest = try? await bridge.pollTelemetry(),
                   !Task.isCancelled, selectedTab == target {
                    telemetry = latest
                }
            } else {
                try? await Task.sleep(for: .milliseconds(50))
            }
            if !Task.isCancelled && selectedTab == target {
                isTabTransitionLoading = false
            }
        }
    }

    func start() async {
        guard !started else { return }
        started = true

        bleMonitor = BluetoothGattMonitor { [weak self] ble in
            self?.bleTelemetry = ble
        }
        bleMonitor?.start()

        installFrontmostAppObserver()
        await refreshDevices(autoConnect: true)
        startHotReloadLoop()
    }

    /// Deduplicates simultaneous USB + BLE detections of the single physical Block98 keyboard
    /// so the sidebar shows the active connection mode cleanly (Logitech Options+ behavior).
    static func consolidatedDevices(
        from raw: [Block98DeviceInfoDTO],
        preferredActive: Block98DeviceInfoDTO?
    ) -> [Block98DeviceInfoDTO] {
        guard raw.count > 1 else { return raw }
        if let usb = raw.first(where: { $0.transport == .usbWired }) {
            if let active = preferredActive, active.transport == .bluetoothLe,
               raw.contains(where: { $0.id == active.id }) {
                return [active]
            }
            return [usb]
        }
        if let g24 = raw.first(where: { $0.transport == .wireless24G }) {
            return [g24]
        }
        return [raw[0]]
    }

    private func preferredConnection(in found: [Block98DeviceInfoDTO]) -> Block98DeviceInfoDTO? {
        found.first(where: { $0.transport == .usbWired })
            ?? found.first(where: { $0.transport == .wireless24G })
            ?? found.first(where: { $0.transport == .bluetoothLe })
            ?? found.first
    }

    private func syncSidebarDevices() {
        let consolidated = Self.consolidatedDevices(from: rawDevices, preferredActive: activeDevice)
        if consolidated != devices {
            devices = consolidated
        }
    }

    func refreshDevices(autoConnect: Bool) async {
        permissions = Block98Bridge.checkPermissions()
        do {
            let found = try await Block98Bridge.listDevices()
            rawDevices = found

            if found.isEmpty {
                devices = []
                activeDevice = nil
                telemetry = nil
                await bridge.close()
                return
            }

            if let current = activeDevice, let updated = found.first(where: { $0.id == current.id }) {
                activeDevice = updated
            } else if autoConnect, let target = preferredConnection(in: found) {
                await connect(device: target)
            }
            syncSidebarDevices()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    func connect(device: Block98DeviceInfoDTO) async {
        isBusy = true
        errorMessage = nil
        defer { isBusy = false }
        do {
            try await bridge.open(deviceID: device.id)
            activeDevice = device
            let loadedCfg = try await bridge.loadConfig()
            config = loadedCfg
            draftConfig = loadedCfg
            telemetry = try await bridge.pollTelemetry()
            permissions = telemetry?.permissions ?? Block98Bridge.checkPermissions()
            hardwareProbe = try? await bridge.probeHardware()
            if device.transport.isBluetooth {
                bleMonitor?.refresh()
            }
            syncSidebarDevices()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    func applyDraftChanges() async {
        guard let draft = draftConfig else { return }
        isBusy = true
        errorMessage = nil
        defer { isBusy = false }
        do {
            let saved = try await bridge.applyConfig(draft)
            config = saved
            draftConfig = saved
            telemetry = try await bridge.pollTelemetry()
            flashStatus(tr(
                "Applied settings to Lofree Block 98",
                "Đã áp dụng cấu hình cho Lofree Block 98",
                "已将设置应用到 Lofree Block 98"
            ))
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    func revertDraftChanges() {
        draftConfig = config
    }

    func updateActiveProfile(_ mutate: (inout AppProfileDTO) -> Void) {
        guard var cfg = draftConfig else { return }
        guard let idx = cfg.profiles.firstIndex(where: { $0.id == cfg.active_profile_id }) else { return }
        mutate(&cfg.profiles[idx])
        draftConfig = cfg
    }

    func setKeyAction(keyId: String, action: KeyActionDTO) {
        updateActiveProfile { profile in
            if case .default = action {
                profile.key_bindings.removeValue(forKey: keyId)
            } else {
                profile.key_bindings[keyId] = action
            }
        }
    }

    func setFKeyModeImmediately(_ mode: FKeyModeDTO) async {
        updateActiveProfile { $0.fkey_mode = mode }
        await applyDraftChanges()
    }

    func switchProfile(to profileId: String) async {
        guard var cfg = draftConfig else { return }
        cfg.active_profile_id = profileId
        draftConfig = cfg
        await applyDraftChanges()
    }

    func addProfile(name: String, bundleIds: [String]) async {
        guard var cfg = draftConfig else { return }
        let cleanId = "profile-" + UUID().uuidString.prefix(8).lowercased()
        let newProfile = AppProfileDTO(
            id: cleanId,
            name: name.isEmpty ? "Hồ sơ mới" : name,
            app_bundle_ids: bundleIds,
            fkey_mode: activeProfile?.fkey_mode ?? .mediaFirst,
            swap_win_mac_modifiers: false,
            caps_lock_delay_ms: 75,
            key_bindings: [:]
        )
        cfg.profiles.append(newProfile)
        cfg.active_profile_id = cleanId
        draftConfig = cfg
        await applyDraftChanges()
    }

    func deleteProfile(id: String) async {
        guard id != "default", var cfg = draftConfig else { return }
        cfg.profiles.removeAll { $0.id == id }
        if cfg.active_profile_id == id {
            cfg.active_profile_id = cfg.profiles.first?.id ?? "default"
        }
        draftConfig = cfg
        await applyDraftChanges()
    }

    func addOrUpdateMacro(_ macro: MacroDefinitionDTO) async {
        guard var cfg = draftConfig else { return }
        if let idx = cfg.macros.firstIndex(where: { $0.id == macro.id }) {
            cfg.macros[idx] = macro
        } else {
            cfg.macros.append(macro)
        }
        draftConfig = cfg
        await applyDraftChanges()
    }

    func deleteMacro(id: String) async {
        guard var cfg = draftConfig else { return }
        cfg.macros.removeAll { $0.id == id }
        for i in cfg.profiles.indices {
            cfg.profiles[i].key_bindings = cfg.profiles[i].key_bindings.filter { _, act in
                if case .macro(let mid, _) = act { return mid != id }
                return true
            }
        }
        draftConfig = cfg
        await applyDraftChanges()
    }

    func toggleLaunchAtLogin(_ enabled: Bool) {
        do {
            if enabled {
                try SMAppService.mainApp.register()
            } else {
                try SMAppService.mainApp.unregister()
            }
            launchAtLoginEnabled = SMAppService.mainApp.status == .enabled
        } catch {
            errorMessage = error.localizedDescription
            launchAtLoginEnabled = SMAppService.mainApp.status == .enabled
        }
    }

    func runProbeNow() async {
        isBusy = true
        defer { isBusy = false }
        bleMonitor?.refresh()
        do {
            hardwareProbe = try await bridge.probeHardware()
            flashStatus(tr(
                "Hardware diagnostics refreshed",
                "Đã quét lại trạng thái phần cứng",
                "已刷新硬件诊断信息"
            ))
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    func testKeyboardLEDs(bitmask: UInt8) async {
        do {
            try await bridge.setLEDs(bitmask: bitmask)
            flashStatus(tr(
                "Sent LED report to Block 98",
                "Đã gửi tín hiệu LED tới Block 98",
                "已向 Block 98 发送 LED 信号"
            ))
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    func triggerMacroPreview(_ macro: MacroDefinitionDTO) async {
        await triggerActionPreview(.macro(macro_id: macro.id, label: macro.name))
    }

    func triggerActionPreview(_ action: KeyActionDTO) async {
        do {
            try await bridge.triggerAction(action)
            flashStatus(tr(
                "Triggered \(action.shortSummary)",
                "Đang chạy thử \(action.shortSummary)",
                "正在试运行 \(action.shortSummary)"
            ))
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    func requestInputMonitoring() {
        _ = Block98Bridge.requestInputMonitoring()
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent") {
            NSWorkspace.shared.open(url)
        }
        Task {
            try? await Task.sleep(for: .seconds(1))
            await bridge.restartHidMonitor()
            permissions = Block98Bridge.checkPermissions()
        }
    }

    func requestAccessibility() {
        _ = Block98Bridge.requestAccessibility()
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility") {
            NSWorkspace.shared.open(url)
        }
    }

    func exportConfigJSON() -> String? {
        guard let cfg = draftConfig else { return nil }
        let enc = JSONEncoder()
        enc.outputFormatting = [.prettyPrinted, .sortedKeys]
        guard let data = try? enc.encode(cfg) else { return nil }
        return String(data: data, encoding: .utf8)
    }

    func importConfigJSON(_ raw: String) async {
        guard let data = raw.data(using: .utf8),
              let decoded = try? JSONDecoder().decode(Block98ConfigDTO.self, from: data) else {
            errorMessage = "JSON cấu hình không hợp lệ."
            return
        }
        draftConfig = decoded
        await applyDraftChanges()
    }

    private func installFrontmostAppObserver() {
        workspaceObserver = NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.didActivateApplicationNotification,
            object: nil,
            queue: .main
        ) { [weak self] note in
            guard let app = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication,
                  let bundleId = app.bundleIdentifier else {
                return
            }
            Task { @MainActor [weak self] in
                guard let self, self.activeDevice != nil else { return }
                if let switchedId = await self.bridge.notifyFrontmostBundle(bundleId) {
                    if var cfg = self.config, cfg.active_profile_id != switchedId {
                        cfg.active_profile_id = switchedId
                        self.config = cfg
                    }
                    if var draft = self.draftConfig, draft.active_profile_id != switchedId, !self.hasPendingChanges {
                        draft.active_profile_id = switchedId
                        self.draftConfig = draft
                    }
                }
            }
        }
    }

    /// Continuous 1.5s hot-reload monitor learned from ZaopinMac: automatically switches between
    /// Bluetooth LE, Wired USB, and 2.4 GHz without requiring manual reloads, and re-applies
    /// saved profiles when the keyboard reconnects.
    private func startHotReloadLoop() {
        hotReloadTask?.cancel()
        hotReloadTask = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(1500))
                guard !Task.isCancelled, let self else { break }
                let prevPerms = self.permissions
                let nextPerms = Block98Bridge.checkPermissions()
                self.permissions = nextPerms
                if nextPerms.input_monitoring_granted && !prevPerms.input_monitoring_granted {
                    await self.bridge.restartHidMonitor()
                }
                if nextPerms.accessibility_granted && !prevPerms.accessibility_granted,
                   self.activeDevice != nil,
                   let cfg = self.config {
                    _ = try? await self.bridge.applyConfig(cfg)
                }
                if self.isBusy { continue }

                if let found = try? await Block98Bridge.listDevices() {
                    self.rawDevices = found

                    if let current = self.activeDevice {
                        if !found.contains(where: { $0.id == current.id }) {
                            await self.bridge.close()
                            self.activeDevice = nil
                            self.telemetry = nil
                            if let replacement = self.preferredConnection(in: found) {
                                await self.connect(device: replacement)
                            }
                            self.syncSidebarDevices()
                            continue
                        }
                        // Auto-upgrade BLE -> USB Wired immediately when user plugs in USB cable
                        if current.transport == .bluetoothLe,
                           let usb = found.first(where: { $0.transport == .usbWired }) {
                            await self.connect(device: usb)
                            self.syncSidebarDevices()
                            continue
                        }
                    } else if let target = self.preferredConnection(in: found) {
                        await self.connect(device: target)
                        self.syncSidebarDevices()
                        continue
                    }

                    self.syncSidebarDevices()
                }

                if self.activeDevice != nil, !self.isBusy {
                    if let t = try? await self.bridge.pollTelemetry(), t != self.telemetry {
                        self.telemetry = t
                    }
                }
            }
        }

        keyStreamTask?.cancel()
        keyStreamTask = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .milliseconds(60))
                guard let self, self.activeDevice != nil else { continue }
                if let events = try? await self.bridge.drainKeyEvents(afterSeq: self.lastEventSeq),
                   !events.isEmpty {
                    for ev in events {
                        self.lastEventSeq = max(self.lastEventSeq, ev.seq)
                        if ev.pressed {
                            self.pressedUsageIds.insert(ev.usage_id)
                            if ev.chatter_warning {
                                let label = self.physicalKeys.first(where: { $0.usage_id == ev.usage_id })?.label ?? "Key"
                                self.lastChatterKeyLabel = "\(label) (\(ev.interval_ms) ms)"
                            }
                        } else {
                            self.pressedUsageIds.remove(ev.usage_id)
                        }
                    }
                    self.recentKeyEvents = (events + self.recentKeyEvents).prefix(24).map { $0 }
                }
            }
        }
    }

    private func flashStatus(_ text: String) {
        statusClearTask?.cancel()
        statusMessage = text
        statusClearTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(2.8))
            self?.statusMessage = nil
        }
    }
}
