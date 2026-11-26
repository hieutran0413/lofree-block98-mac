import Foundation

public enum AppLanguage: String, CaseIterable, Identifiable, Sendable {
    case en = "en"
    case vi = "vi"
    case zh = "zh"

    public var id: String { rawValue }

    public var nativeName: String {
        switch self {
        case .en: return "English"
        case .vi: return "Tiếng Việt"
        case .zh: return "简体中文"
        }
    }

    public static var systemDefault: AppLanguage {
        let code = (Locale.preferredLanguages.first ?? "vi").lowercased()
        if code.hasPrefix("vi") { return .vi }
        if code.hasPrefix("zh") { return .zh }
        return .en
    }
}

public enum L10n {
    public static func t(_ lang: AppLanguage, en: String, vi: String, zh: String) -> String {
        switch lang {
        case .en: return en
        case .vi: return vi
        case .zh: return zh
        }
    }

    public static func tabTitle(_ tab: StudioTab, _ lang: AppLanguage) -> String {
        switch tab {
        case .keys: return t(lang, en: "Keys & Actions", vi: "Phím & Tác vụ", zh: "按键与操作")
        case .smartActions: return t(lang, en: "Smart Actions", vi: "Smart Actions", zh: "智能操作")
        case .fnAndLights: return t(lang, en: "Fn & Backlight", vi: "Fn & Đèn nền", zh: "Fn 与背光")
        case .profiles: return t(lang, en: "App Profiles", vi: "Hồ sơ Ứng dụng", zh: "应用配置")
        case .diagnostics: return t(lang, en: "Connection & Info", vi: "Kết nối & Thông tin", zh: "连接与信息")
        }
    }
}
