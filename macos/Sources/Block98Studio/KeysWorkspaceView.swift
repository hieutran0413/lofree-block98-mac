import SwiftUI

struct KeysWorkspaceView: View {
    @Bindable var store: Block98Store

    @State private var actionCategory: ActionCategory = .standard
    @State private var searchQuery: String = ""
    @State private var comboMods: Set<String> = ["cmd"]
    @State private var comboKeyUsage: UInt32 = 0x21 // "4"
    @State private var comboKeyLabel: String = "4"
    @State private var snippetText: String = ""
    @State private var launchTarget: String = "Terminal"

    enum ActionCategory: String, CaseIterable, Identifiable {
        case standard = "Phím chuẩn"
        case combo = "Tổ hợp phím"
        case macro = "Smart Action"
        case snippet = "Chèn văn bản"
        case launch = "Mở App / URL"
        case disable = "Khóa phím"
        var id: String { rawValue }
    }

    var body: some View {
        ScrollView {
            VStack(spacing: 18) {
                headerStrip

                if let device = store.activeDevice {
                    KeyboardHardwareCanvas(
                        keys: store.physicalKeys,
                        bindings: store.activeProfile?.key_bindings ?? [:],
                        selectedKeyId: store.selectedKeyId,
                        pressedUsageIds: store.pressedUsageIds,
                        transport: device.transport,
                        batteryPercent: store.resolvedBatteryPercent,
                        capsLockOn: store.telemetry?.caps_lock_on ?? false,
                        fkeyMode: store.activeProfile?.fkey_mode ?? .mediaFirst,
                        profileName: store.activeProfile?.name ?? "Mặc định",
                        onSelectKey: { key in
                            store.selectedKeyId = key.id
                            preloadInspector(for: key)
                        },
                        onTapVolumeKnob: {
                            store.selectedTab = .fnAndLights
                        },
                        onTapModeKnob: {
                            store.selectedTab = .diagnostics
                        }
                    )

                    HStack(alignment: .top, spacing: 18) {
                        keyInspectorCard
                            .frame(maxWidth: .infinity)

                        liveTesterAndPresetsCard
                            .frame(width: 340)
                    }
                } else {
                    disconnectedHero
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 18)
        }
        .block98SoftScrollEdge()
        .navigationTitle(L10n.tabTitle(.keys, store.language))
        .onChange(of: store.selectedKeyId) { _, _ in
            if let spec = store.selectedKeySpec {
                preloadInspector(for: spec)
            }
        }
    }

    private var headerStrip: some View {
        HStack(spacing: 14) {
            VStack(alignment: .leading, spacing: 3) {
                Text("Lofree Block 98 Studio")
                    .font(.system(size: 24, weight: .bold))
                Text("Nhấp vào từng phím trên bàn phím để tùy chỉnh chức năng, tổ hợp phím hoặc Smart Action.")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }

            Spacer()

            if let dev = store.activeDevice {
                HStack(spacing: 8) {
                    LogiPillBadge(
                        dev.transport_label,
                        systemImage: dev.transport.isBluetooth ? "dot.radiowaves.left.and.right" : "cable.connector",
                        color: LogiTheme.logiCyan
                    )

                    if let pct = store.resolvedBatteryPercent {
                        LogiPillBadge(
                            "\(pct)%",
                            systemImage: pct > 20 ? "battery.75percent" : "battery.25percent",
                            color: pct > 20 ? LogiTheme.emerald : LogiTheme.rose
                        )
                    }

                    LogiPillBadge(
                        dev.firmwareVersionText,
                        systemImage: "cpu",
                        color: .secondary
                    )
                }
            }
        }
    }

    private var disconnectedHero: some View {
        LogiCard {
            VStack(spacing: 14) {
                Image(systemName: "keyboard.badge.ellipsis")
                    .font(.system(size: 46))
                    .foregroundStyle(LogiTheme.logiCyan)
                Text("Chưa tìm thấy bàn phím Lofree Block 98")
                    .font(.title3.weight(.semibold))
                Text("Hãy kết nối Block98@Lofree qua Bluetooth, cáp USB-C hoặc đầu thu 2.4 GHz rồi bấm Quét lại.")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 440)
                LogiPrimaryButton("Quét lại thiết bị", systemImage: "arrow.clockwise") {
                    Task { await store.refreshDevices(autoConnect: true) }
                }
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 42)
        }
    }

