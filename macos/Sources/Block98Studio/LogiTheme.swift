import AppKit
import SwiftUI

/// Logitech Options+ Studio visual design system:
/// Matte slate surfaces, restrained Logi Cyan/Teal (`#00B8FC`) interaction focus,
/// and authentic Lofree Block 98 retro keycap & terracotta hardware accents.
enum LogiTheme {
    static let logiCyan = Color(red: 0.00, green: 0.72, blue: 0.99)
    static let logiTeal = Color(red: 0.00, green: 0.82, blue: 0.65)
    static let lofreeOrange = Color(red: 0.89, green: 0.37, blue: 0.23)
    static let emerald = Color(red: 0.14, green: 0.78, blue: 0.46)
    static let amber = Color(red: 0.96, green: 0.62, blue: 0.14)
    static let rose = Color(red: 0.94, green: 0.31, blue: 0.36)

    // Keycap physical tones for Lofree Block 98
    static let keyCream = Color(red: 0.93, green: 0.91, blue: 0.87)
    static let keyStone = Color(red: 0.78, green: 0.76, blue: 0.72)
    static let keyCharcoal = Color(red: 0.24, green: 0.25, blue: 0.28)
    static let chassisLight = Color(red: 0.91, green: 0.89, blue: 0.84)
    static let chassisBorder = Color(red: 0.72, green: 0.70, blue: 0.65)

    static let cardCorner: CGFloat = 16
    static let innerCorner: CGFloat = 12
    static let bottomClearance: CGFloat = 84
}

struct LogiStudioBackdrop: View {
    @Environment(\.colorScheme) private var colorScheme
    var accent: Color = LogiTheme.logiCyan

    var body: some View {
        ZStack {
            (colorScheme == .dark
                ? Color(red: 0.085, green: 0.095, blue: 0.112)
                : Color(red: 0.955, green: 0.960, blue: 0.972))
            RadialGradient(
                colors: [
                    accent.opacity(colorScheme == .dark ? 0.09 : 0.055),
                    Color.clear
                ],
                center: .topTrailing,
                startRadius: 20,
                endRadius: 680
            )
        }
        .ignoresSafeArea()
    }
}

struct LogiCard<Content: View>: View {
    @Environment(\.colorScheme) private var colorScheme
    let title: String?
    let subtitle: String?
    @ViewBuilder let content: Content

    init(title: String? = nil, subtitle: String? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.subtitle = subtitle
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            if let title {
                VStack(alignment: .leading, spacing: 3) {
                    Text(title)
                        .font(.system(size: 16, weight: .semibold))
                        .foregroundStyle(.primary)
                    if let subtitle {
                        Text(subtitle)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
            }
            content
        }
        .padding(18)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            RoundedRectangle(cornerRadius: LogiTheme.cardCorner, style: .continuous)
                .fill(colorScheme == .dark
                    ? Color(red: 0.125, green: 0.137, blue: 0.160)
                    : Color.white.opacity(0.95))
        )
        .overlay(
            RoundedRectangle(cornerRadius: LogiTheme.cardCorner, style: .continuous)
                .strokeBorder(
                    colorScheme == .dark ? Color.white.opacity(0.075) : Color.black.opacity(0.07),
                    lineWidth: 1
                )
        )
    }
}

struct LogiPillBadge: View {
    let text: String
    let systemImage: String?
    let color: Color

    init(_ text: String, systemImage: String? = nil, color: Color = LogiTheme.logiCyan) {
        self.text = text
        self.systemImage = systemImage
        self.color = color
    }

    var body: some View {
        HStack(spacing: 5) {
            if let systemImage {
                Image(systemName: systemImage)
                    .font(.caption2.weight(.semibold))
            }
            Text(text)
                .font(.caption.weight(.semibold))
                .monospacedDigit()
        }
        .foregroundStyle(color)
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
        .background(color.opacity(0.14), in: .capsule)
        .overlay(
            Capsule().strokeBorder(color.opacity(0.28), lineWidth: 1)
        )
    }
}

struct LogiPrimaryButton: View {
    let title: String
    let systemImage: String?
    let action: () -> Void

    init(_ title: String, systemImage: String? = nil, action: @escaping () -> Void) {
        self.title = title
        self.systemImage = systemImage
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                if let systemImage {
                    Image(systemName: systemImage)
                        .font(.subheadline.weight(.semibold))
                }
                Text(title)
                    .font(.subheadline.weight(.semibold))
            }
            .foregroundStyle(Color.black.opacity(0.92))
            .padding(.horizontal, 16)
            .padding(.vertical, 9)
            .background(LogiTheme.logiCyan, in: .capsule)
        }
        .buttonStyle(.plain)
    }
}

struct LogiSecondaryButton: View {
    @Environment(\.colorScheme) private var colorScheme
    let title: String
    let systemImage: String?
    let action: () -> Void

    init(_ title: String, systemImage: String? = nil, action: @escaping () -> Void) {
        self.title = title
        self.systemImage = systemImage
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                if let systemImage {
                    Image(systemName: systemImage)
                        .font(.subheadline.weight(.medium))
                }
                Text(title)
                    .font(.subheadline.weight(.medium))
            }
            .foregroundStyle(.primary)
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .background(
                (colorScheme == .dark ? Color.white.opacity(0.08) : Color.black.opacity(0.06)),
                in: .capsule
            )
            .overlay(
                Capsule().strokeBorder(
                    colorScheme == .dark ? Color.white.opacity(0.10) : Color.black.opacity(0.08),
                    lineWidth: 1
                )
            )
        }
        .buttonStyle(.plain)
    }
}
