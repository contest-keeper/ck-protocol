//! The network fallback: when the stick may leave the venue's network rules to reach the judges.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};

/// The shortest wait before the fallback opens, in seconds.
pub const MIN_FALLBACK_AFTER_S: u16 = 60;
/// The longest wait before the fallback opens, in seconds.
pub const MAX_FALLBACK_AFTER_S: u16 = 600;
/// The most DNS resolvers the fallback may pin.
pub const MAX_FALLBACK_RESOLVERS: usize = 4;

/// When the stick opens the network fallback. Its absence from the settings means off, so an older
/// settings file does not change what a stick does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FallbackPolicy {
    pub enabled: bool,
    /// How long the Hub and every judge must be unreachable before it opens:
    /// [`MIN_FALLBACK_AFTER_S`] to [`MAX_FALLBACK_AFTER_S`].
    pub after_s: u16,
    /// The DNS resolvers pinned while it is open: at most [`MAX_FALLBACK_RESOLVERS`], public
    /// addresses only. Empty means the image's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resolvers: Vec<IpAddr>,
}

/// Whether `address` is a public unicast address: not private, loopback, link-local, shared,
/// multicast, documentation, benchmarking or reserved.
#[must_use]
pub fn is_public_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    let reserved = a == 0
        || a == 10
        || a == 127
        || a >= 224
        || (a == 100 && (64..=127).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 192 && b == 88 && c == 99)
        || (a == 192 && b == 0 && (c == 0 || c == 2))
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113);
    !reserved
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let segments = address.segments();
    // Only global unicast (2000::/3) is routed on the internet.
    let global = segments[0] & 0xe000 == 0x2000;
    // Documentation (2001:db8::/32 and 3fff::/20), 6to4 and the protocol assignments (Teredo and
    // others) under 2001::/23.
    let reserved = (segments[0] == 0x2001 && segments[1] == 0x0db8)
        || (segments[0] == 0x3fff && segments[1] < 0x1000)
        || segments[0] == 0x2002
        || (segments[0] == 0x2001 && segments[1] < 0x0200);
    global && !reserved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_addresses_pass() {
        for public in [
            "1.1.1.1",
            "9.9.9.9",
            "8.8.4.4",
            "2606:4700:4700::1111",
            "2620:fe::fe",
            "3fff:1000::1",
        ] {
            let address: IpAddr = public.parse().expect("address");
            assert!(is_public_address(address), "{public}");
        }
        for private in [
            "0.0.0.0",
            "10.0.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.1.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.0.0.1",
            "192.0.2.1",
            "192.88.99.1",
            "192.168.1.1",
            "198.18.0.1",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:10.0.0.1",
            "fc00::1",
            "fd12::1",
            "fe80::1",
            "ff02::1",
            "2001:db8::1",
            "3fff::1",
            "3fff:fff::1",
            "2001::1",
            "2002:a00:1::1",
        ] {
            let address: IpAddr = private.parse().expect("address");
            assert!(!is_public_address(address), "{private}");
        }
    }

    #[test]
    fn a_policy_survives_a_round_trip_with_addresses_as_text() {
        let policy = FallbackPolicy {
            enabled: true,
            after_s: 120,
            resolvers: vec![
                "1.1.1.1".parse().expect("v4"),
                "2606:4700:4700::1111".parse().expect("v6"),
            ],
        };
        let json = serde_json::to_value(&policy).expect("json");
        assert_eq!(
            json,
            serde_json::json!({"enabled": true, "after_s": 120, "resolvers": ["1.1.1.1", "2606:4700:4700::1111"]})
        );
        assert_eq!(
            serde_json::from_value::<FallbackPolicy>(json).expect("valid"),
            policy
        );
        let bare: FallbackPolicy =
            serde_json::from_str(r#"{"enabled":false,"after_s":120}"#).expect("no resolvers");
        assert_eq!(
            serde_json::to_string(&bare).expect("json"),
            r#"{"enabled":false,"after_s":120}"#
        );
        assert!(
            serde_json::from_str::<FallbackPolicy>(
                r#"{"enabled":true,"after_s":120,"resolvers":["dns.example"]}"#
            )
            .is_err()
        );
    }
}
