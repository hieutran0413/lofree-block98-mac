# Lofree Block 98 Studio (macOS Driver — Rust + SwiftUI/AppKit)

Driver macOS, công cụ CLI và ứng dụng desktop phong cách **Logitech Options+** cho bàn phím cơ **Lofree Block 98 (OE918)** qua **Bluetooth Low Energy**, **USB có dây**, và sẵn sàng cho **2.4 GHz**.

## Phát hiện phần cứng thực tế (`Block98@Lofree`)

- **Bluetooth LE**: `Manufacturer = BEKEN`, `VID:PID = 0x05AC:0x024F`, `Version = 0x0251` (`v2.51`). Mở chuẩn HID over GATT (`Keyboard`, `NKRO`, `Consumer`, `System Control`, `Mouse`) và BLE GATT `Device Information (0x180A)` (`2A29`, `2A28`, `2A50`); firmware hiện không phát dịch vụ pin `0x180F`.
- **USB có dây**: `Manufacturer = Compx`, `VID:PID = 0x05AC:0x024F`, `Version = 0x0251`. Có interface `0xFF02 / 0x0002` (Report ID `0x08`), nhưng qua kiểm tra phần cứng lẫn giải mã nhị phân ([REVERSE_ENGINEERING.md](REVERSE_ENGINEERING.md)), firmware gốc dòng `CX53710` chỉ dùng `0x0D` để vào USB bootloader và trả về trạng thái `0x01` cho mọi lệnh đọc/ghi keymap lúc đang chạy.
- Vì vậy, driver này triển khai tùy biến phím trực tiếp trên macOS nhưng **cô lập riêng cho `Block98@Lofree`** (không ảnh hưởng bàn phím MacBook tích hợp):
  1. **Mức HID Kernel (`IOHIDEventSystemClient` / `IOHIDServiceClientSetProperty`)**: `HIDFKeyMode` (F1–F12 chuẩn vs Media), `UserKeyMapping` (remap phím 1:1, `Mission Control`, đảo Alt/Win ↔ Option/Command, khóa phím), và `CapsLockDelayOverride`.
  2. **Smart Actions, Macro & macOS System Engine (`IOHIDDevice` + `CGEventTap` + Dock)**: theo dõi luồng gõ phím riêng của `Block98@Lofree` để kích hoạt **App Exposé**, **Show Desktop**, **Spotlight**, **Lock Screen**, **Chụp màn hình**, chuỗi Macro nhiều bước, chèn văn bản, mở ứng dụng/URL và tự chuyển hồ sơ theo ứng dụng đang mở; đóng cửa sổ chính vẫn chạy nền trên Menu Bar.

## Kiến trúc

- `rust/crates/block98-protocol`: Sơ đồ 98 phím vật lý OE918, bộ giải mã HID Report Descriptor, codec kiểm tra Compx Report `0x08`, bộ biên dịch hồ sơ `UserKeyMapping`.
- `rust/crates/block98-hid`: Lớp `IOKit` + `CoreFoundation` + `CoreGraphics` macOS, quản lý quyền Input Monitoring / Accessibility, lưu cấu hình tại `~/Library/Application Support/LofreeBlock98Studio/config.json`.
- `rust/crates/block98-ffi`: C ABI tĩnh (`libblock98_ffi.a`) cho Swift.
- `rust/crates/block98-cli`: CLI chẩn đoán & điều khiển (`list`, `info`, `probe`, `fkey`, `clear-remaps`, `permissions`).
- `macos/`: Ứng dụng SwiftUI/AppKit (`Block98Studio`) + Menu Bar (`MenuBarExtra`) + CoreBluetooth GATT monitor (`0x180F`/`0x180A`).

## Build, Test & Đóng gói

```bash
cd rust && cargo test --workspace
./scripts/build_app.sh
cd macos && swift test
open dist/Block98Studio.app
```
