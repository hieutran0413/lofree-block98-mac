use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyPalette {
    Alphanumeric,
    Modifier,
    AccentOrange,
    DarkControl,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PhysicalKeySpec {
    pub id: String,
    pub row: u8,
    pub col: u8,
    pub x_u: f32,
    pub y_u: f32,
    pub width_u: f32,
    pub height_u: f32,
    pub usage_page: u32,
    pub usage_id: u32,
    pub mac_keycode: Option<u16>,
    pub label: String,
    pub sub_label: Option<String>,
    pub fn_label: Option<String>,
    pub palette: KeyPalette,
    pub is_fn_physical: bool,
}

impl PhysicalKeySpec {
    /// Apple `IOHIDEventService` `UserKeyMapping` 64-bit HID usage code (`(page << 32) | usage`).
    pub fn apple_hid_code(&self) -> u64 {
        ((self.usage_page as u64) << 32) | (self.usage_id as u64)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FnComboGuide {
    pub combo: String,
    pub category: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StandardKeyOption {
    pub label: String,
    pub category: String,
    pub usage_page: u32,
    pub usage_id: u32,
    pub mac_keycode: Option<u16>,
    #[serde(default)]
    pub system_action: Option<String>,
    #[serde(default)]
    pub keywords: String,
}

fn k(
    id: &str,
    row: u8,
    col: u8,
    x_u: f32,
    y_u: f32,
    width_u: f32,
    height_u: f32,
    usage_id: u32,
    mac_keycode: Option<u16>,
    label: &str,
    sub_label: Option<&str>,
    fn_label: Option<&str>,
    palette: KeyPalette,
) -> PhysicalKeySpec {
    PhysicalKeySpec {
        id: id.to_string(),
        row,
        col,
        x_u,
        y_u,
        width_u,
        height_u,
        usage_page: 0x07,
        usage_id,
        mac_keycode,
        label: label.to_string(),
        sub_label: sub_label.map(str::to_string),
        fn_label: fn_label.map(str::to_string),
        palette,
        is_fn_physical: false,
    }
}

/// Complete 98-key physical layout of the Lofree Block 98 (OE918) 1800-compact keyboard.
/// Row totals: 17 + 18 + 18 + 16 + 17 + 12 = 98 keys.
/// Overall coordinate span: width = 20.5u, height = 6.25u (plus forehead deck above).
pub fn block98_layout() -> Vec<PhysicalKeySpec> {
    let mut keys = Vec::with_capacity(98);

    // Row 0 (y = 0.0, 17 keys): Esc, F1..F12, Del, Home, PgUp, PgDn
    let r0 = 0.0;
    keys.push(k("esc", 0, 0, 0.0, r0, 1.0, 1.0, 0x29, Some(53), "Esc", None, None, KeyPalette::AccentOrange));
    let f_labels = [
        ("f1", 0x3A, 122, "F1", Some("Br-")),
        ("f2", 0x3B, 120, "F2", Some("Br+")),
        ("f3", 0x3C, 99, "F3", Some("Mission")),
        ("f4", 0x3D, 118, "F4", Some("Search")),
        ("f5", 0x3E, 96, "F5", Some("Screen")),
        ("f6", 0x3F, 97, "F6", Some("Launch")),
        ("f7", 0x40, 98, "F7", Some("Prev")),
        ("f8", 0x41, 100, "F8", Some("Play")),
        ("f9", 0x42, 101, "F9", Some("Next")),
        ("f10", 0x43, 109, "F10", Some("Mute")),
        ("f11", 0x44, 103, "F11", Some("Vol-")),
        ("f12", 0x45, 111, "F12", Some("Vol+")),
    ];
    for (idx, (id, usage, kc, lbl, fn_lbl)) in f_labels.iter().enumerate() {
        let group_gap = if idx < 4 { 0.5 } else if idx < 8 { 0.75 } else { 1.0 };
        let x = 1.0 + group_gap + idx as f32;
        let pal = if (4..8).contains(&idx) {
            KeyPalette::Modifier
        } else {
            KeyPalette::Alphanumeric
        };
        keys.push(k(id, 0, (idx + 1) as u8, x, r0, 1.0, 1.0, *usage, Some(*kc), lbl, None, *fn_lbl, pal));
    }
    keys.push(k("del", 0, 13, 16.5, r0, 1.0, 1.0, 0x4C, Some(117), "Del", None, Some("Ins"), KeyPalette::Modifier));
    keys.push(k("home", 0, 14, 17.5, r0, 1.0, 1.0, 0x4A, Some(115), "Home", None, None, KeyPalette::Modifier));
    keys.push(k("pgup", 0, 15, 18.5, r0, 1.0, 1.0, 0x4B, Some(116), "PgUp", None, Some("End"), KeyPalette::Modifier));
    keys.push(k("pgdn", 0, 16, 19.5, r0, 1.0, 1.0, 0x4E, Some(121), "PgDn", None, None, KeyPalette::Modifier));

    // Row 1 (y = 1.25, 18 keys): ` 1..0 - = Backspace + Num / * -
    let r1 = 1.25;
    let row1_main: [(&str, u32, u16, &str, Option<&str>, Option<&str>); 13] = [
        ("grave", 0x35, 50, "~ `", None, None),
        ("num1", 0x1E, 18, "1", Some("!"), Some("BT 1")),
        ("num2", 0x1F, 19, "2", Some("@"), Some("BT 2")),
        ("num3", 0x20, 20, "3", Some("#"), Some("BT 3")),
        ("num4", 0x21, 21, "4", Some("$"), Some("2.4G")),
        ("num5", 0x22, 23, "5", Some("%"), None),
        ("num6", 0x23, 22, "6", Some("^"), None),
        ("num7", 0x24, 26, "7", Some("&"), None),
        ("num8", 0x25, 28, "8", Some("*"), None),
        ("num9", 0x26, 25, "9", Some("("), None),
        ("num0", 0x27, 29, "0", Some(")"), None),
        ("minus", 0x2D, 27, "-", Some("_"), None),
        ("equal", 0x2E, 24, "=", Some("+"), None),
    ];
    for (idx, (id, usage, kc, lbl, sub, fnl)) in row1_main.iter().enumerate() {
        keys.push(k(id, 1, idx as u8, idx as f32, r1, 1.0, 1.0, *usage, Some(*kc), lbl, *sub, *fnl, KeyPalette::Alphanumeric));
    }
    keys.push(k("backspace", 1, 13, 13.0, r1, 2.0, 1.0, 0x2A, Some(51), "Backspace", None, Some("Del"), KeyPalette::Modifier));
    keys.push(k("numlock", 1, 14, 16.5, r1, 1.0, 1.0, 0x53, Some(71), "Num", None, None, KeyPalette::Modifier));
    keys.push(k("kp_div", 1, 15, 17.5, r1, 1.0, 1.0, 0x54, Some(75), "/", None, None, KeyPalette::Modifier));
    keys.push(k("kp_mul", 1, 16, 18.5, r1, 1.0, 1.0, 0x55, Some(67), "*", None, None, KeyPalette::Modifier));
    keys.push(k("kp_sub", 1, 17, 19.5, r1, 1.0, 1.0, 0x56, Some(78), "-", None, None, KeyPalette::Modifier));

    // Row 2 (y = 2.25, 18 keys): Tab Q..P [ ] \ + 7 8 9 +
    let r2 = 2.25;
    keys.push(k("tab", 2, 0, 0.0, r2, 1.5, 1.0, 0x2B, Some(48), "Tab", None, None, KeyPalette::Modifier));
    let row2_letters: [(&str, u32, u16, &str, Option<&str>); 12] = [
        ("q", 0x14, 12, "Q", None),
        ("w", 0x1A, 13, "W", None),
        ("e", 0x08, 14, "E", None),
        ("r", 0x15, 15, "R", None),
        ("t", 0x17, 17, "T", None),
        ("y", 0x1C, 16, "Y", None),
        ("u", 0x18, 32, "U", None),
        ("i", 0x0C, 34, "I", None),
        ("o", 0x12, 31, "O", None),
        ("p", 0x13, 35, "P", None),
        ("lbracket", 0x2F, 33, "[", Some("{")),
        ("rbracket", 0x30, 30, "]", Some("}")),
    ];
    for (idx, (id, usage, kc, lbl, sub)) in row2_letters.iter().enumerate() {
        keys.push(k(id, 2, (idx + 1) as u8, 1.5 + idx as f32, r2, 1.0, 1.0, *usage, Some(*kc), lbl, *sub, None, KeyPalette::Alphanumeric));
    }
    keys.push(k("backslash", 2, 13, 13.5, r2, 1.5, 1.0, 0x31, Some(42), "\\", Some("|"), None, KeyPalette::Modifier));
    keys.push(k("kp_7", 2, 14, 16.5, r2, 1.0, 1.0, 0x5F, Some(89), "7", Some("Home"), None, KeyPalette::Alphanumeric));
    keys.push(k("kp_8", 2, 15, 17.5, r2, 1.0, 1.0, 0x60, Some(91), "8", None, None, KeyPalette::Alphanumeric));
    keys.push(k("kp_9", 2, 16, 18.5, r2, 1.0, 1.0, 0x61, Some(92), "9", Some("PgUp"), None, KeyPalette::Alphanumeric));
    keys.push(k("kp_plus", 2, 17, 19.5, r2, 1.0, 2.0, 0x57, Some(69), "+", None, None, KeyPalette::Modifier));

    // Row 3 (y = 3.25, 16 keys): Caps A..L ; ' Enter + 4 5 6
    let r3 = 3.25;
    keys.push(k("caps", 3, 0, 0.0, r3, 1.75, 1.0, 0x39, Some(57), "Caps", None, None, KeyPalette::Modifier));
    let row3_letters: [(&str, u32, u16, &str, Option<&str>); 11] = [
        ("a", 0x04, 0, "A", None),
        ("s", 0x16, 1, "S", None),
        ("d", 0x07, 2, "D", None),
        ("f", 0x09, 3, "F", None),
        ("g", 0x0A, 5, "G", None),
        ("h", 0x0B, 4, "H", None),
        ("j", 0x0D, 38, "J", None),
        ("k", 0x0E, 40, "K", None),
        ("l", 0x0F, 37, "L", None),
        ("semicolon", 0x33, 41, ";", Some(":")),
        ("quote", 0x34, 39, "'", Some("\"")),
    ];
    for (idx, (id, usage, kc, lbl, sub)) in row3_letters.iter().enumerate() {
        keys.push(k(id, 3, (idx + 1) as u8, 1.75 + idx as f32, r3, 1.0, 1.0, *usage, Some(*kc), lbl, *sub, None, KeyPalette::Alphanumeric));
    }
    keys.push(k("enter", 3, 12, 12.75, r3, 2.25, 1.0, 0x28, Some(36), "Enter", None, None, KeyPalette::AccentOrange));
    keys.push(k("kp_4", 3, 13, 16.5, r3, 1.0, 1.0, 0x5C, Some(86), "4", None, None, KeyPalette::Alphanumeric));
    keys.push(k("kp_5", 3, 14, 17.5, r3, 1.0, 1.0, 0x5D, Some(87), "5", None, None, KeyPalette::Alphanumeric));
    keys.push(k("kp_6", 3, 15, 18.5, r3, 1.0, 1.0, 0x5E, Some(88), "6", None, None, KeyPalette::Alphanumeric));

    // Row 4 (y = 4.25, 17 keys): LShift Z../ RShift Up + 1 2 3 NumEnter
    let r4 = 4.25;
    keys.push(k("lshift", 4, 0, 0.0, r4, 2.25, 1.0, 0xE1, Some(56), "Shift", None, None, KeyPalette::Modifier));
    let row4_letters: [(&str, u32, u16, &str, Option<&str>); 10] = [
        ("z", 0x1D, 6, "Z", None),
        ("x", 0x1B, 7, "X", None),
        ("c", 0x06, 8, "C", None),
        ("v", 0x19, 9, "V", None),
        ("b", 0x05, 11, "B", None),
        ("n", 0x11, 45, "N", None),
        ("m", 0x10, 46, "M", None),
        ("comma", 0x36, 43, ",", Some("<")),
        ("dot", 0x37, 47, ".", Some(">")),
        ("slash", 0x38, 44, "/", Some("?")),
    ];
    for (idx, (id, usage, kc, lbl, sub)) in row4_letters.iter().enumerate() {
        keys.push(k(id, 4, (idx + 1) as u8, 2.25 + idx as f32, r4, 1.0, 1.0, *usage, Some(*kc), lbl, *sub, None, KeyPalette::Alphanumeric));
    }
    keys.push(k("rshift", 4, 11, 12.25, r4, 1.75, 1.0, 0xE5, Some(60), "Shift", None, None, KeyPalette::Modifier));
    keys.push(k("up", 4, 12, 14.25, r4, 1.0, 1.0, 0x52, Some(126), "↑", None, Some("LED+"), KeyPalette::Modifier));
    keys.push(k("kp_1", 4, 13, 16.5, r4, 1.0, 1.0, 0x59, Some(83), "1", Some("End"), None, KeyPalette::Alphanumeric));
    keys.push(k("kp_2", 4, 14, 17.5, r4, 1.0, 1.0, 0x5A, Some(84), "2", None, None, KeyPalette::Alphanumeric));
    keys.push(k("kp_3", 4, 15, 18.5, r4, 1.0, 1.0, 0x5B, Some(85), "3", Some("PgDn"), None, KeyPalette::Alphanumeric));
    keys.push(k("kp_enter", 4, 16, 19.5, r4, 1.0, 2.0, 0x58, Some(76), "Enter", None, None, KeyPalette::AccentOrange));

    // Row 5 (y = 5.25, 12 keys): LCtrl LOpt LCmd Space RCmd Fn RCtrl + Left Down Right + Num0 Num.
    let r5 = 5.25;
    keys.push(k("lctrl", 5, 0, 0.0, r5, 1.25, 1.0, 0xE0, Some(59), "Ctrl", None, None, KeyPalette::Modifier));
    keys.push(k("lopt", 5, 1, 1.25, r5, 1.25, 1.0, 0xE2, Some(58), "Opt", Some("Win"), Some("Lock"), KeyPalette::Modifier));
    keys.push(k("lcmd", 5, 2, 2.5, r5, 1.25, 1.0, 0xE3, Some(55), "Cmd", Some("Alt"), None, KeyPalette::Modifier));
    keys.push(k("space", 5, 3, 3.75, r5, 6.25, 1.0, 0x2C, Some(49), "Space", None, None, KeyPalette::Alphanumeric));
    keys.push(k("rcmd", 5, 4, 10.0, r5, 1.0, 1.0, 0xE7, Some(54), "Cmd", Some("Alt"), None, KeyPalette::Modifier));
    keys.push(PhysicalKeySpec {
        id: "fn".to_string(),
        row: 5,
        col: 5,
        x_u: 11.0,
        y_u: r5,
        width_u: 1.0,
        height_u: 1.0,
        usage_page: 0xFF00,
        usage_id: 0x0003,
        mac_keycode: Some(63),
        label: "Fn".to_string(),
        sub_label: None,
        fn_label: Some("Layer".to_string()),
        palette: KeyPalette::DarkControl,
        is_fn_physical: true,
    });
    keys.push(k("rctrl", 5, 6, 12.0, r5, 1.0, 1.0, 0xE4, Some(62), "Ctrl", None, None, KeyPalette::Modifier));
    keys.push(k("left", 5, 7, 13.25, r5, 1.0, 1.0, 0x50, Some(123), "←", None, Some("Mode-"), KeyPalette::Modifier));
    keys.push(k("down", 5, 8, 14.25, r5, 1.0, 1.0, 0x51, Some(125), "↓", None, Some("LED-"), KeyPalette::Modifier));
    keys.push(k("right", 5, 9, 15.25, r5, 1.0, 1.0, 0x4F, Some(124), "→", None, Some("Mode+"), KeyPalette::Modifier));
    keys.push(k("kp_0", 5, 10, 16.5, r5, 2.0, 1.0, 0x62, Some(82), "0", Some("Ins"), None, KeyPalette::Alphanumeric));
    keys.push(k("kp_dot", 5, 11, 18.5, r5, 1.0, 1.0, 0x63, Some(65), ".", Some("Del"), None, KeyPalette::Alphanumeric));

    keys
}

pub fn fn_combos_guide() -> Vec<FnComboGuide> {
    vec![
        FnComboGuide {
            combo: "Fn + 1 / 2 / 3".into(),
            category: "Kết nối Bluetooth".into(),
            description: "Nhấn giữ 3 giây để ghép nối kênh Bluetooth 1–3; nhấn ngắn để chuyển nhanh thiết bị.".into(),
        },
        FnComboGuide {
            combo: "Fn + 4".into(),
            category: "Kết nối 2.4 GHz".into(),
            description: "Chuyển sang đầu thu 2.4 GHz (nhấn giữ để ghép đôi lại đầu thu).".into(),
        },
        FnComboGuide {
            combo: "Fn + F1 / F2".into(),
            category: "Màn hình".into(),
            description: "Giảm / Tăng độ sáng màn hình (khi bật chế độ Media mặc định).".into(),
        },
        FnComboGuide {
            combo: "Fn + F3 / F4 / F5 / F6".into(),
            category: "Hệ thống macOS".into(),
            description: "Mission Control / Spotlight Search / Chụp màn hình / Launchpad.".into(),
        },
        FnComboGuide {
            combo: "Fn + F7 / F8 / F9".into(),
            category: "Nhạc & Video".into(),
            description: "Bài trước / Phát - Tạm dừng / Bài tiếp theo.".into(),
        },
        FnComboGuide {
            combo: "Fn + F10 / F11 / F12".into(),
            category: "Âm thanh".into(),
            description: "Tắt tiếng / Giảm âm lượng / Tăng âm lượng (hoặc xoay núm phải).".into(),
        },
        FnComboGuide {
            combo: "Fn + ↑ / ↓".into(),
            category: "Đèn nền trắng".into(),
            description: "Tăng / Giảm độ sáng đèn nền đơn sắc trắng của Block 98.".into(),
        },
        FnComboGuide {
            combo: "Fn + ← / →".into(),
            category: "Hiệu ứng LED".into(),
            description: "Chuyển qua lại giữa 14 hiệu ứng đèn nền tích hợp sẵn trên phần cứng.".into(),
        },
        FnComboGuide {
            combo: "Fn + Backspace".into(),
            category: "Chỉnh sửa".into(),
            description: "Hoạt động như phím Delete (xoá ký tự phía trước).".into(),
        },
        FnComboGuide {
            combo: "Fn + Win / Opt".into(),
            category: "Khóa phím".into(),
            description: "Khóa / Mở khóa phím Windows khi dùng ở chế độ Windows.".into(),
        },
    ]
}

pub fn standard_key_catalog() -> Vec<StandardKeyOption> {
    let mut list = Vec::new();
    for key in block98_layout() {
        if key.usage_page == 0x07 {
            let category = match key.row {
                0 => "Hàng phím chức năng (F1–F12 / Điều hướng)",
                5 => "Phím bổ trợ & Điều hướng",
                _ if key.x_u >= 16.0 => "Cụm phím số (Numpad)",
                _ => "Phím gõ & Soạn thảo",
            };
            let mut kw = key.label.clone();
            if let Some(sub) = &key.sub_label {
                kw.push(' ');
                kw.push_str(sub);
            }
            if let Some(fnl) = &key.fn_label {
                kw.push(' ');
                kw.push_str(fnl);
            }
            match key.id.as_str() {
                "pgup" => kw.push_str(" page up"),
                "pgdn" => kw.push_str(" page down"),
                "del" => kw.push_str(" delete"),
                "caps" => kw.push_str(" caps lock"),
                _ => {}
            }
            list.push(StandardKeyOption {
                label: key.label,
                category: category.to_string(),
                usage_page: key.usage_page,
                usage_id: key.usage_id,
                mac_keycode: key.mac_keycode,
                system_action: None,
                keywords: kw,
            });
        }
    }

    let macos_actions: [(&str, &str, &str, &str); 6] = [
        (
            "App Exposé",
            "macOS / Điều hướng",
            "app_expose",
            "app expose application windows cua so ung dung hien tai dock front",
        ),
        (
            "Hiện Màn hình nền (Show Desktop)",
            "macOS / Điều hướng",
            "show_desktop",
            "show desktop expose_desktop man hinh nen hide windows",
        ),
        (
            "Spotlight Search",
            "macOS / Điều hướng",
            "spotlight",
            "spotlight search tim kiem cmd space",
        ),
        (
            "Mở Apps / Launchpad",
            "macOS / Điều hướng",
            "launchpad",
            "launchpad apps application drawer ung dung",
        ),
        (
            "Khóa màn hình Mac",
            "macOS / Hệ thống",
            "lock_screen",
            "lock screen khoa man hinh ctrl cmd q sleep",
        ),
        (
            "Chụp vùng màn hình",
            "macOS / Hệ thống",
            "screenshot_selection",
            "screenshot capture chup man hinh cmd shift 4",
        ),
    ];
    for (lbl, cat, sys_act, kw) in macos_actions {
        list.push(StandardKeyOption {
            label: lbl.to_string(),
            category: cat.to_string(),
            usage_page: 0xFFFF,
            usage_id: 0,
            mac_keycode: None,
            system_action: Some(sys_act.to_string()),
            keywords: kw.to_string(),
        });
    }

    let extras: [(&str, &str, u32, u32, Option<u16>, &str); 13] = [
        ("Tăng âm lượng", "Đa phương tiện (Consumer)", 0x0C, 0x00E9, None, "volume up am luong"),
        ("Giảm âm lượng", "Đa phương tiện (Consumer)", 0x0C, 0x00EA, None, "volume down am luong"),
        ("Tắt / Bật tiếng", "Đa phương tiện (Consumer)", 0x0C, 0x00E2, None, "mute unmute tat tieng"),
        ("Phát / Tạm dừng", "Đa phương tiện (Consumer)", 0x0C, 0x00CD, None, "play pause nhac media"),
        ("Bài tiếp theo", "Đa phương tiện (Consumer)", 0x0C, 0x00B5, None, "next track"),
        ("Bài trước", "Đa phương tiện (Consumer)", 0x0C, 0x00B6, None, "previous track"),
        ("Độ sáng màn hình +", "macOS / Apple", 0xFF01, 0x0020, None, "brightness up do sang"),
        ("Độ sáng màn hình -", "macOS / Apple", 0xFF01, 0x0021, None, "brightness down do sang"),
        ("Mission Control", "macOS / Apple", 0xFF01, 0x0010, None, "mission control expose_all tat ca cua so spaces"),
        ("Launchpad (HID)", "macOS / Apple", 0xFF01, 0x0004, None, "launchpad hid apps"),
        ("Insert", "Điều hướng mở rộng", 0x07, 0x49, Some(114), "insert help"),
        ("End", "Điều hướng mở rộng", 0x07, 0x4D, Some(119), "end"),
        ("Print Screen", "Điều hướng mở rộng", 0x07, 0x46, None, "print screen prtsc"),
    ];
    for (lbl, cat, up, uid, kc, kw) in extras {
        list.push(StandardKeyOption {
            label: lbl.to_string(),
            category: cat.to_string(),
            usage_page: up,
            usage_id: uid,
            mac_keycode: kc,
            system_action: None,
            keywords: kw.to_string(),
        });
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn layout_has_exact_98_unique_keys() {
        let keys = block98_layout();
        assert_eq!(keys.len(), 98);
        let ids: HashSet<_> = keys.iter().map(|k| k.id.as_str()).collect();
        assert_eq!(ids.len(), 98);
    }

    #[test]
    fn catalog_includes_app_expose_and_macos_actions() {
        let catalog = standard_key_catalog();
        let app_expose = catalog
            .iter()
            .find(|item| item.system_action.as_deref() == Some("app_expose"))
            .expect("app_expose missing from standard_key_catalog");
        assert_eq!(app_expose.label, "App Exposé");
        assert!(app_expose.keywords.contains("app expose"));
        assert!(catalog.iter().any(|item| item.system_action.as_deref() == Some("show_desktop")));
        assert!(catalog.iter().any(|item| item.usage_page == 0xFF01 && item.usage_id == 0x0010));
    }
}
