import SwiftUI

/// Interactive 98-key Lofree Block 98 hardware visualization rendered in Logitech Options+ Studio style,
/// complete with the signature retro forehead LCD display, Mode Dial (`OFF/CAB/WLS`), and Volume Rotary Knob.
struct KeyboardHardwareCanvas: View {
    let keys: [PhysicalKeySpecDTO]
    let bindings: [String: KeyActionDTO]
    let selectedKeyId: String?
    let pressedUsageIds: Set<UInt32>
    let transport: TransportKindDTO
    let batteryPercent: Int?
    let capsLockOn: Bool
    let fkeyMode: FKeyModeDTO
    let profileName: String
    let onSelectKey: (PhysicalKeySpecDTO) -> Void
    let onTapVolumeKnob: () -> Void
    let onTapModeKnob: () -> Void

    private let totalUnitsWidth: CGFloat = 20.5
    private let totalUnitsHeight: CGFloat = 6.25

    var body: some View {
        GeometryReader { geo in
            let availW = max(620, geo.size.width - 28)
            let unit = min(availW / totalUnitsWidth, 44)
            let matrixW = unit * totalUnitsWidth
            let matrixH = unit * totalUnitsHeight
            let deckH = max(56, unit * 1.48)

            VStack(spacing: unit * 0.28) {
                foreheadDeck(width: matrixW, height: deckH, unit: unit)

                ZStack(alignment: .topLeading) {
                    ForEach(keys) { key in
                        let x = CGFloat(key.x_u) * unit
                        let y = CGFloat(key.y_u) * unit
                        let w = CGFloat(key.width_u) * unit - 3
                        let h = CGFloat(key.height_u) * unit - 3
                        let isSelected = selectedKeyId == key.id
                        let isPressed = pressedUsageIds.contains(key.usage_id)
                        let customAction = bindings[key.id]

                        KeycapButton(
                            key: key,
                            action: customAction,
                            isSelected: isSelected,
                            isPressed: isPressed,
                            fkeyMode: fkeyMode,
                            unit: unit
                        ) {
                            onSelectKey(key)
                        }
                        .frame(width: w, height: h)
                        .offset(x: x + 1.5, y: y + 1.5)
                    }
                }
                .frame(width: matrixW, height: matrixH, alignment: .topLeading)
            }
            .padding(14)
            .background(
                RoundedRectangle(cornerRadius: 20, style: .continuous)
                    .fill(
                        LinearGradient(
                            colors: [
                                Color(red: 0.90, green: 0.88, blue: 0.83),
                                Color(red: 0.84, green: 0.82, blue: 0.77)
                            ],
                            startPoint: .top,
                            endPoint: .bottom
                        )
                    )
            )
            .overlay(
                RoundedRectangle(cornerRadius: 20, style: .continuous)
                    .strokeBorder(Color.black.opacity(0.22), lineWidth: 1.5)
            )
            .shadow(color: Color.black.opacity(0.28), radius: 18, y: 10)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .center)
        }
        .frame(minHeight: 335, idealHeight: 380)
    }

    private func foreheadDeck(width: CGFloat, height: CGFloat, unit: CGFloat) -> some View {
        HStack(spacing: 16) {
            // Left retro badge
            VStack(alignment: .leading, spacing: 2) {
                Text("LOFREE")
                    .font(.system(size: max(11, unit * 0.30), weight: .black, design: .rounded))
                    .tracking(2.2)
                    .foregroundStyle(Color.black.opacity(0.72))
                Text("BLOCK 98 • OE918")
                    .font(.system(size: max(8, unit * 0.21), weight: .semibold, design: .monospaced))
                    .foregroundStyle(Color.black.opacity(0.48))
            }
            .padding(.leading, 6)

            Spacer()

            // Center signature retro LCD display
            HStack(spacing: 14) {
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 6) {
                        Circle()
                            .fill(LogiTheme.logiTeal)
                            .frame(width: 6, height: 6)
                        Text(transport.shortBadge)
                            .font(.system(size: 10, weight: .bold, design: .monospaced))
                            .foregroundStyle(Color.white)
                        Text("• \(profileName)")
                            .font(.system(size: 10, weight: .medium))
                            .foregroundStyle(Color.white.opacity(0.72))
                            .lineLimit(1)
                    }
                    HStack(spacing: 10) {
                        Label(capsLockOn ? "CAP ON" : "CAP", systemImage: "capslock.fill")
                            .font(.system(size: 9, weight: .bold, design: .monospaced))
                            .foregroundStyle(capsLockOn ? LogiTheme.lofreeOrange : Color.white.opacity(0.45))

                        Text(fkeyMode == .standardFKeys ? "F1–F12 STD" : "MEDIA FIRST")
                            .font(.system(size: 9, weight: .bold, design: .monospaced))
                            .foregroundStyle(LogiTheme.logiCyan)
                    }
                }

                Divider()
                    .frame(height: 24)
                    .background(Color.white.opacity(0.2))

                VStack(alignment: .trailing, spacing: 1) {
                    Text(batteryPercent.map { "\($0)%" } ?? (transport == .usbWired ? "USB" : "BLE"))
                        .font(.system(size: 13, weight: .bold, design: .monospaced))
                        .foregroundStyle(Color.white)
                    Text(batteryPercent != nil ? "PIN" : "NGUỒN")
                        .font(.system(size: 8, weight: .semibold, design: .monospaced))
                        .foregroundStyle(Color.white.opacity(0.55))
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .background(
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .fill(Color(red: 0.11, green: 0.12, blue: 0.14))
            )
            .overlay(
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .strokeBorder(Color.black.opacity(0.35), lineWidth: 1)
            )

            Spacer()

            // Right Dual Rotary Knobs
            HStack(spacing: 18) {
                Button(action: onTapModeKnob) {
                    VStack(spacing: 3) {
                        ZStack {
                            Circle()
                                .fill(Color(red: 0.25, green: 0.26, blue: 0.29))
                                .frame(width: max(30, height * 0.58), height: max(30, height * 0.58))
                                .shadow(color: .black.opacity(0.28), radius: 3, y: 2)
                            Rectangle()
                                .fill(LogiTheme.lofreeOrange)
                                .frame(width: 2.5, height: 10)
                                .offset(y: -7)
                                .rotationEffect(.degrees(transport == .usbWired ? 0 : 42))
                        }
                        Text(transport == .usbWired ? "CAB" : "WLS")
                            .font(.system(size: 8, weight: .bold, design: .monospaced))
                            .foregroundStyle(Color.black.opacity(0.65))
                    }
                }
                .buttonStyle(.plain)
                .help("Núm chuyển chế độ (OFF / CAB / WLS) — bấm để xem chẩn đoán kết nối")

                Button(action: onTapVolumeKnob) {
                    VStack(spacing: 3) {
                        ZStack {
                            Circle()
                                .fill(LogiTheme.lofreeOrange)
                                .frame(width: max(32, height * 0.62), height: max(32, height * 0.62))
                                .shadow(color: .black.opacity(0.28), radius: 3, y: 2)
                            Circle()
                                .strokeBorder(Color.white.opacity(0.28), lineWidth: 1)
                                .frame(width: max(22, height * 0.42), height: max(22, height * 0.42))
                        }
                        Text("VOL")
                            .font(.system(size: 8, weight: .bold, design: .monospaced))
                            .foregroundStyle(Color.black.opacity(0.65))
                    }
                }
                .buttonStyle(.plain)
                .help("Núm xoay Âm lượng / Nhấn tắt tiếng")
            }
            .padding(.trailing, 6)
        }
        .frame(width: width, height: height)
        .padding(.horizontal, 8)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(Color.black.opacity(0.055))
        )
    }
}

