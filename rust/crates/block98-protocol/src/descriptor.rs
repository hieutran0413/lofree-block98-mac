//! USB/BLE HID Report Descriptor parser for hardware diagnostics.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HidCollectionSummary {
    pub usage_page: u32,
    pub usage: u32,
    pub usage_page_name: String,
    pub report_ids: Vec<u8>,
    pub has_input: bool,
    pub has_output: bool,
    pub has_feature: bool,
    pub is_vendor_defined: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DecodedReportDescriptor {
    pub byte_len: usize,
    pub raw_hex: String,
    pub collections: Vec<HidCollectionSummary>,
    pub has_vendor_collection: bool,
    pub has_compx_report_08: bool,
}

pub fn usage_page_label(page: u32) -> String {
    match page {
        0x01 => "Generic Desktop (0x01)".to_string(),
        0x07 => "Keyboard / Keypad (0x07)".to_string(),
        0x08 => "LEDs (0x08)".to_string(),
        0x09 => "Button (0x09)".to_string(),
        0x0C => "Consumer Control (0x0C)".to_string(),
        0xFF00..=0xFFFF => format!("Vendor Defined (0x{page:04X})"),
        other => format!("UsagePage 0x{other:04X}"),
    }
}

pub fn decode_report_descriptor(bytes: &[u8]) -> DecodedReportDescriptor {
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut current_usage_page = 0u32;
    let mut current_usage = 0u32;
    let mut active_col: Option<HidCollectionSummary> = None;
    let mut collections = Vec::new();
    let mut has_compx_report_08 = false;

    while i < bytes.len() {
        let prefix = bytes[i];
        // Long item (0xFE)
        if prefix == 0xFE {
            if i + 2 >= bytes.len() {
                break;
            }
            let dsize = bytes[i + 1] as usize;
            i = i.saturating_add(3 + dsize);
            continue;
        }

        let size = match prefix & 0x03 {
            0 => 0usize,
            1 => 1usize,
            2 => 2usize,
            _ => 4usize,
        };
        if i + 1 + size > bytes.len() {
            break;
        }
        let btype = (prefix >> 2) & 0x03;
        let btag = (prefix >> 4) & 0x0F;
        let mut val = 0u32;
        for j in 0..size {
            val |= (bytes[i + 1 + j] as u32) << (8 * j);
        }

        match (btype, btag) {
            // Global Usage Page
            (1, 0x0) => {
                current_usage_page = val;
            }
            // Global Report ID
            (1, 0x8) => {
                let report_id = val as u8;
                if let Some(col) = active_col.as_mut() {
                    if !col.report_ids.contains(&report_id) {
                        col.report_ids.push(report_id);
                    }
                    if col.usage_page == 0xFF02 && report_id == 0x08 {
                        has_compx_report_08 = true;
                    }
                }
            }
            // Local Usage
            (2, 0x0) => {
                if depth == 0 {
                    current_usage = val;
                }
            }
            // Main Collection
            (0, 0xA) => {
                if depth == 0 {
                    active_col = Some(HidCollectionSummary {
                        usage_page: current_usage_page,
                        usage: current_usage,
                        usage_page_name: usage_page_label(current_usage_page),
                        report_ids: Vec::new(),
                        has_input: false,
                        has_output: false,
                        has_feature: false,
                        is_vendor_defined: current_usage_page >= 0xFF00,
                    });
                }
                depth += 1;
            }
            // Main End Collection
            (0, 0xC) => {
                if depth > 0 {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(col) = active_col.take() {
                            collections.push(col);
                        }
                    }
                }
            }
            // Input
            (0, 0x8) => {
                if let Some(col) = active_col.as_mut() {
                    col.has_input = true;
                }
            }
            // Output
            (0, 0x9) => {
                if let Some(col) = active_col.as_mut() {
                    col.has_output = true;
                }
            }
            // Feature
            (0, 0xB) => {
                if let Some(col) = active_col.as_mut() {
                    col.has_feature = true;
                }
            }
            _ => {}
        }

        i += 1 + size;
    }

    if let Some(col) = active_col.take() {
        collections.push(col);
    }

    let has_vendor_collection = collections.iter().any(|c| c.is_vendor_defined);
    let raw_hex = bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join("");

    DecodedReportDescriptor {
        byte_len: bytes.len(),
        raw_hex,
        collections,
        has_vendor_collection,
        has_compx_report_08,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_ble_block98_descriptor_without_vendor_collection() {
        // Exact 227-byte descriptor observed on Block98@Lofree BLE
        let ble_hex = "05010906a1018501050719e029e7150025017501950881029501750881019505750826ff00050719002aff00810005ff0903750895018102950575010508190129059102950175039101c0050c0901a1018503150026140519002a1405751095018100c005010980a1018504198129832501950375018102950175058101c005010902a10185050901a1000509190129051500250195057501810295017503810105010930093116018026ff7f75109502810609381581257f750895018106050c0a380295018106c0c005010906a10185020507150025011900299f95a075018102c0";
        let bytes: Vec<u8> = (0..ble_hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&ble_hex[i..i + 2], 16).unwrap())
            .collect();
        let decoded = decode_report_descriptor(&bytes);
        assert_eq!(decoded.collections.len(), 5);
        assert!(!decoded.has_vendor_collection);
        assert!(!decoded.has_compx_report_08);
    }

    #[test]
    fn decodes_usb_block98_ff02_descriptor() {
        let usb_hex = "0602ff0902a1018508150026ff00750895100902810009029100c0050c0901a1018503150026140519002a1405751095018100c005010980a10185021981298315002501950375018102950175058101c005010906a10185040507150025011900299f95a075018102c0";
        let bytes: Vec<u8> = (0..usb_hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&usb_hex[i..i + 2], 16).unwrap())
            .collect();
        let decoded = decode_report_descriptor(&bytes);
        assert!(decoded.has_vendor_collection);
        assert!(decoded.has_compx_report_08);
        assert_eq!(decoded.collections[0].usage_page, 0xFF02);
        assert_eq!(decoded.collections[0].report_ids, vec![0x08]);
    }
}
