import AppKit
import SwiftUI

struct ProfilesView: View {
    @Bindable var store: Block98Store
    @State private var newProfileName = ""
    @State private var newBundleID = ""
    @State private var jsonBuffer = ""
    @State private var showJsonSheet = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                HStack {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Hồ sơ theo Ứng dụng")
                            .font(.system(size: 24, weight: .bold))
                        Text("Tự động đổi keymap, F1–F12 và Smart Actions khi bạn chuyển giữa Xcode, VS Code, Figma hay Safari.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                    Spacer()
                    if let cfg = store.draftConfig {
                        Toggle("Tự động đổi theo App", isOn: Binding(
                            get: { cfg.auto_switch_by_app },
                            set: { val in store.draftConfig?.auto_switch_by_app = val }
                        ))
                        .toggleStyle(.switch)
                    }
                }

                LogiCard(title: "Tạo hồ sơ mới") {
                    HStack(spacing: 10) {
                        TextField("Tên hồ sơ (VD: Video Edit)", text: $newProfileName)
                            .textFieldStyle(.roundedBorder)
                        TextField("Bundle ID (VD: com.apple.FinalCut)", text: $newBundleID)
                            .textFieldStyle(.roundedBorder)
                        LogiPrimaryButton("Thêm hồ sơ", systemImage: "plus") {
                            let bids = newBundleID
                                .split(separator: ",")
                                .map { $0.trimmingCharacters(in: .whitespaces) }
                                .filter { !$0.isEmpty }
                            let name = newProfileName
                            newProfileName = ""
                            newBundleID = ""
                            Task { await store.addProfile(name: name, bundleIds: bids) }
                        }
                    }
                }

                ForEach(store.draftConfig?.profiles ?? []) { profile in
                    let isActive = store.draftConfig?.active_profile_id == profile.id
                    LogiCard {
                        HStack(alignment: .top, spacing: 14) {
                            VStack(alignment: .leading, spacing: 6) {
                                HStack(spacing: 8) {
                                    Text(profile.name)
                                        .font(.headline)
                                    if isActive {
                                        LogiPillBadge("Đang dùng", systemImage: "checkmark.circle.fill", color: LogiTheme.emerald)
                                    }
                                }

                                if profile.app_bundle_ids.isEmpty {
                                    Text("Áp dụng mặc định cho mọi ứng dụng chưa có hồ sơ riêng.")
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                } else {
                                    Text("Ứng dụng kích hoạt: \(profile.app_bundle_ids.joined(separator: ", ")) · Tự kế thừa các phím đã gán từ Mặc định (Global)")
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }

                                Text("\(profile.key_bindings.count) phím tùy chỉnh · \(profile.fkey_mode == .standardFKeys ? "F1–F12 chuẩn" : "Ưu tiên Media")")
                                    .font(.caption)
                                    .foregroundStyle(LogiTheme.logiCyan)
                            }

                            Spacer()

                            HStack(spacing: 8) {
                                if !isActive {
                                    LogiSecondaryButton("Kích hoạt") {
                                        Task { await store.switchProfile(to: profile.id) }
                                    }
                                }
                                if profile.id != "default" {
                                    Button(role: .destructive) {
                                        Task { await store.deleteProfile(id: profile.id) }
                                    } label: {
                                        Image(systemName: "trash")
                                    }
                                    .buttonStyle(.bordered)
                                }
                            }
                        }
                    }
                }

                LogiCard(title: "Sao lưu & Khôi phục cấu hình") {
                    HStack(spacing: 12) {
                        LogiSecondaryButton("Xuất JSON cấu hình", systemImage: "square.and.arrow.up") {
                            jsonBuffer = store.exportConfigJSON() ?? ""
                            showJsonSheet = true
                        }
                        LogiSecondaryButton("Nhập từ JSON", systemImage: "square.and.arrow.down") {
                            jsonBuffer = ""
                            showJsonSheet = true
                        }
                    }
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 18)
            .padding(.bottom, LogiTheme.bottomClearance)
        }
        .navigationTitle("Hồ sơ Ứng dụng")
        .sheet(isPresented: $showJsonSheet) {
            VStack(alignment: .leading, spacing: 12) {
                Text("JSON Cấu hình Lofree Block 98")
                    .font(.headline)
                TextEditor(text: $jsonBuffer)
                    .font(.system(.caption, design: .monospaced))
                    .frame(minHeight: 280)
                    .border(Color.secondary.opacity(0.25))
                HStack {
                    Button("Chép vào Clipboard") {
                        NSPasteboard.general.clearContents()
                        NSPasteboard.general.setString(jsonBuffer, forType: .string)
                    }
                    Spacer()
                    Button("Đóng") { showJsonSheet = false }
                    LogiPrimaryButton("Áp dụng JSON này") {
                        showJsonSheet = false
                        Task { await store.importConfigJSON(jsonBuffer) }
                    }
                }
            }
            .padding(20)
            .frame(width: 560, height: 420)
        }
    }
}
