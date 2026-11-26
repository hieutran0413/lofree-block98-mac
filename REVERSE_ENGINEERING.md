# Reverse Engineering Notes: Lofree Block 98 (`OE918`) & Compx `CX53710`

## 1. Quan sát trực tiếp trên phần cứng `Block98@Lofree` (`OE918`, FW `v2.51`)

- **USB có dây (`Manufacturer: Compx`)**:
  - `VID = 0x05AC`, `PID = 0x024F`, `VersionNumber = 0x0251` (`v2.51`)
  - Mở 3 HID interface:
    1. `0x01:0x06` (Standard Keyboard)
    2. `0x01:0x02` (Mouse / Pointer)
    3. `0xFF02:0x0002` (Vendor interface, Report Descriptor **106 byte**, chứa `Report ID 0x08` 16 byte In/Out, cùng Consumer Control `0x03`, System Control `0x02`, NKRO `0x04`)
  - Khi gửi toàn bộ các opcode an toàn (read-only) `0x00..0x2F` qua `Report 0x08`, tất cả đều trả về 17 byte với `byte[2] == 0x01` (từ chối/lỗi). `GetFeature 0x08` trả về `08 00 ... 00`.
- **Bluetooth Low Energy (`Manufacturer: BEKEN`)**:
  - `Address: d0-a4-5d-49-ea-1a`, `VID = 0x05AC`, `PID = 0x024F`, `VersionNumber = 0x0251`
  - Chỉ expose chuẩn HOGP (`0x1812`) và Device Information (`0x180A`, characteristics `2A29`, `2A28`, `2A50`). Không có service `0xFF02` vendor và không có GATT Battery Service `0x180F`.

---

## 2. Giải mã nhị phân Firmware tham chiếu `CompxUpgradeBinFile.bin` (`OE915_V2.52_CX53710`)

Firmware tham chiếu cùng dòng **Compx CX53710** (`OE915_V2.52_CX53710`, payload `140,144` byte nạp tại địa chỉ `0x2000..0x24370`, ARM7TDMI/Thumb) chứa **y nguyên descriptor vendor 106 byte** tại `0x22819..0x22883` (`06 02 ff 09 02 a1 01 85 08 ... c0`).

### 2.1. Bộ xử lý USB `SET_REPORT` & `Report 0x08` (`0x17fb2` -> `0x11870` -> `0x1c4e0`)

1. Đường nhận USB EP0 `SET_REPORT` (`0x17fb2..0x17fd8`) chỉ chấp nhận gói `Report ID == 0x08` có độ dài `0x11` (17 byte) và copy vào RX buffer `0x0040123d` qua hàm `0x11870`.
2. Hàm xử lý trung tâm `0x1c4e0..0x1c610`:
   - Kiểm tra `rx[0] == 0x08` và checksum 17 byte `0x55` qua hàm `0x1cb58`. Nếu sai, nhảy thẳng tới `0x1c5ac` ghi **`tx[2] = 0x01`**.
   - Khởi tạo mã trạng thái mặc định `r7 = 1` (`0x1c4e4: movs r7, #1`), đọc `rx[1]` (opcode lệnh tại `0x1c568`), và kiểm tra toàn bộ nhánh lệnh (`0x1c56a..0x1c5aa`):
     - `opcode <= 0x0B`: nhảy thẳng `0x1c5ac` -> **`tx[2] = 0x01`** (từ chối).
     - `0x0C..0x10`: **duy nhất `0x0D`** được xử lý -> gọi `0x1b7d4` (`enter_update_mode`: xóa Selector 1 Sector A, ghi marker 8 byte `12 34 56 78 9A BC D1 <cksum>` tại word `0x807C` và reset vào USB bootloader `3554:F800`). Các mã `0x0C, 0x0E, 0x0F, 0x10, 0x11` đều trả về `tx[2] = 0x01`.
     - `0xB2`: nếu `rx[5] == 0`, trả `tx[5] = 1, tx[6] = 0xD1`.
     - `0xF0`: gọi `0x1c66c` — chỉ nhận `rx[5] == 0x83`, ghi 2 byte `rx[6..7]` vào đầu struct cài đặt `0x00401204[0..1]` và gọi `0x22038` lưu vào flash cài đặt (Selector 1). Không liên quan keymap.
     - `0xF1`: nếu `rx[5] == 0x83`, đọc lại 2 byte từ `0x00401260 + 0x15/0x16` (`r7 = 0`).
     - **Mọi opcode khác** (`0x00..0x0C`, `0x0E..0xB1`, `0xB3..0xEF`, `0xF2..0xFF`): nhảy thẳng tới `0x1c5ac`, ghi **`tx[2] = 0x01`**, tính lại checksum `tx[16]` qua `0x15ea4` và gửi phản hồi 17 byte (`0x1fab0`).
