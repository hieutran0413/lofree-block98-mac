import SwiftUI

struct Block98GlassSurface: ViewModifier {
    let cornerRadius: CGFloat
    let interactive: Bool
    var isCapsule: Bool = false

    func body(content: Content) -> some View {
        if #available(macOS 26.0, *) {
            let glass = interactive ? Glass.regular.interactive() : Glass.regular
            if isCapsule {
                content.glassEffect(glass, in: .capsule)
            } else {
                content.glassEffect(glass, in: .rect(cornerRadius: cornerRadius))
            }
        } else {
            if isCapsule {
                content.background(.regularMaterial, in: .capsule)
            } else {
                content.background(.regularMaterial, in: .rect(cornerRadius: cornerRadius))
            }
        }
    }
}

extension View {
    func block98Glass(cornerRadius: CGFloat = 14, interactive: Bool = false, isCapsule: Bool = false) -> some View {
        modifier(Block98GlassSurface(cornerRadius: cornerRadius, interactive: interactive, isCapsule: isCapsule))
    }

    @ViewBuilder
    func block98SoftScrollEdge() -> some View {
        if #available(macOS 26.0, *) {
            self
                .scrollEdgeEffectStyle(.soft, for: .all)
                .contentMargins(.bottom, LogiTheme.bottomClearance, for: .scrollContent)
        } else {
            self.contentMargins(.bottom, LogiTheme.bottomClearance, for: .scrollContent)
        }
    }
}
