use serde::{Deserialize, Serialize};

use crate::time::Timestamp;

/// More networks than this in one heartbeat are not sent; the Hub refuses a longer list.
pub const MAX_NETWORKS: usize = 8;
/// More Bluetooth devices than this in one heartbeat are not sent; the Hub refuses a longer list.
pub const MAX_BLUETOOTH_DEVICES: usize = 32;
/// The longest list of services or channels of one device.
pub const MAX_DEVICE_ITEMS: usize = 32;
/// The longest text field (a name, an address, a service id).
pub const MAX_TEXT: usize = 128;

/// What the stick is connected to now: its networks and its Bluetooth devices. Read only: the Hub
/// shows it and never changes it. Never carries a password.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Connectivity {
    /// The network connections that are up, Wi-Fi and wired. Empty when the stick is offline (it
    /// then sends this heartbeat later, from its queue, or not at all).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub networks: Vec<ActiveNetwork>,
    /// Every Bluetooth device the stick knows: connected, paired, or seen on its radio this boot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bluetooth: Vec<BluetoothDevice>,
    /// Every Bluetooth radio is switched off (rfkill). Left out when the stick has no radio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bluetooth_blocked: Option<bool>,
    /// Settings the admin changed on the stick itself and that differ from the signed settings
    /// file until reset, by their settings name (`wifi`, `block_bluetooth`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub local_overrides: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum NetworkKind {
    Wifi,
    Ethernet,
    /// A kind a newer stick sends that this program does not know. Never written by this crate.
    #[serde(other)]
    Other,
}

/// One network connection that is up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveNetwork {
    pub kind: NetworkKind,
    /// The Wi-Fi network name (SSID), or the connection's name for a wired one.
    pub name: String,
    /// The network interface, e.g. `wlp2s0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<String>,
    /// The access point's hardware address. Wi-Fi only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bssid: Option<String>,
    /// Signal strength, 0 to 100. Wi-Fi only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal_percent: Option<u8>,
    /// Wi-Fi only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency_mhz: Option<u32>,
    /// As the stick's network manager names it, e.g. `WPA2`. Wi-Fi only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub security: Option<String>,
    /// Addresses with their prefix, e.g. `192.168.1.20/24`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dns: Vec<String>,
}

/// One Bluetooth device. Identity and services come from the stick's Bluetooth service; traffic
/// comes from the stick's recording of every Bluetooth packet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BluetoothDevice {
    /// `AA:BB:CC:DD:EE:FF`.
    pub address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What the device says it is, as a freedesktop icon name: `input-mouse`, `phone`,
    /// `audio-headset`, `computer`…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paired: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub connected: bool,
    /// When the current connection started, by the stick's clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected_since: Option<Timestamp>,
    /// Signal strength in dBm, when the radio last reported it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rssi_dbm: Option<i16>,
    /// The services the device advertises, as UUIDs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<String>,
    /// The channels opened with it this boot, e.g. `HID`, `RFCOMM (file transfer)`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channels: Vec<String>,
    /// Bytes the stick sent to the device this boot.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bytes_sent: u64,
    /// Bytes the device sent to the stick this boot.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bytes_received: u64,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(value: &u64) -> bool {
    *value == 0
}

impl Connectivity {
    /// Whether every list and text is within the limits above. The Hub keeps a heartbeat whose
    /// report is too big but drops the report, so a stick cannot fill the Hub's store.
    pub fn within_limits(&self) -> bool {
        let text = |s: &str| s.len() <= MAX_TEXT && !s.chars().any(char::is_control);
        let texts =
            |list: &[String], most: usize| list.len() <= most && list.iter().all(|s| text(s));
        let optional = |s: &Option<String>| s.as_deref().is_none_or(text);
        let network = |n: &ActiveNetwork| {
            text(&n.name)
                && optional(&n.interface)
                && optional(&n.bssid)
                && optional(&n.security)
                && optional(&n.gateway)
                && texts(&n.addresses, MAX_DEVICE_ITEMS)
                && texts(&n.dns, MAX_DEVICE_ITEMS)
        };
        let device = |d: &BluetoothDevice| {
            text(&d.address)
                && optional(&d.name)
                && optional(&d.kind)
                && texts(&d.services, MAX_DEVICE_ITEMS)
                && texts(&d.channels, MAX_DEVICE_ITEMS)
        };
        self.networks.len() <= MAX_NETWORKS
            && self.bluetooth.len() <= MAX_BLUETOOTH_DEVICES
            && self.networks.iter().all(network)
            && self.bluetooth.iter().all(device)
            && texts(&self.local_overrides, MAX_DEVICE_ITEMS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mouse() -> BluetoothDevice {
        BluetoothDevice {
            address: "11:22:33:44:55:66".to_owned(),
            name: Some("MX Anywhere".to_owned()),
            kind: Some("input-mouse".to_owned()),
            paired: true,
            connected: true,
            connected_since: Some("2026-12-07T09:00:00Z".parse().expect("time")),
            rssi_dbm: Some(-52),
            services: vec!["00001812-0000-1000-8000-00805f9b34fb".to_owned()],
            channels: vec!["HID".to_owned()],
            bytes_sent: 0,
            bytes_received: 4096,
        }
    }

    #[test]
    fn a_report_survives_a_round_trip_and_leaves_out_what_is_empty() {
        let report = Connectivity {
            networks: vec![ActiveNetwork {
                kind: NetworkKind::Wifi,
                name: "Venue".to_owned(),
                interface: Some("wlp2s0".to_owned()),
                bssid: None,
                signal_percent: Some(70),
                frequency_mhz: Some(5180),
                security: Some("WPA2".to_owned()),
                addresses: vec!["192.168.1.20/24".to_owned()],
                gateway: Some("192.168.1.1".to_owned()),
                dns: vec![],
            }],
            bluetooth: vec![mouse()],
            bluetooth_blocked: Some(false),
            local_overrides: vec![],
        };
        let json = serde_json::to_string(&report).expect("json");
        assert!(
            !json.contains("bssid")
                && !json.contains("bytes_sent")
                && !json.contains("local_overrides")
        );
        assert_eq!(
            serde_json::from_str::<Connectivity>(&json).expect("valid"),
            report
        );
        assert!(report.within_limits());
    }

    #[test]
    fn a_network_kind_from_a_newer_stick_is_not_fatal() {
        let json = r#"{"networks":[{"kind":"cellular","name":"x"}]}"#;
        let parsed: Connectivity = serde_json::from_str(json).expect("valid");
        assert_eq!(parsed.networks[0].kind, NetworkKind::Other);
    }

    /// A stick reports what it likes; the Hub must not store an unbounded or garbled report.
    #[test]
    fn reports_over_the_limits_are_refused() {
        let mut long_name = Connectivity::default();
        let mut device = mouse();
        device.name = Some("x".repeat(MAX_TEXT + 1));
        long_name.bluetooth.push(device);
        assert!(!long_name.within_limits());

        let mut control = Connectivity::default();
        let mut device = mouse();
        device.name = Some("evil\u{1b}[31m".to_owned());
        control.bluetooth.push(device);
        assert!(!control.within_limits());

        let many = Connectivity {
            bluetooth: vec![mouse(); MAX_BLUETOOTH_DEVICES + 1],
            ..Connectivity::default()
        };
        assert!(!many.within_limits());
    }
}
