import Foundation
import Testing
@testable import Block98Studio

@Suite("Block98 FFI Bridge Tests")
struct BridgeTests {
    @Test("Rust FFI loads exact 98-key Lofree Block98 layout")
    func layoutHas98Keys() {
        let layout = Block98Bridge.loadLayout()
        #expect(layout.count == 98)
        #expect(layout.contains(where: { $0.id == "esc" && $0.palette == .accentOrange }))
        #expect(layout.contains(where: { $0.id == "fn" && $0.is_fn_physical }))
    }

    @Test("Rust FFI loads standard catalog and Fn guide")
    func catalogsAreNonEmpty() {
        let catalog = Block98Bridge.loadStandardCatalog()
        let guide = Block98Bridge.loadFnGuide()
        #expect(catalog.count > 95)
        #expect(catalog.contains(where: { $0.system_action == "app_expose" && $0.label == "App Exposé" }))
        #expect(guide.count >= 10)
    }

    @Test("KeyActionDTO encodes and decodes cleanly")
    func actionSerializationRoundtrip() throws {
        let sample = KeyActionDTO.shortcutCombo(modifiers: ["cmd", "shift"], key_usage: 0x21, label: "⌘⇧4")
        let data = try JSONEncoder().encode(sample)
        let decoded = try JSONDecoder().decode(KeyActionDTO.self, from: data)
        #expect(decoded == sample)

        let sysSample = KeyActionDTO.systemAction(system_action: "app_expose", label: "App Exposé")
        let sysData = try JSONEncoder().encode(sysSample)
        let sysDecoded = try JSONDecoder().decode(KeyActionDTO.self, from: sysData)
        #expect(sysDecoded == sysSample)
    }

    @Test("Legacy config JSON without keep_driver_in_background decodes defaulting to true")
    func legacyConfigDecodesKeepDriverDefault() throws {
        let legacyJson = """
        {
          "active_profile_id": "default",
          "auto_switch_by_app": true,
          "smart_actions_enabled": false,
          "profiles": [],
          "macros": []
        }
        """
        let decoded = try JSONDecoder().decode(Block98ConfigDTO.self, from: Data(legacyJson.utf8))
        #expect(decoded.keep_driver_in_background == true)
    }

    @Test("Real HID device enumeration succeeds without crashing")
    func realDeviceEnumeration() async throws {
        let devices = try await Block98Bridge.listDevices()
        for d in devices {
            #expect(d.product.lowercased().contains("block98"))
        }
    }

    @Test("Sidebar consolidation keeps single active transport row")
    @MainActor
    func sidebarConsolidationDeduplicates() {
        let bt = Block98DeviceInfoDTO(
            id: "bt:1",
            product: "Block98@Lofree",
            manufacturer: "BEKEN",
            transport: .bluetoothLe,
            transport_label: "Bluetooth Low Energy",
            vendor_id: 0x05AC,
            product_id: 0x024F,
            version_number: 0x0251,
            location_id: 1,
            device_address: "d0-a4-5d-49-ea-1a",
            unique_id: nil,
            has_vendor_ff02: false,
            interfaces: []
        )
        let usb = Block98DeviceInfoDTO(
            id: "usb:2",
            product: "Block98@Lofree",
            manufacturer: "Compx",
            transport: .usbWired,
            transport_label: "USB Có dây",
            vendor_id: 0x05AC,
            product_id: 0x024F,
            version_number: 0x0251,
            location_id: 2,
            device_address: nil,
            unique_id: nil,
            has_vendor_ff02: true,
            interfaces: []
        )
        let collapsed = Block98Store.consolidatedDevices(from: [bt, usb], preferredActive: nil)
        #expect(collapsed.count == 1)
        #expect(collapsed.first?.id == "usb:2")
    }
}
