import AppKit
import SwiftUI

final class Block98AppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        false
    }
}

@main
struct Block98StudioApp: App {
    @NSApplicationDelegateAdaptor(Block98AppDelegate.self) private var appDelegate
    @State private var store = Block98Store()
    @Environment(\.openWindow) private var openWindow

    init() {
        NSApplication.shared.setActivationPolicy(.regular)
        NSApplication.shared.activate(ignoringOtherApps: true)
    }

    var body: some Scene {
        Window("Lofree Block 98 Studio", id: "main") {
            StudioContentView(store: store)
                .frame(minWidth: 1040, minHeight: 700)
                .task {
                    await store.start()
                }
        }
        .defaultSize(width: 1180, height: 780)

        MenuBarExtra {
            if let dev = store.activeDevice {
                Text("\(dev.displayTitle) • \(dev.transport.shortBadge)")
                if let pct = store.resolvedBatteryPercent {
                    Text(store.tr("Battery: \(pct)%", "Pin Bluetooth: \(pct)%", "蓝牙电量: \(pct)%"))
                }
                if let profile = store.activeProfile {
                    Text(store.tr("Profile: \(profile.name)", "Hồ sơ: \(profile.name)", "配置: \(profile.name)"))
                    Divider()
                    Button(
                        (profile.fkey_mode == .standardFKeys ? "✓ " : "")
                            + store.tr("Standard F1–F12", "Chế độ F1–F12 chuẩn", "标准 F1–F12")
                    ) {
                        Task { await store.setFKeyModeImmediately(.standardFKeys) }
                    }
                    Button(
                        (profile.fkey_mode == .mediaFirst ? "✓ " : "")
                            + store.tr("Media Keys First", "Chế độ ưu tiên Media", "媒体键优先")
                    ) {
                        Task { await store.setFKeyModeImmediately(.mediaFirst) }
                    }
                    Divider()
                    ForEach(store.draftConfig?.profiles ?? []) { p in
                        Button("\(p.id == profile.id ? "✓ " : "")\(p.name)") {
                            Task { await store.switchProfile(to: p.id) }
                        }
                    }
                }
            } else {
                Text(store.tr("Block 98 not connected", "Chưa kết nối Lofree Block 98", "未连接 Lofree Block 98"))
            }
            Divider()
            Button(store.tr("Open Block 98 Studio", "Mở Block 98 Studio", "打开 Block 98 Studio")) {
                NSApplication.shared.setActivationPolicy(.regular)
                openWindow(id: "main")
                NSApplication.shared.activate(ignoringOtherApps: true)
            }
            Menu(store.tr("Language", "Ngôn ngữ", "语言")) {
                ForEach(AppLanguage.allCases) { lang in
                    Button("\(store.language == lang ? "✓ " : "")\(lang.nativeName)") {
                        store.language = lang
                    }
                }
            }
            Divider()
            Button(store.tr("Quit", "Thoát hẳn Driver", "完全退出")) {
                NSApplication.shared.terminate(nil)
            }
        } label: {
            if let pct = store.resolvedBatteryPercent {
                Label("\(pct)%", systemImage: "keyboard.fill")
            } else if store.activeDevice != nil {
                Image(systemName: "keyboard.fill")
            } else {
                Image(systemName: "keyboard")
            }
        }
    }
}

struct StudioContentView: View {
    @Bindable var store: Block98Store

