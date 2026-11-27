import SwiftUI

struct DiagnosticsView: View {
    @Bindable var store: Block98Store
    @State private var showTechDetails = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                HStack {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(store.tr("Connection & System", "Kết nối & Thông tin", "连接与设备信息"))
                            .font(.system(size: 24, weight: .bold))
                        Text(store.tr(
                            "Live connection status, permissions, and background persistence on macOS.",
                            "Trạng thái kết nối trực tiếp, quyền hệ thống và tùy chọn chạy nền trên macOS.",
                            "实时连接状态、系统权限与 macOS 后台保活设置。"
                        ))
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                    }
                    Spacer()
                    LogiPrimaryButton(
                        store.tr("Refresh", "Làm mới", "刷新"),
                        systemImage: "arrow.clockwise"
                    ) {
                        Task { await store.runProbeNow() }
                    }
                }

                // Device Overview Summary Card (Logitech minimal style)
                LogiCard(title: store.tr("Lofree Block 98 Status", "Trạng thái Lofree Block 98", "Lofree Block 98 状态")) {
                    VStack(spacing: 12) {
                        if let dev = store.activeDevice {
                            LabeledContent(store.tr("Connection", "Chế độ kết nối", "连接方式")) {
                                LogiPillBadge(
                                    dev.transport_label,
                                    systemImage: dev.transport.isBluetooth ? "dot.radiowaves.left.and.right" : "cable.connector",
                                    color: LogiTheme.logiCyan
                                )
                            }
                            Divider()
                            LabeledContent(store.tr("Firmware", "Phiên bản Firmware", "固件版本")) {
                                Text("\(dev.firmwareVersionText) · \(dev.manufacturer)")
                                    .font(.subheadline.monospacedDigit())
                            }
                            if dev.transport.isBluetooth {
                                Divider()
                                LabeledContent(store.tr("Bluetooth Battery", "Pin Bluetooth (GATT)", "蓝牙电量")) {
                                    Text(store.bleTelemetry.batteryPercent.map { "\($0)%" }
                                         ?? store.tr("Not broadcast by keyboard", "Bàn phím không phát dịch vụ pin", "键盘未广播电量服务"))
                                        .font(.subheadline)
                                        .foregroundStyle(store.bleTelemetry.batteryPercent != nil ? .primary : .secondary)
                                }
                            }
                        } else {
                            Text(store.tr("Keyboard not connected.", "Chưa phát hiện Lofree Block 98.", "未检测到键盘。"))
                                .foregroundStyle(.secondary)
                        }
                    }
                }

                // Persistence & Login Item (lightweight Block98Driver daemon)
                LogiCard(
                    title: store.tr("Lightweight Background Driver", "Driver chạy nền siêu nhẹ", "轻量后台驱动"),
                    subtitle: store.tr(
                        "Block 98 stock firmware locks onboard flash; quitting the Studio GUI frees ~75 MB RAM while headless Block98Driver (~3 MB) preserves App Exposé, remaps, and sleep recovery.",
                        "Firmware gốc Block 98 khóa ghi flash trên phím. Khi bấm ⌘Q hoặc đóng cửa sổ, giao diện Studio sẽ thoát hoàn toàn (~0 MB), chỉ giữ Block98Driver chạy nền siêu nhẹ để duy trì App Exposé, remap và tự khôi phục sau khi ngủ dậy.",
                        "Block 98 原厂固件锁定了板载写入。按下 ⌘Q 或关闭界面会完全释放 Studio 内存，仅保留轻量级 Block98Driver 后台维持 App Exposé、改键与休眠唤醒恢复。"
                    )
                ) {
                    VStack(alignment: .leading, spacing: 12) {
                        Toggle(isOn: Binding(
                            get: { store.keepDriverInBackground },
                            set: { val in store.keepDriverInBackground = val }
                        )) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(store.tr("Keep lightweight driver running after ⌘Q / close", "Giữ Block98Driver chạy nền khi đóng Studio / bấm ⌘Q", "关闭窗口或 ⌘Q 时保持轻量后台驱动"))
                                    .font(.subheadline.weight(.semibold))
                                Text(store.tr(
                                    "Pressing ⌘Q exits the Studio UI completely to free GUI memory while keeping App Exposé and key remaps active. Use ⌥⌘Q to stop both UI and background driver.",
                                    "Bấm ⌘Q hoặc đóng cửa sổ sẽ thoát hẳn giao diện Studio để giải phóng RAM, còn App Exposé và các phím remap vẫn chạy bình thường. Dùng ⌥⌘Q nếu muốn tắt cả driver nền.",
                                    "按下 ⌘Q 会彻底退出界面释放内存，同时保持 App Exposé 和改键有效；使用 ⌥⌘Q 可同时停止后台驱动。"
                                ))
                                .font(.caption)
                                .foregroundStyle(.secondary)
                            }
                        }
                        .toggleStyle(.switch)

                        Divider()

                        Toggle(isOn: Binding(
                            get: { store.launchAtLoginEnabled },
                            set: { val in store.toggleLaunchAtLogin(val) }
                        )) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(store.tr("Start background driver at macOS login", "Tự chạy Block98Driver cùng macOS", "开机自启轻量后台驱动"))
                                    .font(.subheadline.weight(.semibold))
                                Text(store.tr(
                                    "Starts headless Block98Driver silently at login via LaunchAgent without opening any window.",
                                    "Tự chạy nền âm thầm qua LaunchAgent khi đăng nhập macOS (không bật cửa sổ Studio) và tự khôi phục nếu tiến trình bị ngắt.",
                                    "登录时通过 LaunchAgent 静默启动后台驱动，不弹出窗口，并在异常退出时自动拉起。"
                                ))
                                .font(.caption)
                                .foregroundStyle(.secondary)
                            }
                        }
                        .toggleStyle(.switch)

                        Divider()

                        HStack(spacing: 12) {
                            if let pid = store.backgroundDriverPID {
                                Label(
                                    store.tr(
                                        "Block98Driver active (PID \(pid))",
                                        "Block98Driver đang chạy nền (PID \(pid))",
                                        "Block98Driver 后台运行中 (PID \(pid))"
                                    ),
                                    systemImage: "memorychip.fill"
                                )
                                .font(.caption.weight(.medium))
                                .foregroundStyle(LogiTheme.emerald)

                                Spacer()

                                Button(store.tr("Stop Driver", "Tắt Driver nền", "停止后台驱动")) {
                                    store.stopBackgroundDriverFromUI()
                                }
                                .buttonStyle(.bordered)
                                .controlSize(.small)
                            } else {
                                Label(
                                    store.tr(
                                        "Background driver stopped (active only while Studio is open)",
                                        "Driver nền đang tắt (chỉ chạy khi mở Studio)",
                                        "后台驱动已停止（仅在打开 Studio 时运行）"
                                    ),
                                    systemImage: "memorychip"
                                )
                                .font(.caption.weight(.medium))
                                .foregroundStyle(.secondary)
                            }
                        }

                        if let telem = store.telemetry {
                            Divider()
                            HStack(spacing: 14) {
                                Label(
                                    telem.engine_tap_running
                                        ? store.tr("Event Tap: Active", "Bộ gán App Exposé / Smart Actions: Đang bật", "事件拦截引擎：运行中")
                                        : store.tr("Event Tap: Standby", "Bộ gán App Exposé / Smart Actions: Chờ", "事件拦截引擎：待机"),
                                    systemImage: telem.engine_tap_running ? "bolt.fill" : "bolt.slash"
                                )
                                .font(.caption.weight(.medium))
                                .foregroundStyle(telem.engine_tap_running ? LogiTheme.emerald : .secondary)

                                Spacer()

                                Label(
                                    telem.hid_monitor_running
                                        ? store.tr("HID Monitor: Active", "Theo dõi phần cứng HID: Đang bật", "HID 硬件监听：运行中")
                                        : store.tr("HID Monitor: Offline", "Theo dõi phần cứng HID: Chưa chạy", "HID 硬件监听：未运行"),
                                    systemImage: telem.hid_monitor_running ? "keyboard.fill" : "keyboard"
                                )
                                .font(.caption.weight(.medium))
                                .foregroundStyle(telem.hid_monitor_running ? LogiTheme.emerald : LogiTheme.amber)
                            }
                        }
                    }
                }

                // Permissions
                LogiCard(title: store.tr("macOS Permissions", "Quyền hệ thống macOS", "macOS 系统权限")) {
                    VStack(spacing: 10) {
                        HStack {
                            Label(
                                store.tr("Input Monitoring (Live key highlight)", "Giám sát đầu vào (Hiển thị phím đang gõ)", "输入监控（实时按键检测）"),
                                systemImage: store.permissions.input_monitoring_granted ? "checkmark.seal.fill" : "exclamationmark.triangle.fill"
                            )
                            .foregroundStyle(store.permissions.input_monitoring_granted ? LogiTheme.emerald : LogiTheme.amber)
                            Spacer()
                            if !store.permissions.input_monitoring_granted {
                                Button(store.tr("Open Settings", "Mở Cài đặt", "打开设置")) { store.requestInputMonitoring() }
                                    .buttonStyle(.borderedProminent)
                                    .controlSize(.small)
                            } else {
                                Text(store.tr("Granted", "Đã cấp", "已授权"))
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(LogiTheme.emerald)
                            }
                        }
                        Divider()
                        HStack {
                            Label(
                                store.tr("Accessibility (Smart Actions & Macros)", "Trợ năng (Cho Smart Actions / Macro)", "辅助功能（智能操作 / 宏）"),
                                systemImage: store.permissions.accessibility_granted ? "checkmark.seal.fill" : "exclamationmark.triangle.fill"
                            )
                            .foregroundStyle(store.permissions.accessibility_granted ? LogiTheme.emerald : LogiTheme.amber)
                            Spacer()
                            if !store.permissions.accessibility_granted {
                                Button(store.tr("Open Settings", "Mở Trợ năng", "打开设置")) { store.requestAccessibility() }
                                    .buttonStyle(.borderedProminent)
                                    .controlSize(.small)
                            } else {
                                Text(store.tr("Granted", "Đã cấp", "已授权"))
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(LogiTheme.emerald)
                            }
                        }
                    }
                }

                // Collapsible Technical Diagnostics (keeps main Logitech UI ultra-clean)
                LogiCard {
                    DisclosureGroup(
                        store.tr("Technical Protocol Details (IOKit / BLE GATT)", "Chi tiết kỹ thuật giao thức (IOKit / BLE GATT)", "技术协议详情 (IOKit / BLE GATT)"),
                        isExpanded: $showTechDetails
                    ) {
                        VStack(alignment: .leading, spacing: 12) {
                            Text(store.bleTelemetry.stateDescription)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .padding(.top, 6)

                            ForEach(store.bleTelemetry.discoveredServices) { svc in
                                VStack(alignment: .leading, spacing: 3) {
                                    Text(svc.name)
                                        .font(.caption.weight(.semibold))
                                        .foregroundStyle(LogiTheme.logiCyan)
                                    Text(svc.characteristics.joined(separator: ", "))
                                        .font(.system(.caption2, design: .monospaced))
                                        .foregroundStyle(.secondary)
                                }
                            }

                            if let dev = store.activeDevice {
                                Divider()
                                ForEach(dev.interfaces) { iface in
                                    HStack {
                                        Text(String(format: "UsagePage 0x%04X · Usage 0x%04X", iface.usage_page, iface.usage))
                                            .font(.caption.monospaced())
                                        Spacer()
                                        Text("In \(iface.max_input_report_size)B · Out \(iface.max_output_report_size)B · Feat \(iface.max_feature_report_size)B")
                                            .font(.caption2.monospacedDigit())
                                            .foregroundStyle(.secondary)
                                    }
                                }
                            }

                            if let probe = store.hardwareProbe, !probe.compx_reports.isEmpty {
                                Divider()
                                Text(probe.summary)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                                ForEach(probe.compx_reports) { r in
                                    Text("\(r.command_name): TX \(r.tx_hex) → \(r.rx_hex ?? "No reply")")
                                        .font(.system(size: 10, design: .monospaced))
                                        .foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 18)
        }
        .block98SoftScrollEdge()
        .navigationTitle(L10n.tabTitle(.diagnostics, store.language))
    }
}
