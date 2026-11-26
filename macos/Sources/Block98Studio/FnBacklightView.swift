import SwiftUI

struct FnBacklightView: View {
    @Bindable var store: Block98Store

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Phím Fn & Đèn nền")
                        .font(.system(size: 24, weight: .bold))
                    Text("Quản lý chế độ hàng F1–F12 trên macOS, độ trễ Caps Lock, đèn chỉ báo HID và hướng dẫn đèn nền đơn sắc Block 98.")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }

                if let profile = store.activeProfile {
                    LogiCard(
                        title: "Hành vi hàng phím chức năng & Modifier",
                        subtitle: "Ghi trực tiếp xuống dịch vụ HID của riêng Block98@Lofree (không tác động bàn phím MacBook)"
                    ) {
                        VStack(alignment: .leading, spacing: 16) {
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("Chế độ hàng F1 – F12")
                                        .font(.subheadline.weight(.semibold))
                                    Text("Chế độ Chuẩn gửi F1–F12 trực tiếp (phù hợp Xcode/IDE); chế độ Media ưu tiên độ sáng và âm lượng.")
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                Spacer()
                                Picker("", selection: Binding(
                                    get: { profile.fkey_mode },
                                    set: { mode in
                                        Task { await store.setFKeyModeImmediately(mode) }
                                    }
                                )) {
                                    Text("Ưu tiên Media").tag(FKeyModeDTO.mediaFirst)
                                    Text("F1–F12 Chuẩn").tag(FKeyModeDTO.standardFKeys)
                                }
                                .pickerStyle(.segmented)
                                .frame(width: 240)
                            }

                            Divider()

                            Toggle(isOn: Binding(
                                get: { profile.swap_win_mac_modifiers },
                                set: { val in store.updateActiveProfile { $0.swap_win_mac_modifiers = val } }
                            )) {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("Hoán đổi phím Alt/Win theo layout Windows ↔ Mac")
                                        .font(.subheadline.weight(.semibold))
                                    Text("Hữu ích nếu bạn để gạt sườn bàn phím ở nấc Windows nhưng vẫn muốn bấm đúng vị trí Option / Command trên Mac.")
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                            }
                            .toggleStyle(.switch)

                            Divider()

                            VStack(alignment: .leading, spacing: 6) {
                                HStack {
                                    Text("Độ trễ chống bấm nhầm Caps Lock")
                                        .font(.subheadline.weight(.semibold))
                                    Spacer()
                                    Text("\(profile.caps_lock_delay_ms) ms")
                                        .font(.subheadline.monospacedDigit())
                                        .foregroundStyle(LogiTheme.logiCyan)
                                }
                                Slider(
                                    value: Binding(
                                        get: { Double(profile.caps_lock_delay_ms) },
                                        set: { v in store.updateActiveProfile { $0.caps_lock_delay_ms = UInt32(v) } }
                                    ),
                                    in: 0...150,
                                    step: 25
                                )
                                Text("Đặt 0 ms nếu bạn muốn Caps Lock (hoặc nút Esc remap từ Caps) phản hồi tức thì.")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }

                LogiCard(
                    title: "Đèn chỉ báo & Đèn nền phần cứng Block 98",
                    subtitle: "Block 98 dùng LED đơn sắc trắng với 14 hiệu ứng điều khiển trực tiếp qua tổ hợp phím Fn trên mạch"
                ) {
                    VStack(alignment: .leading, spacing: 14) {
                        HStack(spacing: 12) {
                            LogiSecondaryButton("Nháy thử LED Caps Lock", systemImage: "capslock.fill") {
                                Task { await store.testKeyboardLEDs(bitmask: 0x02) }
                            }
                            LogiSecondaryButton("Nháy thử LED Num Lock", systemImage: "number") {
                                Task { await store.testKeyboardLEDs(bitmask: 0x01) }
                            }
                            LogiSecondaryButton("Tắt LED thử nghiệm", systemImage: "lightbulb.slash") {
                                Task { await store.testKeyboardLEDs(bitmask: 0x00) }
                            }
                        }

                        Divider()

                        LazyVGrid(columns: [GridItem(.adaptive(minimum: 270), spacing: 12)], spacing: 12) {
                            ForEach(store.fnGuide) { item in
                                VStack(alignment: .leading, spacing: 4) {
                                    HStack {
                                        Text(item.combo)
                                            .font(.caption.weight(.bold))
                                            .padding(.horizontal, 8)
                                            .padding(.vertical, 3)
                                            .background(LogiTheme.lofreeOrange.opacity(0.18), in: .capsule)
                                            .foregroundStyle(LogiTheme.lofreeOrange)
                                        Spacer()
                                        Text(item.category)
                                            .font(.caption2)
                                            .foregroundStyle(.secondary)
                                    }
                                    Text(item.description)
                                        .font(.caption)
                                        .foregroundStyle(.primary.opacity(0.88))
                                }
                                .padding(12)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .background(Color.primary.opacity(0.04), in: RoundedRectangle(cornerRadius: 12))
                            }
                        }
                    }
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 18)
            .padding(.bottom, LogiTheme.bottomClearance)
        }
        .navigationTitle("Fn & Đèn nền")
    }
}
