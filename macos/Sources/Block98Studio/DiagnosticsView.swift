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

                // Persistence & Login Item (answers: "does quitting the app lose settings?")
                LogiCard(
                    title: store.tr("Persistence & Background Mode", "Chạy nền & Tự động khôi phục", "后台运行与自动恢复"),
                    subtitle: store.tr(
                        "Block 98 stock firmware locks onboard flash; keeping Block98Studio in the Menu Bar re-applies your remaps and runs Smart Actions automatically.",
                        "Firmware gốc Block 98 khóa ghi flash trên phím. Đóng cửa sổ vẫn giữ icon Menu Bar để tự áp lại remap khi kết nối lại và duy trì Smart Actions.",
                        "Block 98 原厂固件锁定了板载写入。保持菜单栏后台运行可在重连时自动应用按键映射并维持智能操作。"
                    )
                ) {
                    Toggle(isOn: Binding(
                        get: { store.launchAtLoginEnabled },
                        set: { val in store.toggleLaunchAtLogin(val) }
                    )) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(store.tr("Launch at macOS login", "Tự khởi chạy cùng macOS", "开机自动启动"))
                                .font(.subheadline.weight(.semibold))
                            Text(store.tr(
                                "Automatically restores your F1–F12 mode, remaps, and profiles after reboot.",
                                "Tự động khôi phục chế độ F1–F12, remap và hồ sơ ứng dụng sau khi khởi động lại máy.",
                                "重启后自动恢复 F1–F12 模式、按键映射及应用配置。"
                            ))
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        }
                    }
                    .toggleStyle(.switch)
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
