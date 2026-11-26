import SwiftUI

struct SmartActionsView: View {
    @Bindable var store: Block98Store

    @State private var selectedMacroId: String?
    @State private var draftName: String = ""
    @State private var draftSteps: [MacroStepDTO] = []

    @State private var newStepMods: Set<String> = ["cmd"]
    @State private var newStepUsage: UInt32 = 0x06 // C
    @State private var newDelayMs: UInt32 = 50
    @State private var newText: String = ""

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                HStack {
                    VStack(alignment: .leading, spacing: 4) {
                        Text("Smart Actions & Macro")
                            .font(.system(size: 24, weight: .bold))
                        Text("Tạo chuỗi thao tác tự động theo phong cách Logi Options+ và gán lên bất kỳ phím nào của Block 98.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                    Spacer()
                    if let cfg = store.draftConfig {
                        Toggle("Bật Smart Actions Engine", isOn: Binding(
                            get: { cfg.smart_actions_enabled },
                            set: { val in
                                store.draftConfig?.smart_actions_enabled = val
                            }
                        ))
                        .toggleStyle(.switch)
                    }
                }

                HStack(alignment: .top, spacing: 18) {
                    macroListCard
                        .frame(width: 300)

                    macroEditorCard
                        .frame(maxWidth: .infinity)
                }
            }
            .padding(.horizontal, 24)
            .padding(.top, 18)
            .padding(.bottom, LogiTheme.bottomClearance)
        }
        .navigationTitle("Smart Actions")
        .onAppear {
            if selectedMacroId == nil, let first = store.draftConfig?.macros.first {
                loadMacroIntoEditor(first)
            }
        }
    }

    private var macroListCard: some View {
        LogiCard(title: "Danh sách Smart Action", subtitle: "\(store.draftConfig?.macros.count ?? 0) chuỗi sẵn có") {
            VStack(alignment: .leading, spacing: 10) {
                LogiPrimaryButton("Tạo Smart Action mới", systemImage: "plus") {
                    let created = MacroDefinitionDTO(
                        id: "macro-" + UUID().uuidString.prefix(8).lowercased(),
                        name: "Smart Action mới",
                        steps: [MacroStepDTO.keyPress(usage_id: 0x2C, modifiers: [], label: "Space")]
                    )
                    loadMacroIntoEditor(created)
                    Task { await store.addOrUpdateMacro(created) }
                }

                Divider()

                ForEach(store.draftConfig?.macros ?? []) { m in
                    let isSel = selectedMacroId == m.id
                    Button {
                        loadMacroIntoEditor(m)
                    } label: {
                        HStack {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(m.name)
                                    .font(.subheadline.weight(.semibold))
                                    .lineLimit(1)
                                Text("\(m.steps.count) bước thực thi")
                                    .font(.caption2)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer()
                            if isSel {
                                Image(systemName: "chevron.right")
                                    .font(.caption)
                                    .foregroundStyle(LogiTheme.logiCyan)
                            }
                        }
                        .padding(10)
                        .background(
                            RoundedRectangle(cornerRadius: 10)
                                .fill(isSel ? LogiTheme.logiCyan.opacity(0.16) : Color.primary.opacity(0.04))
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    private var macroEditorCard: some View {
        LogiCard(title: "Trình biên tập chuỗi hành động", subtitle: "Kết hợp tổ hợp phím, độ trễ và đoạn văn bản") {
            if let mid = selectedMacroId {
                VStack(alignment: .leading, spacing: 14) {
                    HStack(spacing: 10) {
                        TextField("Tên Smart Action", text: $draftName)
                            .textFieldStyle(.roundedBorder)

                        LogiSecondaryButton("Chạy thử", systemImage: "play.fill") {
                            let m = MacroDefinitionDTO(id: mid, name: draftName, steps: draftSteps)
                            Task {
                                await store.addOrUpdateMacro(m)
                                await store.triggerMacroPreview(m)
                            }
                        }

                        LogiPrimaryButton("Lưu Macro", systemImage: "square.and.arrow.down") {
                            let m = MacroDefinitionDTO(id: mid, name: draftName, steps: draftSteps)
                            Task { await store.addOrUpdateMacro(m) }
                        }

                        Button(role: .destructive) {
                            Task {
                                await store.deleteMacro(id: mid)
                                selectedMacroId = store.draftConfig?.macros.first?.id
                                if let first = store.draftConfig?.macros.first {
                                    loadMacroIntoEditor(first)
                                }
                            }
                        } label: {
                            Image(systemName: "trash")
                        }
                        .buttonStyle(.bordered)
                    }

                    Divider()

                    if draftSteps.isEmpty {
                        Text("Chưa có bước nào. Thêm bước bên dưới.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    } else {
                        VStack(spacing: 8) {
                            ForEach(Array(draftSteps.enumerated()), id: \.offset) { idx, step in
                                HStack {
                                    Text("#\(idx + 1)")
                                        .font(.caption.monospacedDigit())
                                        .foregroundStyle(.secondary)
                                        .frame(width: 28)

                                    switch step {
                                    case .keyPress(_, let mods, let lbl):
                                        Label("Nhấn phím \(mods.isEmpty ? "" : mods.joined(separator: "+") + "+")\(lbl)", systemImage: "keyboard")
                                            .font(.subheadline)
                                    case .delayMs(let ms):
                                        Label("Chờ \(ms) ms", systemImage: "clock")
                                            .font(.subheadline)
                                    case .text(let txt):
                                        Label("Gõ: \"\(txt)\"", systemImage: "text.quote")
                                            .font(.subheadline)
                                            .lineLimit(1)
                                    }
                                    Spacer()
                                    Button {
                                        draftSteps.remove(at: idx)
                                    } label: {
                                        Image(systemName: "xmark.circle.fill")
                                            .foregroundStyle(.secondary)
                                    }
                                    .buttonStyle(.plain)
                                }
                                .padding(10)
                                .background(Color.primary.opacity(0.04), in: RoundedRectangle(cornerRadius: 10))
                            }
                        }
                    }

                    Divider()

                    // Step builders
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Thêm bước mới")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(.secondary)

                        HStack(spacing: 8) {
                            ForEach(["cmd", "ctrl", "opt", "shift"], id: \.self) { m in
                                let on = newStepMods.contains(m)
                                Button(m.uppercased()) {
                                    if on { newStepMods.remove(m) } else { newStepMods.insert(m) }
                                }
                                .buttonStyle(.bordered)
                                .tint(on ? LogiTheme.logiCyan : .secondary)
                                .controlSize(.small)
                            }
                            Picker("Phím", selection: $newStepUsage) {
                                ForEach(store.standardCatalog.filter { $0.usage_page == 0x07 && $0.mac_keycode != nil }) { item in
                                    Text(item.label).tag(item.usage_id)
                                }
                            }
                            .frame(maxWidth: 180)
                            Button("+ Thêm phím") {
                                let lbl = store.standardCatalog.first(where: { $0.usage_id == newStepUsage })?.label ?? "Key"
                                let ordered = ["ctrl", "opt", "shift", "cmd"].filter { newStepMods.contains($0) }
                                draftSteps.append(.keyPress(usage_id: newStepUsage, modifiers: ordered, label: lbl))
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(LogiTheme.logiCyan)
                            .controlSize(.small)
                        }

                        HStack(spacing: 8) {
                            Stepper("Độ trễ: \(newDelayMs) ms", value: $newDelayMs, in: 10...2000, step: 25)
                                .frame(maxWidth: 220)
                            Button("+ Thêm độ trễ") {
                                draftSteps.append(.delayMs(ms: newDelayMs))
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)
                        }

                        HStack(spacing: 8) {
                            TextField("Đoạn văn bản chèn tự động...", text: $newText)
                                .textFieldStyle(.roundedBorder)
                            Button("+ Thêm văn bản") {
                                let t = newText
                                guard !t.isEmpty else { return }
                                draftSteps.append(.text(text: t))
                                newText = ""
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)
                        }
                    }
                }
            } else {
                Text("Chọn một Smart Action bên trái hoặc tạo mới.")
                    .foregroundStyle(.secondary)
            }
        }
    }

    private func loadMacroIntoEditor(_ m: MacroDefinitionDTO) {
        selectedMacroId = m.id
        draftName = m.name
        draftSteps = m.steps
    }
}
