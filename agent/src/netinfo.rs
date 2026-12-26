//! Network summary for the bot's `/status` view: the active local IPv4
//! address, the connected Wi-Fi SSID and the current adapter link speeds
//! (download / upload). Everything is read locally from Windows (IP Helper,
//! WLAN API and `if-addrs`), so no external bandwidth or speed-test service
//! is needed.

use std::ffi::c_void;
use std::mem::size_of;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::ptr;

use serde_json::{json, Value};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, GetIpAddrTable, MIB_IF_ROW2, MIB_IF_TABLE2, MIB_IPADDRROW_XP,
    MIB_IPADDRTABLE, IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::NetworkManagement::WiFi::{
    wlan_interface_state_connected, wlan_intf_opcode_current_connection, WlanCloseHandle,
    WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle, WlanQueryInterface,
    WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST,
};

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// IPv4 address the routing table picks for outbound traffic. Binding and
/// connecting a UDP socket performs a local route lookup only (no packets).
fn local_ipv4() -> Option<Ipv4Addr> {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("1.1.1.1:80").is_ok() {
            if let Ok(local) = sock.local_addr() {
                if let IpAddr::V4(ip) = local.ip() {
                    if !ip.is_loopback() && !ip.is_unspecified() {
                        return Some(ip);
                    }
                }
            }
        }
    }
    if_addrs::get_if_addrs().ok()?.into_iter().find_map(|iface| {
        if iface.is_loopback() {
            return None;
        }
        match iface.ip() {
            IpAddr::V4(ip) if !ip.is_link_local() && !ip.is_unspecified() => Some(ip),
            _ => None,
        }
    })
}

/// Interface index that owns `ip` according to the IPv4 address table.
fn interface_index_for(ip: Ipv4Addr) -> Option<u32> {
    unsafe {
        let mut size = 0u32;
        let _ = GetIpAddrTable(None, &mut size, false);
        if size < size_of::<MIB_IPADDRTABLE>() as u32 {
            return None;
        }
        // u32 buffer keeps the table 4-byte aligned.
        let mut buf = vec![0u32; (size as usize + 3) / 4];
        let mut retry = size;
        if GetIpAddrTable(
            Some(buf.as_mut_ptr() as *mut MIB_IPADDRTABLE),
            &mut retry,
            false,
        ) != 0
        {
            return None;
        }
        let table = &*(buf.as_ptr() as *const MIB_IPADDRTABLE);
        let count = table.dwNumEntries as usize;
        let rows = std::slice::from_raw_parts(
            ptr::addr_of!(table.table[0]) as *const MIB_IPADDRROW_XP,
            count,
        );
        let wanted = u32::from_ne_bytes(ip.octets());
        rows.iter()
            .find(|row| row.dwAddr == wanted)
            .map(|row| row.dwIndex)
    }
}

#[derive(Clone, Copy)]
struct IfInfo {
    if_type: u32,
    up: bool,
    rx_mbps: Option<f64>,
    tx_mbps: Option<f64>,
}

/// Adapter type and link speeds (bits/s -> Mbit/s) for an interface index.
fn interface_info(index: u32) -> Option<IfInfo> {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = ptr::null_mut();
        if GetIfTable2(&mut table).0 != 0 || table.is_null() {
            return None;
        }
        let count = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts(
            ptr::addr_of!((*table).Table[0]) as *const MIB_IF_ROW2,
            count,
        );
        let found = rows.iter().find(|row| row.InterfaceIndex == index).map(|row| {
            let rx = (row.ReceiveLinkSpeed > 0)
                .then(|| round1(row.ReceiveLinkSpeed as f64 / 1_000_000.0));
            let tx = (row.TransmitLinkSpeed > 0)
                .then(|| round1(row.TransmitLinkSpeed as f64 / 1_000_000.0));
            IfInfo {
                if_type: row.Type,
                up: row.OperStatus == IfOperStatusUp,
                rx_mbps: rx,
                tx_mbps: tx,
            }
        });
        FreeMibTable(table as *const c_void);
        found
    }
}

struct WifiInfo {
    ssid: String,
    rx_mbps: Option<f64>,
    tx_mbps: Option<f64>,
}