    var body: some View {
        NavigationSplitView {
            sidebar
        } detail: {
            ZStack(alignment: .bottom) {
                LogiStudioBackdrop(accent: LogiTheme.logiCyan)

                ZStack {
                    detailView
                    if store.isTabTransitionLoading {
                        ProgressView(store.tr("Syncing...", "Đang đồng bộ...", "正在同步..."))
                            .padding(.horizontal, 16)
                            .padding(.vertical, 10)
                            .block98Glass(cornerRadius: 16, isCapsule: true)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)

                if store.hasPendingChanges || store.errorMessage != nil || store.statusMessage != nil {
                    bottomActionBar
                        .padding(.horizontal, 22)
                        .padding(.bottom, 16)
                }
            }
            .toolbar {
                if let profiles = store.draftConfig?.profiles, let active = store.activeProfile {
                    ToolbarItem(placement: .automatic) {
                        Picker(store.tr("Profile", "Hồ sơ", "配置"), selection: Binding(
                            get: { active.id },
                            set: { id in Task { await store.switchProfile(to: id) } }
                        )) {
                            ForEach(profiles) { p in
                                Text(p.name).tag(p.id)
                            }
                        }
                        .frame(maxWidth: 210)
                    }
                }

                ToolbarItem(placement: .automatic) {
                    Menu {
                        ForEach(AppLanguage.allCases) { lang in
                            Button("\(store.language == lang ? "✓ " : "")\(lang.nativeName)") {
                                store.language = lang
                            }
                        }
                    } label: {
                        Label(store.language.nativeName, systemImage: "globe")
                    }
                }

                ToolbarItem(placement: .primaryAction) {
                    Button {
                        Task { await store.refreshDevices(autoConnect: true) }
                    } label: {
                        Label(store.tr("Refresh", "Quét lại", "刷新"), systemImage: "arrow.clockwise")
                    }
                    .disabled(store.isBusy)
                }
            }
        }
    }

    private var sidebar: some View {
        List(selection: Binding<StudioTab?>(
            get: { store.selectedTab },
            set: { t in if let t { store.selectTab(t) } }
        )) {
            Section(store.tr("Device", "Thiết bị", "设备")) {
                if store.devices.isEmpty {
                    Text(store.tr("No Block 98 connected", "Chưa kết nối Block 98", "未连接 Block 98"))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                } else {
                    ForEach(store.devices) { dev in
                        Button {
                            Task { await store.connect(device: dev) }
                        } label: {
                            HStack(spacing: 10) {
                                Image(systemName: dev.transport.isBluetooth ? "dot.radiowaves.left.and.right" : "cable.connector")
                                    .foregroundStyle(store.activeDevice?.id == dev.id ? LogiTheme.logiCyan : .secondary)
                                    .frame(width: 20)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(dev.displayTitle)
                                        .font(.subheadline.weight(store.activeDevice?.id == dev.id ? .semibold : .regular))
                                    Text(dev.transport_label)
                                        .font(.caption2)
                                        .foregroundStyle(.secondary)
                                }
                                Spacer()
                                if store.activeDevice?.id == dev.id {
                                    Circle()
                                        .fill(LogiTheme.emerald)
                                        .frame(width: 7, height: 7)
                                }
                            }
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

            Section(store.tr("Controls", "Điều chỉnh", "设置")) {
                ForEach(StudioTab.allCases) { tab in
                    Label(L10n.tabTitle(tab, store.language), systemImage: tab.icon)
                        .tag(tab)
                }
            }
        }
        .listStyle(.sidebar)
        .navigationSplitViewColumnWidth(min: 220, ideal: 245)
    }

    @ViewBuilder
    private var detailView: some View {
        switch store.selectedTab {
        case .keys: KeysWorkspaceView(store: store)
        case .smartActions: SmartActionsView(store: store)
        case .fnAndLights: FnBacklightView(store: store)
        case .profiles: ProfilesView(store: store)
        case .diagnostics: DiagnosticsView(store: store)
        }
    }

    private var bottomActionBar: some View {
        HStack(spacing: 12) {
            if let err = store.errorMessage {
                LogiPillBadge(err, systemImage: "exclamationmark.triangle.fill", color: LogiTheme.rose)
            } else if store.hasPendingChanges {
                LogiPillBadge(
                    store.tr("Unsaved changes", "Có thay đổi chưa áp dụng vào Driver", "有未应用的更改"),
                    systemImage: "pencil.circle.fill",
                    color: LogiTheme.amber
                )
            } else if let msg = store.statusMessage {
                LogiPillBadge(msg, systemImage: "checkmark.circle.fill", color: LogiTheme.emerald)
            }

            Spacer()

            if store.hasPendingChanges {
                LogiSecondaryButton(store.tr("Revert", "Hoàn tác", "撤销")) {
                    store.revertDraftChanges()
                }
                .disabled(store.isBusy)

                LogiPrimaryButton(
                    store.tr("Apply to Driver", "Áp dụng vào Driver", "应用到驱动"),
                    systemImage: "checkmark.circle.fill"
                ) {
                    Task { await store.applyDraftChanges() }
                }
                .disabled(store.isBusy)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .block98Glass(cornerRadius: 24, isCapsule: true)
    }
}
