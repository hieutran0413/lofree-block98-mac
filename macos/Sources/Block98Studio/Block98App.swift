import AppKit
import Darwin
import SwiftUI

private let block98ShowWindowNotification = Notification.Name("com.lofree.block98studio.showWindow")

@main
enum Block98StudioEntry {
    @MainActor
    static func main() {
        let app = NSApplication.shared
        let delegate = Block98AppDelegate()
        app.delegate = delegate
        withExtendedLifetime(delegate) {
            app.run()
        }
    }
}

@MainActor
final class Block98AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    let store = Block98Store()
    private var mainWindow: NSWindow?
    private var lockFd: Int32 = -1
    private var forceQuitDriver = false
    private var isSystemPoweringOff = false
    private var isTerminating = false
    private var powerOffObserver: NSObjectProtocol?
    private var showWindowObserver: NSObjectProtocol?

    func applicationWillFinishLaunching(_ notification: Notification) {
        if !acquireSingleInstanceLock() {
            DistributedNotificationCenter.default().postNotificationName(
                block98ShowWindowNotification,
                object: nil,
                userInfo: nil,
                deliverImmediately: true
            )
            Darwin.exit(0)
        }

        NSApplication.shared.setActivationPolicy(.regular)
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        installStandardMenus()

        powerOffObserver = NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.willPowerOffNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.isSystemPoweringOff = true
            }
        }

        showWindowObserver = DistributedNotificationCenter.default().addObserver(
            forName: block98ShowWindowNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.showMainWindow()
            }
        }

        Task { @MainActor [weak self] in
            await self?.store.start()
        }

        showMainWindow()
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        showMainWindow()
        return true
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        if isSystemPoweringOff || isSystemQuitAppleEvent() {
            return .terminateNow
        }
        if isTerminating {
            return .terminateLater
        }
        isTerminating = true

        let quitAll = forceQuitDriver
        let needsCommit = !quitAll && store.hasPendingChanges
        let keepBg = !quitAll && store.keepDriverInBackground
        let runAtLogin = store.launchAtLoginEnabled

        Task { @MainActor [weak self] in
            guard let self else {
                NSApplication.shared.reply(toApplicationShouldTerminate: true)
                return
            }
            if needsCommit {
                await self.store.applyDraftChanges()
            }
            await withCheckedContinuation { (cont: CheckedContinuation<Void, Never>) in
                DispatchQueue.global(qos: .userInitiated).async {
                    if quitAll || !keepBg {
                        if quitAll {
                            Block98LaunchAgentManager.sync(runAtLogin: runAtLogin, runNow: false)
                        }
                        Block98LaunchAgentManager.stopDriverNow()
                    } else {
                        Block98LaunchAgentManager.sync(runAtLogin: runAtLogin, runNow: true)
                        _ = Block98Bridge.notifyDriverReload()
                    }
                    cont.resume()
                }
            }
            NSApplication.shared.reply(toApplicationShouldTerminate: true)
        }
        return .terminateLater
    }

    func showMainWindow() {
        NSApplication.shared.setActivationPolicy(.regular)
        installStandardMenus()
        if mainWindow == nil {
            let rootView = StudioContentView(store: store)
                .frame(minWidth: 1040, minHeight: 700)
            let hosting = NSHostingController(rootView: rootView)
            let win = NSWindow(
                contentRect: NSRect(x: 0, y: 0, width: 1180, height: 780),
                styleMask: [.titled, .closable, .miniaturizable, .resizable],
                backing: .buffered,
                defer: false
            )
            win.title = "Lofree Block 98 Studio"
            win.contentViewController = hosting
            win.isReleasedWhenClosed = false
            win.delegate = self
            win.center()
            mainWindow = win
        }
        mainWindow?.makeKeyAndOrderFront(nil)
        NSApplication.shared.activate(ignoringOtherApps: true)
        DispatchQueue.main.async { [weak self] in
            self?.installStandardMenus()
            self?.mainWindow?.makeKeyAndOrderFront(nil)
            NSApplication.shared.activate(ignoringOtherApps: true)
        }
    }

    @objc func handleCloseStudioOnly() {
        NSApplication.shared.terminate(nil)
    }

    @objc func forceTerminateDriver() {
        forceQuitDriver = true
        NSApplication.shared.terminate(nil)
    }

    private func acquireSingleInstanceLock() -> Bool {
        if lockFd >= 0 { return true }
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first!
            .appendingPathComponent("LofreeBlock98Studio", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let lockURL = dir.appendingPathComponent("instance.lock")
        let fd = open(lockURL.path, O_CREAT | O_RDWR, 0o644)
        guard fd >= 0 else { return true }
        if flock(fd, LOCK_EX | LOCK_NB) == 0 {
            lockFd = fd
            return true
        }
        close(fd)
        return false
    }

    private func isSystemQuitAppleEvent() -> Bool {
        guard let ae = NSAppleEventManager.shared().currentAppleEvent,
              let desc = ae.attributeDescriptor(forKeyword: AEKeyword(kAEQuitReason)) else {
            return false
        }
        let reason = desc.typeCodeValue
        let systemReasons: [OSType] = [
            OSType(kAELogOut),
            OSType(kAEReallyLogOut),
            OSType(kAEShowRestartDialog),
            OSType(kAEShowShutdownDialog)
        ]
        return systemReasons.contains(reason)
    }

    private func installStandardMenus() {
        let mainMenu = NSMenu()

        // 1. App Menu
        let appMenuItem = NSMenuItem()
        let appMenu = NSMenu()
        appMenu.addItem(withTitle: "Mở Lofree Block 98 Studio", action: #selector(handleOpenStudio), keyEquivalent: ",")
            .target = self
        appMenu.addItem(.separator())
        let hideItem = NSMenuItem(
            title: "Đóng Studio (Giữ Block98Driver chạy nền)",
            action: #selector(handleCloseStudioOnly),
            keyEquivalent: "q"
        )
        hideItem.target = self
        appMenu.addItem(hideItem)

        let fullQuitItem = NSMenuItem(
            title: "Thoát hẳn cả Driver nền",
            action: #selector(forceTerminateDriver),
            keyEquivalent: "q"
        )
        fullQuitItem.keyEquivalentModifierMask = [.command, .option]
        fullQuitItem.target = self
        appMenu.addItem(fullQuitItem)
        appMenuItem.submenu = appMenu
        mainMenu.addItem(appMenuItem)

        // 2. Edit Menu (enables Cmd+C/V/X/A/Z inside TextFields)
        let editMenuItem = NSMenuItem()
        let editMenu = NSMenu(title: "Edit")
        editMenu.addItem(withTitle: "Cut", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        editMenu.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        editMenu.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        editMenu.addItem(withTitle: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        editMenuItem.submenu = editMenu
        mainMenu.addItem(editMenuItem)

        // 3. Window Menu (Cmd+W closes window to Menu Bar)
        let windowMenuItem = NSMenuItem()
        let windowMenu = NSMenu(title: "Window")
        windowMenu.addItem(withTitle: "Close Window", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        windowMenu.addItem(withTitle: "Minimize", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        windowMenuItem.submenu = windowMenu
        mainMenu.addItem(windowMenuItem)

        NSApplication.shared.mainMenu = mainMenu
    }

    @objc private func handleOpenStudio() {
        showMainWindow()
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
