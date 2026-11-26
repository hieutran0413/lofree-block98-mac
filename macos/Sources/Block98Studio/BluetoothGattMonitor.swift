@preconcurrency import CoreBluetooth
import Foundation

/// Connects to an already-paired `Block98@Lofree` BLE peripheral via CoreBluetooth,
/// reads Battery Service (`0x180F`/`0x2A19`), Device Information (`0x180A`), and
/// enumerates all exposed GATT services/characteristics for hardware diagnostics.
@MainActor
final class BluetoothGattMonitor: NSObject {
    nonisolated private static let batteryService = CBUUID(string: "180F")
    nonisolated private static let deviceInfoService = CBUUID(string: "180A")
    nonisolated private static let hidService = CBUUID(string: "1812")
    nonisolated private static let batteryLevelChar = CBUUID(string: "2A19")

    private var central: CBCentralManager?
    private var trackedPeripheral: CBPeripheral?
    private var isMonitoring = false
    private var serviceMap: [String: [String]] = [:]
    private var telemetry = BleTelemetryDTO()
    private let onUpdate: @MainActor (BleTelemetryDTO) -> Void

    init(onUpdate: @escaping @MainActor (BleTelemetryDTO) -> Void) {
        self.onUpdate = onUpdate
        super.init()
    }

    func start() {
        isMonitoring = true
        if central == nil {
            central = CBCentralManager(delegate: self, queue: .main, options: [
                CBCentralManagerOptionShowPowerAlertKey: false
            ])
        } else {
            refresh()
        }
    }

    func refresh() {
        guard isMonitoring, let central else { return }
        guard central.state == .poweredOn else {
            telemetry.stateDescription = stateLabel(central.state)
            onUpdate(telemetry)
            return
        }

        let connected = central.retrieveConnectedPeripherals(withServices: [
            Self.batteryService,
            Self.hidService,
            Self.deviceInfoService
        ])

        let matched = connected.first(where: { p in
            let n = (p.name ?? "").lowercased()
            return n.contains("block98") || n.contains("lofree")
        })

        guard let peripheral = matched else {
            trackedPeripheral = nil
            telemetry.stateDescription = "Không thấy Block98 đang kết nối BLE"
            onUpdate(telemetry)
            return
        }

        if trackedPeripheral?.identifier != peripheral.identifier {
            if let old = trackedPeripheral {
                central.cancelPeripheralConnection(old)
            }
            serviceMap.removeAll()
            trackedPeripheral = peripheral
            peripheral.delegate = self
        }

        if peripheral.state != .connected {
            telemetry.stateDescription = "Đang kết nối GATT với \(peripheral.name ?? "Block98")..."
            onUpdate(telemetry)
            central.connect(peripheral, options: nil)
        } else {
            telemetry.stateDescription = "Đang đọc dịch vụ BLE GATT..."
            onUpdate(telemetry)
            peripheral.discoverServices(nil)
        }
    }

    func stop() {
        isMonitoring = false
        if let p = trackedPeripheral {
            central?.cancelPeripheralConnection(p)
        }
        trackedPeripheral = nil
    }

    private func stateLabel(_ state: CBManagerState) -> String {
        switch state {
        case .poweredOn: return "Bluetooth sẵn sàng"
        case .poweredOff: return "Bluetooth đang tắt"
        case .unauthorized: return "Chưa cấp quyền Bluetooth cho ứng dụng"
        case .unsupported: return "Máy không hỗ trợ BLE"
        case .resetting: return "Đang khởi động lại Bluetooth..."
        default: return "Đang kiểm tra Bluetooth..."
        }
    }

    private func friendlyServiceName(_ uuid: CBUUID) -> String {
        switch uuid.uuidString.uppercased() {
        case "180F": return "Battery Service (0x180F)"
        case "180A": return "Device Information (0x180A)"
        case "1812": return "HID over GATT (0x1812)"
        case "1800": return "Generic Access (0x1800)"
        case "1801": return "Generic Attribute (0x1801)"
        default: return "Custom / Vendor (\(uuid.uuidString))"
        }
    }

    private func rebuildServiceList() {
        telemetry.discoveredServices = serviceMap.keys.sorted().map { uuidStr in
            BleGattServiceDTO(
                uuid: uuidStr,
                name: friendlyServiceName(CBUUID(string: uuidStr)),
                characteristics: serviceMap[uuidStr] ?? []
            )
        }
        telemetry.lastUpdated = Date()
        onUpdate(telemetry)
    }
}

