//! Compx 17-byte Report-8 codec and safe read-only probe helpers.
//!
//! Over USB, Lofree Block98 (OE918, VersionNumber 0x0251) exposes `UsagePage 0xFF02 / Usage 0x0002`
//! with a 17-byte Report ID `0x08` interface, matching the Compx CX53710 era bootloader/probe
//! transport. Stock OE918 v2.51 firmware returns status `0x01` (unsupported) for runtime flash
//! commands (`0x03`, `0x04`, `0x08`, `0x12`), so this module exposes strictly read-only probe
//! packets and response verification—never issuing flash-write or bootloader-entry opcodes.

use serde::{Deserialize, Serialize};

pub const COMPX_REPORT_ID: u8 = 0x08;
pub const COMPX_PACKET_LEN: usize = 17;
pub const COMPX_CHECKSUM_TARGET: u8 = 0x55;
pub const COMPX_KEYBOARD_FLAG: u8 = 0x80;

pub const LOFREE_VID_APPLE_COMPAT: u16 = 0x05AC;
pub const LOFREE_PID_APPLE_COMPAT: u16 = 0x024F;
pub const BLOCK98_VERSION_NUMBER: u16 = 0x0251;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum CompxCommand {
    Identity = 0x01,
    DriverStatus = 0x02,
    Online = 0x03,
    Battery = 0x04,
    ReadFlash = 0x08,
    CurrentProfile = 0x0E,
    DeviceVersion = 0x12,
    DongleVersion = 0x1D,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompxProbeReport {
    pub command: u8,
    pub command_name: String,
    pub tx_hex: String,
    pub rx_hex: Option<String>,
    pub status: Option<u8>,
    pub supported: bool,
    pub note: String,
}

pub fn compx_checksum(bytes_16: &[u8]) -> u8 {
    let sum = bytes_16
        .iter()
        .take(16)
        .fold(0u8, |acc, &b| acc.wrapping_add(b));
    COMPX_CHECKSUM_TARGET.wrapping_sub(sum)
}

pub fn build_read_command(command: CompxCommand) -> [u8; COMPX_PACKET_LEN] {
    let mut pkt = [0u8; COMPX_PACKET_LEN];
    pkt[0] = COMPX_REPORT_ID;
    pkt[1] = command as u8;
    pkt[5] = COMPX_KEYBOARD_FLAG;
    pkt[16] = compx_checksum(&pkt[..16]);
    pkt
}

pub fn build_read_flash_command(address: u16, len: u8) -> [u8; COMPX_PACKET_LEN] {
    let clamped_len = len.clamp(1, 10);
    let mut pkt = [0u8; COMPX_PACKET_LEN];
    pkt[0] = COMPX_REPORT_ID;
    pkt[1] = CompxCommand::ReadFlash as u8;
    pkt[3] = (address >> 8) as u8;
    pkt[4] = (address & 0xFF) as u8;
    pkt[5] = COMPX_KEYBOARD_FLAG | clamped_len;
    pkt[16] = compx_checksum(&pkt[..16]);
    pkt
}

pub fn verify_compx_packet(pkt: &[u8]) -> bool {
    if pkt.len() != COMPX_PACKET_LEN || pkt[0] != COMPX_REPORT_ID {
        return false;
    }
    compx_checksum(&pkt[..16]) == pkt[16]
}

pub fn format_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_roundtrip_matches_observed_wire_vectors() {
        let online = build_read_command(CompxCommand::Online);
        assert_eq!(
            online,
            [0x08, 0x03, 0x00, 0x00, 0x00, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xCA]
        );
        assert!(verify_compx_packet(&online));

        let battery = build_read_command(CompxCommand::Battery);
        assert_eq!(
            battery,
            [0x08, 0x04, 0x00, 0x00, 0x00, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xC9]
        );
        assert!(verify_compx_packet(&battery));

        let version = build_read_command(CompxCommand::DeviceVersion);
        assert_eq!(
            version,
            [0x08, 0x12, 0x00, 0x00, 0x00, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xBB]
        );
        assert!(verify_compx_packet(&version));
    }

    #[test]
    fn flash_read_builds_expected_checksum() {
        let pkt = build_read_flash_command(8496, 6);
        assert_eq!(
            pkt,
            [0x08, 0x08, 0x00, 0x21, 0x30, 0x86, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x6E]
        );
    }
}