3. `GET_REPORT` cho `Report 0x08` (`0x18016..0x18024`) chỉ copy 8 byte từ vùng `0x00400258` — khớp với giá trị `08 00 ... 00` đo được trên Block 98 thật.

### 2.2. Nơi lưu Keymap & khóa ghi Flash trên chip

- **Keymap nằm cứng trong Code Flash (Selector 0)**:
  - 4 bảng 4-byte/phím đặt cố định trong phân vùng code (`0x22cc0`, `0x22ed0`, `0x230e0`, `0x232f0` cho Win, Win+Fn, Mac, Mac+Fn) — được đọc bởi `0x196cc`, `0x19710`, `0x1e936..0x1e93a`.
- **Khóa bảo vệ ghi Selector 0 ngay khi khởi động**:
  - Bộ điều khiển flash tại `0x00803000` chia 2 vùng: Selector 0 (application flash) và Selector 1 (2 sector 512 byte cài đặt: `0x8000` Sector A và `0x8080` Sector B).
  - Ngay đầu `main()` (`0x1d854`), firmware gọi `0x1938c(5)` (`0x1d862`) để ghi **`0xE0`** vào thanh ghi `0x00803024` (`flash_ctrl + 0x24`), bật khóa ghi vùng application flash, đồng thời trình driver `0x19868` chặn ghi dưới word `0x800` (bootloader).
- **Vùng Selector 1 (`0x8000` / `0x8080`) không chứa keymap**:
  - Hàm ghi cấu hình `0x22038` chỉ ghi bản ghi 28 byte (`0x1C` byte tại `0x00401204`: đèn nền, màu cạnh, độ sáng, trạng thái hệ điều hành, 2 byte `0xF0`...), không chứa bảng map phím.
- **Code I²C EEPROM bị vô hiệu hóa**:
  - Trong `0x19710` có lời gọi `0x17764` (đọc EEPROM) và `0x177d8` (ghi EEPROM), nhưng cả hai hàm đều kiểm tra byte cờ `0x0040041c` ngay đầu hàm. Toàn bộ firmware **chỉ có đúng 2 tham chiếu đọc tới `0x0040041c`** (`0x177b4`, `0x17840`), không có nơi nào ghi khác `0` -> luôn trả về `0` (không dùng EEPROM ngoài).

---

## 3. Tại sao hiện không ghi được vào chip Block 98 (`OE918`)?

1. **Firmware gốc `CX53710` (`v2.51` / `v2.52`) không có giao thức remap qua USB/BLE**: khác với dòng mới `CX53730` (Flow Lite `OE921`/`OE922` dùng Lofree Key Mapper), firmware gốc của `CX53710` hoàn toàn không có lệnh HID để ghi hay đọc keymap lúc đang chạy.
2. **Cách duy nhất để ghi vào chip trên kiến trúc `CX53710`** (giống cách `vsydorenko91/lofree-flow-via` làm cho Flow84 `OE915`) là:
   - Phải có **file firmware gốc đúng mã `OE918`** (Lofree Block 98) để patch mã ARM Thumb + descriptor USB + tận dụng 476 byte trống trong Sector A (`0x8000`), rồi nạp toàn bộ qua bootloader `3554:F800` (lệnh `0x08 0x0D` -> `0xB0`/`0xB1`).
3. **Không có bootloader read-back & rủi ro brick nếu nạp nhầm firmware**:
   - USB bootloader (`3554:F800`) chỉ có `0xB0` (xóa toàn vùng `[0x2000, 0x27e00)`) và `0xB1` (nạp 32 byte/gói), **không có lệnh đọc/dump flash qua USB**.
   - Lofree **không phát hành công khai** firmware `OE918` (`ComUsbUpgradeFile`) hay hỗ trợ `OE918` trong Lofree Key Mapper / Lofree Hub.
   - **Tuyệt đối không nạp** firmware `OE915` (Flow84) lên `OE918` (Block 98) vì bootloader xóa `[0x2000..0x27e00)` không kiểm tra ma trận phím/màn hình/2 núm xoay của Block 98 và không có nút cứng vào bootloader — sai mã ma trận USB sẽ mất khả năng recovery qua USB.

## 4. Điều kiện cần nếu muốn làm Firmware Mod cho Block 98 sau này

- **Xin gói firmware gốc `OE918` (`ComUsbUpgradeFile` / updater Windows)** từ hỗ trợ Lofree (`support@lofree.co`), **hoặc**
- **Dump phần cứng trực tiếp trên PCB** (qua chân debug/SPI flash trên bo mạch `2AC59-OE918`, nếu chip Beken không khóa read-out).
- Khi đã có đúng dump/binary `OE918`, có thể áp dụng đúng kỹ thuật patch Thumb + Sector A journal để biến Block 98 thành bàn phím lưu keymap trực tiếp trên chip (thậm chí hỗ trợ VIA/WebHID).