/// SSID and current PHY rates (kbit/s -> Mbit/s) of a connected WLAN
/// interface. Returns `None` when no Wi-Fi interface is connected.
fn wifi_info() -> Option<WifiInfo> {
    unsafe {
        let mut negotiated = 0u32;
        let mut handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated, &mut handle) != 0 {
            return None;
        }
        let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = ptr::null_mut();
        let mut result = None;
        if WlanEnumInterfaces(handle, None, &mut list_ptr) == 0 && !list_ptr.is_null() {
            let count = (*list_ptr).dwNumberOfItems as usize;
            let infos = std::slice::from_raw_parts(
                ptr::addr_of!((*list_ptr).InterfaceInfo[0]) as *const WLAN_INTERFACE_INFO,
                count,
            );
            for info in infos {
                if info.isState != wlan_interface_state_connected {
                    continue;
                }
                let mut size = 0u32;
                let mut data: *mut c_void = ptr::null_mut();
                let status = WlanQueryInterface(
                    handle,
                    &info.InterfaceGuid,
                    wlan_intf_opcode_current_connection,
                    None,
                    &mut size,
                    &mut data,
                    None,
                );
                if status != 0 || data.is_null() {
                    continue;
                }
                let attrs = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
                let assoc = &attrs.wlanAssociationAttributes;
                let len = (assoc.dot11Ssid.uSSIDLength as usize)
                    .min(assoc.dot11Ssid.ucSSID.len());
                let ssid = String::from_utf8_lossy(&assoc.dot11Ssid.ucSSID[..len])
                    .trim()
                    .to_string();
                let rx = (assoc.ulRxRate > 0)
                    .then(|| round1(assoc.ulRxRate as f64 / 1000.0));
                let tx = (assoc.ulTxRate > 0)
                    .then(|| round1(assoc.ulTxRate as f64 / 1000.0));
                WlanFreeMemory(data as *const c_void);
                if !ssid.is_empty() {
                    result = Some(WifiInfo {
                        ssid,
                        rx_mbps: rx,
                        tx_mbps: tx,
                    });
                    break;
                }
            }
            WlanFreeMemory(list_ptr as *const c_void);
        }
        let _ = WlanCloseHandle(handle, None);
        result
    }
}

/// Collect local IPv4, Wi-Fi SSID and current adapter speeds as JSON.
///
/// `download_mbps` / `upload_mbps` are the negotiated receive/transmit link
/// rates of the active adapter (for Wi-Fi: the current PHY rate), in Mbit/s.
pub fn network_info() -> Value {
    let ip = local_ipv4();
    let iface = ip
        .and_then(interface_index_for)
        .and_then(interface_info)
        .filter(|info| info.up);
    let wifi = wifi_info();
    let is_wifi = iface
        .map(|info| info.if_type == IF_TYPE_IEEE80211)
        .unwrap_or(false);

    let mut connection = None;
    let mut download = None;
    let mut upload = None;
    if let Some(info) = iface {
        connection = Some(if info.if_type == IF_TYPE_IEEE80211 {
            "wifi"
        } else if info.if_type == IF_TYPE_ETHERNET_CSMACD {
            "ethernet"
        } else {
            "other"
        });
        download = info.rx_mbps;
        upload = info.tx_mbps;
    }
    if is_wifi {
        if let Some(wifi) = &wifi {
            if wifi.rx_mbps.is_some() {
                download = wifi.rx_mbps;
            }
            if wifi.tx_mbps.is_some() {
                upload = wifi.tx_mbps;
            }
        }
    }

    json!({
        "local_ip": ip.map(|addr| addr.to_string()),
        "wifi_ssid": wifi.as_ref().map(|w| w.ssid.clone()),
        "connection": connection,
        "download_mbps": download,
        "upload_mbps": upload,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_info_has_expected_fields() {
        let info = network_info();
        let map = info.as_object().expect("object");
        for key in ["local_ip", "wifi_ssid", "connection", "download_mbps", "upload_mbps"] {
            assert!(map.contains_key(key), "missing {key}");
        }
        if let Some(ip) = info["local_ip"].as_str() {
            assert!(ip.parse::<Ipv4Addr>().is_ok(), "bad ip: {ip}");
        }
        for key in ["download_mbps", "upload_mbps"] {
            if let Some(value) = info[key].as_f64() {
                assert!((0.0..1_000_000.0).contains(&value), "bad speed {key}={value}");
            }
        }
        if let Some(ssid) = info["wifi_ssid"].as_str() {
            assert!(!ssid.is_empty());
        }
        if let Some(kind) = info["connection"].as_str() {
            assert!(["wifi", "ethernet", "other"].contains(&kind));
        }
    }
}