    private var keyInspectorCard: some View {
        LogiCard(
            title: selectedKeyTitle,
            subtitle: selectedKeySubtitle
        ) {
            if let key = store.selectedKeySpec {
                if key.is_fn_physical {
                    HStack(spacing: 12) {
                        Image(systemName: "info.circle.fill")
                            .foregroundStyle(LogiTheme.logiCyan)
                        Text("Phím Fn do vi điều khiển của bàn phím xử lý nội bộ để kích hoạt lớp Fn (BT 1/2/3, 2.4G, LED). Bạn có thể chuyển nhanh chế độ F1–F12 ở thẻ Fn & Đèn nền.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                    .padding(.vertical, 8)
                } else {
                    VStack(alignment: .leading, spacing: 14) {
                        HStack {
                            Picker("Loại tác vụ", selection: $actionCategory) {
                                ForEach(ActionCategory.allCases) { cat in
                                    Text(cat.rawValue).tag(cat)
                                }
                            }
                            .labelsHidden()
                            .pickerStyle(.segmented)

                            if currentBinding(for: key).requiresAccessibility {
                                Button("Chạy thử") {
                                    let binding = currentBinding(for: key)
                                    Task { await store.triggerActionPreview(binding) }
                                }
                                .buttonStyle(.borderless)
                                .foregroundStyle(LogiTheme.logiCyan)
                                .font(.caption.weight(.semibold))
                            }

                            if currentBinding(for: key).isCustomized {
                                Button("Khôi phục phím này") {
                                    store.setKeyAction(keyId: key.id, action: .default)
                                }
                                .buttonStyle(.borderless)
                                .foregroundStyle(LogiTheme.amber)
                                .font(.caption.weight(.semibold))
                            }
                        }

                        let needsDriverEngine = actionCategory == .combo
                            || actionCategory == .macro
                            || actionCategory == .snippet
                            || actionCategory == .launch
                            || currentBinding(for: key).requiresAccessibility
                            || (store.activeProfile?.key_bindings.values.contains(where: \.requiresAccessibility) ?? false)

                        if needsDriverEngine && !store.permissions.accessibility_granted {
                            permissionCallout(
                                text: "Cần quyền Trợ năng (Accessibility) để thực thi App Exposé, tổ hợp phím & Smart Action từ Block 98.",
                                buttonTitle: "Mở Trợ năng",
                                action: { store.requestAccessibility() }
                            )
                        }
                        if needsDriverEngine && !store.permissions.input_monitoring_granted {
                            permissionCallout(
                                text: "Cần quyền Giám sát đầu vào (Input Monitoring) để nhận diện phím bấm phát ra từ Lofree Block 98.",
                                buttonTitle: "Mở Cài đặt",
                                action: { store.requestInputMonitoring() }
                            )
                        }
                        if (actionCategory == .combo || actionCategory == .macro || actionCategory == .snippet || actionCategory == .launch),
                           store.draftConfig?.smart_actions_enabled == false {
                            permissionCallout(
                                text: "Smart Actions Engine đang tắt nên tổ hợp phím / Macro / Văn bản / Mở App sẽ chưa chạy.",
                                buttonTitle: "Bật ngay",
                                action: {
                                    store.draftConfig?.smart_actions_enabled = true
                                }
                            )
                        }

                        inspectorBody(for: key)
                    }
                }
            } else {
                Text("Chọn một phím bất kỳ ở sơ đồ phía trên.")
                    .foregroundStyle(.secondary)
            }
        }
    }

    private func normalizedSearchText(_ s: String) -> String {
        s.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: .current)
            .replacingOccurrences(of: "đ", with: "d")
            .trimmingCharacters(in: .whitespacesAndNewlines)
    }

    @ViewBuilder
    private func inspectorBody(for key: PhysicalKeySpecDTO) -> some View {
        switch actionCategory {
        case .standard:
            VStack(alignment: .leading, spacing: 10) {
                TextField("Tìm phím đích (VD: App Expose, Mission Control, Show Desktop, Esc...)", text: $searchQuery)
                    .textFieldStyle(.roundedBorder)

                let query = normalizedSearchText(searchQuery)
                let filtered = store.standardCatalog.filter { opt in
                    guard !query.isEmpty else { return true }
                    let haystack = normalizedSearchText(
                        "\(opt.label) \(opt.category) \(opt.keywords ?? "")"
                    )
                    return haystack.contains(query)
                }

                ScrollView {
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 132), spacing: 8)], spacing: 8) {
                        ForEach(filtered) { opt in
                            let isCurrent: Bool = {
                                switch currentBinding(for: key) {
                                case .standardKey(let up, let uid, _):
                                    return opt.system_action == nil && up == opt.usage_page && uid == opt.usage_id
                                case .systemAction(let sys, _):
                                    return opt.system_action == sys
                                default:
                                    return false
                                }
                            }()
                            Button {
                                if let sys = opt.system_action {
                                    store.setKeyAction(
                                        keyId: key.id,
                                        action: .systemAction(system_action: sys, label: opt.label)
                                    )
                                } else {
                                    store.setKeyAction(
                                        keyId: key.id,
                                        action: .standardKey(usage_page: opt.usage_page, usage_id: opt.usage_id, label: opt.label)
                                    )
                                }
                            } label: {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(opt.label)
                                        .font(.caption.weight(.semibold))
                                        .lineLimit(1)
                                    Text(opt.category)
                                        .font(.system(size: 9))
                                        .foregroundStyle(.secondary)
                                        .lineLimit(1)
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 7)
                                .background(
                                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                                        .fill(isCurrent ? LogiTheme.logiCyan.opacity(0.22) : Color.primary.opacity(0.05))
                                )
                                .overlay(
                                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                                        .strokeBorder(isCurrent ? LogiTheme.logiCyan : Color.clear, lineWidth: 1.5)
                                )
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                .frame(height: 170)
            }

        case .combo:
            VStack(alignment: .leading, spacing: 12) {
                Text("Chọn phím bổ trợ kết hợp:")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)

                HStack(spacing: 8) {
                    ForEach([("cmd", "⌘ Cmd"), ("ctrl", "⌃ Ctrl"), ("opt", "⌥ Opt"), ("shift", "⇧ Shift")], id: \.0) { token, label in
                        let on = comboMods.contains(token)
                        Button {
                            if on { comboMods.remove(token) } else { comboMods.insert(token) }
                        } label: {
                            Text(label)
                                .font(.caption.weight(.semibold))
                                .padding(.horizontal, 10)
                                .padding(.vertical, 6)
                                .background(on ? LogiTheme.logiCyan.opacity(0.24) : Color.primary.opacity(0.06), in: .capsule)
                                .overlay(Capsule().strokeBorder(on ? LogiTheme.logiCyan : Color.clear, lineWidth: 1.2))
                        }
                        .buttonStyle(.plain)
                    }
                }

                HStack(spacing: 10) {
                    Picker("Phím chính", selection: $comboKeyUsage) {
                        ForEach(store.standardCatalog.filter { $0.usage_page == 0x07 && $0.mac_keycode != nil }) { item in
                            Text(item.label).tag(item.usage_id)
                        }
                    }
                    .frame(maxWidth: 220)
                    .onChange(of: comboKeyUsage) { _, newVal in
                        comboKeyLabel = store.standardCatalog.first(where: { $0.usage_id == newVal })?.label ?? "Key"
                    }

                    LogiPrimaryButton("Gán tổ hợp", systemImage: "checkmark") {
                        let orderedMods = ["ctrl", "opt", "shift", "cmd"].filter { comboMods.contains($0) }
                        let prefix = orderedMods.map { m in
                            switch m {
                            case "cmd": return "⌘"
                            case "ctrl": return "⌃"
                            case "opt": return "⌥"
                            default: return "⇧"
                            }
                        }.joined()
                        let lbl = prefix.isEmpty ? comboKeyLabel : "\(prefix)\(comboKeyLabel)"
                        store.setKeyAction(
                            keyId: key.id,
                            action: .shortcutCombo(modifiers: orderedMods, key_usage: comboKeyUsage, label: lbl)
                        )
                    }
                }
            }

        case .macro:
            VStack(alignment: .leading, spacing: 10) {
                let macros = store.draftConfig?.macros ?? []
                if macros.isEmpty {
                    Text("Chưa có Smart Action / Macro nào. Chuyển sang tab Smart Actions để tạo.")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                } else {
                    ForEach(macros) { macro in
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(macro.name)
                                    .font(.subheadline.weight(.semibold))
                                Text("\(macro.steps.count) bước")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer()
                            Button("Gán vào \(key.label)") {
                                store.setKeyAction(keyId: key.id, action: .macro(macro_id: macro.id, label: macro.name))
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(LogiTheme.logiCyan)
                        }
                        .padding(10)
                        .background(Color.primary.opacity(0.04), in: RoundedRectangle(cornerRadius: 10))
                    }
                }
            }

        case .snippet:
            VStack(alignment: .leading, spacing: 10) {
                TextField("Nội dung văn bản chèn nhanh khi bấm phím \(key.label)", text: $snippetText, axis: .vertical)
                    .textFieldStyle(.roundedBorder)
                    .lineLimit(2...4)
                LogiPrimaryButton("Gán đoạn văn bản", systemImage: "text.badge.plus") {
                    let trimmed = snippetText.trimmingCharacters(in: .whitespacesAndNewlines)
                    guard !trimmed.isEmpty else { return }
                    let short = String(trimmed.prefix(14))
                    store.setKeyAction(keyId: key.id, action: .textSnippet(text: trimmed, label: short))
                }
            }

        case .launch:
            VStack(alignment: .leading, spacing: 10) {
                TextField("Tên ứng dụng (VD: Terminal, Safari, Figma) hoặc URL (https://...)", text: $launchTarget)
                    .textFieldStyle(.roundedBorder)
                HStack(spacing: 8) {
                    ForEach(["Terminal", "Safari", "Finder", "Notes"], id: \.self) { quickApp in
                        Button(quickApp) { launchTarget = quickApp }
                            .buttonStyle(.bordered)
                            .controlSize(.small)
                    }
                }
                LogiPrimaryButton("Gán mở nhanh", systemImage: "arrow.up.forward.app") {
                    let trimmed = launchTarget.trimmingCharacters(in: .whitespacesAndNewlines)
                    guard !trimmed.isEmpty else { return }
                    store.setKeyAction(keyId: key.id, action: .launchApp(target: trimmed, label: trimmed))
                }
            }

        case .disable:
            VStack(alignment: .leading, spacing: 10) {
                Text("Vô hiệu hóa hoàn toàn phím \(key.label) trên Block 98 ở mức HID kernel (không ảnh hưởng bàn phím MacBook).")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                LogiPrimaryButton("Khóa phím \(key.label)", systemImage: "nosign") {
                    store.setKeyAction(keyId: key.id, action: .disabled)
                }
            }
        }
    }

    private var liveTesterAndPresetsCard: some View {
        VStack(spacing: 14) {
            LogiCard(title: "Thiết lập nhanh (Logi Quick)", subtitle: "Áp dụng riêng cho Block 98") {
                VStack(alignment: .leading, spacing: 12) {
                    if let profile = store.activeProfile {
                        Toggle("Hàng F1–F12 chuẩn (thay vì Media)", isOn: Binding(
                            get: { profile.fkey_mode == .standardFKeys },
                            set: { std in
                                Task { await store.setFKeyModeImmediately(std ? .standardFKeys : .mediaFirst) }
                            }
                        ))
                        .toggleStyle(.switch)

                        Toggle("Đảo Alt/Win ↔ Option/Command", isOn: Binding(
                            get: { profile.swap_win_mac_modifiers },
                            set: { val in store.updateActiveProfile { $0.swap_win_mac_modifiers = val } }
                        ))
                        .toggleStyle(.switch)
                    }

                    Divider()

                    HStack(spacing: 8) {
                        Button("Caps → Esc") {
                            store.setKeyAction(
                                keyId: "caps",
                                action: .standardKey(usage_page: 0x07, usage_id: 0x29, label: "Esc")
                            )
                        }
                        .buttonStyle(.bordered)
                        .controlSize(.small)

                        Button("Xóa hết remap") {
                            store.updateActiveProfile {
                                $0.key_bindings.removeAll()
                                $0.swap_win_mac_modifiers = false
                            }
                        }
                        .buttonStyle(.bordered)
                        .controlSize(.small)
                    }
                }
            }

            LogiCard(title: "Kiểm tra phím trực tiếp", subtitle: "Tín hiệu thực từ Block 98") {
                VStack(alignment: .leading, spacing: 8) {
                    if !store.permissions.input_monitoring_granted {
                        permissionCallout(
                            text: "Cấp Input Monitoring để phím sáng theo thời gian thực khi gõ.",
                            buttonTitle: "Cấp quyền",
                            action: { store.requestInputMonitoring() }
                        )
                    } else if store.recentKeyEvents.isEmpty {
                        Text("Hãy gõ thử vài phím trên Lofree Block 98 để kiểm tra độ trễ và switch chatter.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    } else {
                        if let chatter = store.lastChatterKeyLabel {
                            LogiPillBadge("Cảnh báo dội phím: \(chatter)", systemImage: "exclamationmark.triangle", color: LogiTheme.amber)
                        }
                        ForEach(store.recentKeyEvents.prefix(5)) { ev in
                            let name = store.physicalKeys.first(where: { $0.usage_id == ev.usage_id })?.label
                                ?? String(format: "0x%02X", ev.usage_id)
                            HStack {
                                Text(name)
                                    .font(.caption.weight(.semibold))
                                Text(ev.pressed ? "Nhấn" : "Nhả")
                                    .font(.caption2)
                                    .foregroundStyle(ev.pressed ? LogiTheme.logiCyan : .secondary)
                                Spacer()
                                if ev.interval_ms > 0 && ev.pressed {
                                    Text("\(ev.interval_ms) ms")
                                        .font(.caption2.monospacedDigit())
                                        .foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    private func currentBinding(for key: PhysicalKeySpecDTO) -> KeyActionDTO {
        store.activeProfile?.key_bindings[key.id] ?? .default
    }

    private var selectedKeyTitle: String {
        guard let k = store.selectedKeySpec else { return "Chưa chọn phím" }
        let cur = currentBinding(for: k)
        return "Phím \(k.label) • \(cur.shortSummary)"
    }

    private var selectedKeySubtitle: String {
        guard let k = store.selectedKeySpec else { return "" }
        return String(format: "HID UsagePage 0x%02X · Usage 0x%02X", k.usage_page, k.usage_id)
    }

    private func preloadInspector(for key: PhysicalKeySpecDTO) {
        let act = currentBinding(for: key)
        switch act {
        case .default, .standardKey, .systemAction: actionCategory = .standard
        case .shortcutCombo(let mods, let usage, let lbl):
            actionCategory = .combo
            comboMods = Set(mods)
            comboKeyUsage = usage
            comboKeyLabel = lbl
        case .macro: actionCategory = .macro
        case .textSnippet(let t, _):
            actionCategory = .snippet
            snippetText = t
        case .launchApp(let t, _):
            actionCategory = .launch
            launchTarget = t
        case .disabled: actionCategory = .disable
        }
    }

    private func permissionCallout(text: String, buttonTitle: String, action: @escaping () -> Void) -> some View {
        HStack(spacing: 10) {
            Image(systemName: "lock.shield.fill")
                .foregroundStyle(LogiTheme.amber)
            Text(text)
                .font(.caption)
                .foregroundStyle(.secondary)
            Spacer()
            Button(buttonTitle, action: action)
                .buttonStyle(.borderedProminent)
                .tint(LogiTheme.amber)
                .controlSize(.small)
        }
        .padding(10)
        .background(LogiTheme.amber.opacity(0.12), in: RoundedRectangle(cornerRadius: 10))
    }
}