extension BluetoothGattMonitor: CBCentralManagerDelegate {
    nonisolated func centralManagerDidUpdateState(_ central: CBCentralManager) {
        Task { @MainActor [weak self] in
            self?.refresh()
        }
    }

    nonisolated func centralManager(_ central: CBCentralManager, didConnect peripheral: CBPeripheral) {
        Task { @MainActor [weak self] in
            guard let self, self.isMonitoring else { return }
            peripheral.delegate = self
            self.telemetry.stateDescription = "Đã kết nối BLE GATT"
            self.onUpdate(self.telemetry)
            peripheral.discoverServices(nil)
        }
    }

    nonisolated func centralManager(
        _ central: CBCentralManager,
        didDisconnectPeripheral peripheral: CBPeripheral,
        error: Error?
    ) {
        Task { @MainActor [weak self] in
            guard let self else { return }
            if self.trackedPeripheral?.identifier == peripheral.identifier {
                self.trackedPeripheral = nil
                self.telemetry.stateDescription = "Bluetooth đã ngắt kết nối"
                self.onUpdate(self.telemetry)
            }
        }
    }
}

extension BluetoothGattMonitor: CBPeripheralDelegate {
    nonisolated func peripheral(_ peripheral: CBPeripheral, didDiscoverServices error: Error?) {
        guard error == nil, let services = peripheral.services else { return }
        for svc in services {
            let svcUuid = svc.uuid.uuidString
            Task { @MainActor [weak self] in
                guard let self else { return }
                if self.serviceMap[svcUuid] == nil {
                    self.serviceMap[svcUuid] = []
                }
                self.rebuildServiceList()
            }
            peripheral.discoverCharacteristics(nil, for: svc)
        }
    }

    nonisolated func peripheral(
        _ peripheral: CBPeripheral,
        didDiscoverCharacteristicsFor service: CBService,
        error: Error?
    ) {
        guard error == nil, let chars = service.characteristics else { return }
        let svcUuid = service.uuid.uuidString
        let charNames = chars.map { $0.uuid.uuidString }
        Task { @MainActor [weak self] in
            guard let self else { return }
            self.serviceMap[svcUuid] = charNames
            let hasBatterySvc = self.serviceMap.keys.contains { $0.uppercased() == "180F" }
            if !hasBatterySvc && self.telemetry.batteryPercent == nil {
                self.telemetry.stateDescription = "Đã đọc BLE GATT (thiết bị không phát dịch vụ pin 0x180F)"
            }
            self.rebuildServiceList()
        }

        for char in chars {
            let u = char.uuid.uuidString.uppercased()
            if u == "2A19" || u == "2A29" || u == "2A24" || u == "2A26" || u == "2A27" || u == "2A28" || u == "2A50" {
                if char.properties.contains(.read) {
                    peripheral.readValue(for: char)
                }
                if u == "2A19" && char.properties.contains(.notify) {
                    peripheral.setNotifyValue(true, for: char)
                }
            }
        }
    }

    nonisolated func peripheral(
        _ peripheral: CBPeripheral,
        didUpdateValueFor characteristic: CBCharacteristic,
        error: Error?
    ) {
        guard error == nil, let data = characteristic.value else { return }
        let uuid = characteristic.uuid.uuidString.uppercased()
        Task { @MainActor [weak self] in
            guard let self, self.isMonitoring else { return }
            switch uuid {
            case "2A19":
                if let byte = data.first, (0...100).contains(byte) {
                    self.telemetry.batteryPercent = Int(byte)
                    self.telemetry.stateDescription = "BLE GATT hoạt động (\(byte)%)"
                }
            case "2A29":
                self.telemetry.manufacturerName = String(data: data, encoding: .utf8)
            case "2A24":
                self.telemetry.modelNumber = String(data: data, encoding: .utf8)
            case "2A26":
                self.telemetry.firmwareRevision = String(data: data, encoding: .utf8)
            case "2A27":
                self.telemetry.hardwareRevision = String(data: data, encoding: .utf8)
            case "2A28":
                if self.telemetry.firmwareRevision == nil {
                    self.telemetry.firmwareRevision = String(data: data, encoding: .utf8)
                }
            default:
                break
            }
            self.telemetry.lastUpdated = Date()
            self.onUpdate(self.telemetry)
        }
    }
}