private struct KeycapButton: View {
    let key: PhysicalKeySpecDTO
    let action: KeyActionDTO?
    let isSelected: Bool
    let isPressed: Bool
    let fkeyMode: FKeyModeDTO
    let unit: CGFloat
    let onTap: () -> Void

    @State private var isHovered = false

    private var baseFill: Color {
        if isPressed { return LogiTheme.logiCyan }
        switch key.palette {
        case .alphanumeric: return LogiTheme.keyCream
        case .modifier: return LogiTheme.keyStone
        case .accentOrange: return LogiTheme.lofreeOrange
        case .darkControl: return LogiTheme.keyCharcoal
        }
    }

    private var textColor: Color {
        if isPressed { return .black }
        switch key.palette {
        case .accentOrange, .darkControl: return .white
        default: return Color.black.opacity(0.84)
        }
    }

    private var isCustomized: Bool {
        action?.isCustomized ?? false
    }

    var body: some View {
        Button(action: onTap) {
            ZStack(alignment: .topTrailing) {
                RoundedRectangle(cornerRadius: 6, style: .continuous)
                    .fill(baseFill)
                    .overlay(
                        RoundedRectangle(cornerRadius: 6, style: .continuous)
                            .strokeBorder(
                                isSelected
                                    ? LogiTheme.logiCyan
                                    : (isHovered ? Color.black.opacity(0.45) : Color.black.opacity(0.18)),
                                lineWidth: isSelected ? 2.4 : 1
                            )
                    )
                    .shadow(color: isPressed ? LogiTheme.logiCyan.opacity(0.75) : .black.opacity(0.15),
                            radius: isPressed ? 6 : 1.5,
                            y: isPressed ? 0 : 1.5)

                VStack(alignment: .leading, spacing: 1) {
                    Text(primaryDisplayLabel)
                        .font(.system(size: max(8.5, unit * 0.25), weight: .semibold))
                        .foregroundStyle(textColor)
                        .lineLimit(1)
                        .minimumScaleFactor(0.65)

                    if let secondary = secondaryDisplayLabel {
                        Text(secondary)
                            .font(.system(size: max(7, unit * 0.19), weight: .medium))
                            .foregroundStyle(
                                isCustomized
                                    ? (key.palette == .accentOrange ? Color.white : LogiTheme.logiCyan)
                                    : textColor.opacity(0.58)
                            )
                            .lineLimit(1)
                            .minimumScaleFactor(0.6)
                    }
                }
                .padding(.horizontal, 4)
                .padding(.vertical, 3)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)

                if isCustomized {
                    Circle()
                        .fill(LogiTheme.logiCyan)
                        .frame(width: 6, height: 6)
                        .padding(4)
                }
            }
        }
        .buttonStyle(.plain)
        .onHover { hovering in
            isHovered = hovering
        }
    }

    private var primaryDisplayLabel: String {
        if key.row == 0, key.label.hasPrefix("F"), fkeyMode == .mediaFirst, let fn = key.fn_label {
            return fn
        }
        return key.label
    }

    private var secondaryDisplayLabel: String? {
        if let act = action, act.isCustomized {
            return act.shortSummary
        }
        if key.row == 0, key.label.hasPrefix("F"), fkeyMode == .mediaFirst {
            return key.label
        }
        return key.fn_label ?? key.sub_label
    }
}
