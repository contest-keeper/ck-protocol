use serde::{Deserialize, Serialize};

use crate::capability::is_valid_capability_list;
use crate::connectivity::Connectivity;
use crate::files::is_valid_sha256;
use crate::identity::IdentityRequired;
use crate::ids::StickId;
use crate::recording::RecordingMode;
use crate::time::Timestamp;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecorderState {
    Off,
    Waiting,
    Recording,
    LowDisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecorderStatus {
    pub mode: RecordingMode,
    pub state: RecorderState,
}

/// What a stick made of its settings file at the last boot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum ConfigTrust {
    /// The file carries the Hub's signature and the stick applied it.
    Verified,
    /// A settings file was refused (edited, unsigned or signed for another stick), and the stick
    /// went on with the last settings it had verified, or with the image's own defaults.
    Rejected,
    /// The image carries no key to check with, so the file was applied as it was.
    Unchecked,
    /// The settings file (or its partition) was not there at the last boot, so nothing was applied
    /// from it. The stick goes on with the settings it applied before. A deleted file is a way to
    /// skip the boot-time steps, so the Hub must not read this as `verified`. A Hub built before
    /// this variant refuses the heartbeat; update the Hub first.
    Missing,
    /// A value a newer stick sends that this program does not know. Never written by this crate.
    #[serde(other)]
    Unknown,
}

/// What the stick's proxy allows. Sent by a stick that understands `replace_allowed_sites`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Firewall {
    /// Everything the proxy allows now, built-in entries included, in the syntax of
    /// [`validate_allowed_site`](crate::validate_allowed_site). A built-in entry may be one that
    /// function refuses. Left out when the stick cannot read its list or it is too long to send.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed: Option<Vec<String>>,
    /// [`allowed_sites_sha256`](crate::allowed_sites_sha256) of the `replace_allowed_sites` list
    /// in force; left out while the stick's own list is. A hash of no list (64 zeros) while a
    /// saved replacement is not what the proxy holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_sha256: Option<String>,
}

/// The end of this boot's event chain as the stick knows it: the last event it made (sent or still
/// queued) and its hash, the same value the next event carries as `prev_hash`. With it the Hub can
/// tell that events were made and never arrived, which a chain alone shows only when a later event
/// comes in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventHead {
    pub seq: u64,
    /// SHA-256 of the event's `canonical_bytes`, lowercase hex.
    pub hash: String,
}

/// The stick's event queue and the disk that holds it. A count that is missing reads as 0, so a
/// stick that cannot measure one does not make its whole heartbeat unreadable.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueState {
    /// Events made and not yet accepted by the Hub.
    pub pending: u32,
    /// The lowest `seq` still waiting, this boot or an earlier one. Left out when none is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oldest_pending_seq: Option<u64>,
    /// Free space, in MiB, of the filesystem that holds the queue and the recordings.
    pub disk_free_mb: u64,
    /// Recordings written and not yet uploaded.
    pub recordings_pending: u32,
    /// Set while the queue refuses new events because it is full: since when, by the stick's clock.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_since: Option<Timestamp>,
}

/// How the stick's firmware started it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum BootMode {
    Uefi,
    Bios,
    /// A value a newer stick sends that this program does not know, or none at all. Never written
    /// by this crate.
    #[default]
    #[serde(other)]
    Unknown,
}

/// What protects the running system, as the stick itself reports it.
///
/// This is the stick's own word. An OS that was changed can send any value here, so a report of
/// full protection proves nothing on its own: the Hub weighs it together with what it sees itself
/// (how the stick's secret is used, its fingerprint, its boots) and never trusts it alone.
///
/// A field that is missing reads as "not protected" (`false`, `unknown`): the weaker claim, and the
/// heartbeat stays readable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Protection {
    /// The firmware's `SecureBoot` EFI variable is 1.
    pub secure_boot: bool,
    /// The root filesystem is a dm-verity device.
    pub verity: bool,
    /// The system started from our signed unified kernel image.
    pub signed_uki: bool,
    pub boot_mode: BootMode,
}

/// The laptop's battery, by the stick's own word. Sent only when the laptop has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battery {
    /// 0 to 100.
    pub percent: u8,
    /// Whether the battery is taking power in (mains connected), as far as the laptop says.
    pub charging: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heartbeat {
    pub stick_id: StickId,
    /// Changes at every boot.
    pub boot_id: String,
    /// Starts at 1 each boot. A gap means a message was lost.
    pub seq: u64,
    /// By the stick's clock. The Hub also records its own receive time.
    pub sent_at: Timestamp,
    pub uptime_s: u64,
    pub hostname: String,
    pub image_version: String,
    pub config_sha256: String,
    pub team: String,
    pub site: String,
    pub recording: RecorderStatus,
    /// The Hub can send `unlock_screen` only to a stick that advertises it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub screen_unlock: bool,
    /// The Hub can send `screenshot` only to a stick that advertises it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub screenshot: bool,
    /// The Hub can send `start_recording` and `stop_recording` only to a stick that advertises it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recording_control: bool,
    /// SHA-256 of the organiser's allowed-sites list the stick has applied, see
    /// [`allowed_sites_sha256`](crate::allowed_sites_sha256). A stick that understands
    /// `set_allowed_sites` always sends it (the empty list has a hash too), so its absence means the
    /// stick cannot take the command. The Hub re-sends the list when this differs from its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_sites_sha256: Option<String>,
    /// Left out by a stick that cannot take `replace_allowed_sites`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firewall: Option<Firewall>,
    /// What the stick asks at startup, so the Hub can show it per stick. Left out by a stick that
    /// cannot be told with `set_identity_required`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity_required: Option<IdentityRequired>,
    /// Left out by a stick that does not report where its event chain ends, and while this boot has
    /// made no event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_head: Option<EventHead>,
    /// Left out by a stick that predates the signature check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_trust: Option<ConfigTrust>,
    /// The stick's networks and Bluetooth devices, for the Hub to show. Left out by a stick that
    /// does not report them. A Hub built before this field ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connectivity: Option<Connectivity>,
    /// What the stick can take or report, by the names in [`capability`](crate::capability).
    /// The Hub sends an action that needs a capability only to a stick that lists it.
    /// Unknown names are ignored. Left out while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,
    /// [`contest_window_sha256`](crate::contest_window_sha256) of the contest window in force on
    /// the stick: the one from the last `set_contest_window`, or else the one in its settings. Left
    /// out while the stick has no window or does not take the command. The Hub sends
    /// `set_contest_window` while it differs from its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contest_window_sha256: Option<String>,
    /// [`vjudge_contests_sha256`](crate::vjudge_contests_sha256) of the list in force from the last
    /// `set_vjudge_contests`. Left out while there is none, which the Hub reads as an empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vjudge_contests_sha256: Option<String>,
    /// The event queue and the disk. Left out by a stick that does not report it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue: Option<QueueState>,
    /// What protects the running system, by the stick's own report: see [`Protection`]. Left out
    /// by a stick that does not report it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protection: Option<Protection>,
    /// The stick's clock minus the Hub's, in milliseconds: the stick's time when the previous reply
    /// arrived minus that reply's `hub_time`. Left out until a reply carried `hub_time`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_offset_ms: Option<i64>,
    /// [`devices_sha256`](crate::devices_sha256) of the inventory, used to spot an unreported
    /// change. Left out by a stick that does not report its devices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub devices_sha256: Option<String>,
    /// Left out by a stick that does not report it and on a PC without a battery. A Hub built
    /// before this field ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery: Option<Battery>,
}

impl Heartbeat {
    /// Whether the capability list and optional contest-window, vJudge contests and device inventory digests are
    /// well formed. The list has at most [`MAX_CAPABILITIES`](crate::capability::MAX_CAPABILITIES)
    /// valid names, and each digest has 64 lowercase hex digits.
    #[must_use]
    pub fn reports_within_limits(&self) -> bool {
        is_valid_capability_list(&self.capabilities)
            && self
                .contest_window_sha256
                .as_deref()
                .is_none_or(is_valid_sha256)
            && self
                .vjudge_contests_sha256
                .as_deref()
                .is_none_or(is_valid_sha256)
            && self.devices_sha256.as_deref().is_none_or(is_valid_sha256)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_round_trip_with_an_rfc_3339_time() {
        let heartbeat = Heartbeat {
            stick_id: StickId::parse("03c9f556").expect("valid id"),
            boot_id: "7f1d2c3e-0b4a-4c55-9a64-1d2e3f405162".to_owned(),
            seq: 3,
            sent_at: "2026-11-10T09:30:00Z".parse().expect("valid time"),
            uptime_s: 45,
            hostname: "team-a-7".to_owned(),
            image_version: "ck-os-base development".to_owned(),
            config_sha256: "0".repeat(64),
            team: "Team A".to_owned(),
            site: "Lab 1".to_owned(),
            recording: RecorderStatus {
                mode: RecordingMode::Low,
                state: RecorderState::Recording,
            },
            screen_unlock: false,
            screenshot: false,
            recording_control: false,
            allowed_sites_sha256: None,
            firewall: None,
            identity_required: None,
            event_head: Some(EventHead {
                seq: 2,
                hash: "ab".repeat(32),
            }),
            config_trust: None,
            connectivity: None,
            capabilities: vec![],
            contest_window_sha256: None,
            vjudge_contests_sha256: None,
            queue: None,
            protection: None,
            clock_offset_ms: None,
            devices_sha256: None,
            battery: None,
        };
        let json = serde_json::to_value(&heartbeat).expect("serializes");
        assert_eq!(json["sent_at"], "2026-11-10T09:30:00Z");
        assert_eq!(
            serde_json::from_value::<Heartbeat>(json).expect("valid json"),
            heartbeat
        );
    }

    #[test]
    fn the_settings_check_is_reported_only_by_sticks_that_make_it() {
        let old = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;
        let parsed: Heartbeat = serde_json::from_str(old).expect("old heartbeat");
        assert_eq!(parsed.config_trust, None);
        assert!(
            !serde_json::to_string(&parsed)
                .expect("json")
                .contains("config_trust")
        );

        let new = old.replace("}}", r#"},"config_trust":"rejected"}"#);
        let parsed: Heartbeat = serde_json::from_str(&new).expect("new heartbeat");
        assert_eq!(parsed.config_trust, Some(ConfigTrust::Rejected));
        assert!(
            serde_json::to_string(&parsed)
                .expect("json")
                .contains(r#""config_trust":"rejected""#)
        );
    }

    /// A deleted settings file must not read as `verified`, and a state this program does not know
    /// must not make the whole heartbeat unreadable.
    #[test]
    fn a_missing_settings_file_is_reported_and_a_future_state_is_not_fatal() {
        let old = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;
        let with = |state: &str| old.replace("}}", &format!(r#"}},"config_trust":"{state}"}}"#));
        let missing: Heartbeat = serde_json::from_str(&with("missing")).expect("missing");
        assert_eq!(missing.config_trust, Some(ConfigTrust::Missing));
        assert!(
            serde_json::to_string(&missing)
                .expect("json")
                .contains(r#""config_trust":"missing""#)
        );
        let future: Heartbeat = serde_json::from_str(&with("from_the_future")).expect("future");
        assert_eq!(future.config_trust, Some(ConfigTrust::Unknown));
    }

    #[test]
    fn the_battery_is_reported_only_by_sticks_on_a_laptop() {
        let old = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;
        let mut parsed: Heartbeat = serde_json::from_str(old).expect("old heartbeat");
        assert_eq!(parsed.battery, None);
        assert_eq!(serde_json::to_string(&parsed).expect("json"), old);
        parsed.battery = Some(Battery {
            percent: 14,
            charging: false,
        });
        let json = serde_json::to_value(&parsed).expect("json");
        assert_eq!(json["battery"]["percent"], 14);
        assert_eq!(
            serde_json::from_value::<Heartbeat>(json).expect("valid"),
            parsed
        );
    }

    #[test]
    fn the_end_of_the_event_chain_is_reported_only_by_sticks_that_know_it() {
        let old = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;
        let mut parsed: Heartbeat = serde_json::from_str(old).expect("old heartbeat");
        assert_eq!(parsed.event_head, None);
        assert_eq!(serde_json::to_string(&parsed).expect("json"), old);
        parsed.event_head = Some(EventHead {
            seq: 7,
            hash: "0".repeat(64),
        });
        let json = serde_json::to_value(&parsed).expect("json");
        assert_eq!(json["event_head"]["seq"], 7);
        assert_eq!(
            serde_json::from_value::<Heartbeat>(json).expect("valid"),
            parsed
        );
    }

    #[test]
    fn screenshot_support_is_advertised_only_by_sticks_that_have_it() {
        let old = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;
        let mut parsed: Heartbeat = serde_json::from_str(old).expect("old heartbeat");
        assert!(!parsed.screenshot);
        parsed.screenshot = true;
        let json = serde_json::to_value(&parsed).expect("json");
        assert_eq!(json["screenshot"], true);
    }

    #[test]
    fn recording_control_is_advertised_only_by_sticks_that_have_it() {
        let old = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;
        let mut parsed: Heartbeat = serde_json::from_str(old).expect("old heartbeat");
        assert!(!parsed.recording_control);
        assert!(
            !serde_json::to_string(&parsed)
                .expect("json")
                .contains("recording_control")
        );
        parsed.recording_control = true;
        let json = serde_json::to_value(&parsed).expect("json");
        assert_eq!(json["recording_control"], true);
    }

    #[test]
    fn the_applied_allowed_sites_hash_is_reported_only_by_sticks_that_have_the_command() {
        let old = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;
        let mut parsed: Heartbeat = serde_json::from_str(old).expect("old heartbeat");
        assert_eq!(parsed.allowed_sites_sha256, None);
        assert_eq!(serde_json::to_string(&parsed).expect("json"), old);
        parsed.allowed_sites_sha256 = Some(crate::allowed_sites_sha256(&[]));
        let json = serde_json::to_value(&parsed).expect("json");
        assert_eq!(
            json["allowed_sites_sha256"],
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            serde_json::from_value::<Heartbeat>(json).expect("valid"),
            parsed
        );
    }

    #[test]
    fn the_firewall_is_reported_only_by_sticks_that_can_replace_it() {
        let old = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;
        let mut parsed: Heartbeat = serde_json::from_str(old).expect("old heartbeat");
        assert_eq!(parsed.firewall, None);
        parsed.firewall = Some(Firewall::default());
        let json = serde_json::to_value(&parsed).expect("json");
        // The empty report is still there: it is what says "send me the command".
        assert_eq!(json["firewall"], serde_json::json!({}));
        assert_eq!(
            serde_json::from_value::<Heartbeat>(json).expect("valid"),
            parsed
        );
    }

    #[test]
    fn connectivity_is_reported_only_by_sticks_that_know_it() {
        let old = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;
        let mut parsed: Heartbeat = serde_json::from_str(old).expect("old heartbeat");
        assert_eq!(parsed.connectivity, None);
        assert_eq!(serde_json::to_string(&parsed).expect("json"), old);
        // An empty report still says "this stick reports": it has no network and no device.
        parsed.connectivity = Some(Connectivity::default());
        let json = serde_json::to_value(&parsed).expect("json");
        assert_eq!(json["connectivity"], serde_json::json!({}));
        assert_eq!(
            serde_json::from_value::<Heartbeat>(json).expect("valid"),
            parsed
        );
    }

    #[test]
    fn a_heartbeat_from_before_the_time_crate_swap_keeps_its_bytes() {
        let old = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00.123456789Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;
        let parsed: Heartbeat = serde_json::from_str(old).expect("old heartbeat");
        assert_eq!(serde_json::to_string(&parsed).expect("json"), old);
    }

    const OLD: &str = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;

    #[test]
    fn an_old_heartbeat_without_the_new_reports_keeps_its_bytes() {
        let parsed: Heartbeat = serde_json::from_str(OLD).expect("old heartbeat");
        assert_eq!(parsed.capabilities, Vec::<String>::new());
        assert_eq!(parsed.contest_window_sha256, None);
        assert_eq!(parsed.queue, None);
        assert_eq!(parsed.protection, None);
        assert_eq!(parsed.clock_offset_ms, None);
        assert_eq!(parsed.devices_sha256, None);
        assert!(parsed.reports_within_limits());
        assert_eq!(serde_json::to_string(&parsed).expect("json"), OLD);
    }

    #[test]
    fn the_new_reports_survive_a_round_trip() {
        let mut parsed: Heartbeat = serde_json::from_str(OLD).expect("old heartbeat");
        parsed.capabilities = vec![
            crate::capability::RESEND.to_owned(),
            crate::capability::COUNTDOWN.to_owned(),
        ];
        parsed.contest_window_sha256 = Some("c8".repeat(32));
        parsed.queue = Some(QueueState {
            pending: 4,
            oldest_pending_seq: Some(17),
            disk_free_mb: 2048,
            recordings_pending: 1,
            full_since: Some("2026-11-10T09:29:00Z".parse().expect("time")),
        });
        parsed.protection = Some(Protection {
            secure_boot: true,
            verity: true,
            signed_uki: false,
            boot_mode: BootMode::Uefi,
        });
        parsed.clock_offset_ms = Some(-1250);
        let json = serde_json::to_value(&parsed).expect("json");
        assert_eq!(
            json["capabilities"],
            serde_json::json!(["resend", "countdown"])
        );
        assert_eq!(json["queue"]["full_since"], "2026-11-10T09:29:00Z");
        assert_eq!(json["protection"]["boot_mode"], "uefi");
        assert_eq!(json["clock_offset_ms"], -1250);
        assert!(parsed.reports_within_limits());
        assert_eq!(
            serde_json::from_value::<Heartbeat>(json).expect("valid"),
            parsed
        );
    }

    #[test]
    fn an_empty_queue_report_leaves_out_what_it_does_not_know() {
        assert_eq!(
            serde_json::to_string(&QueueState::default()).expect("json"),
            r#"{"pending":0,"disk_free_mb":0,"recordings_pending":0}"#
        );
    }

    #[test]
    fn unknown_capabilities_and_boot_modes_from_a_newer_stick_are_not_fatal() {
        let new = OLD.replace(
            "}}",
            r#"},"capabilities":["resend","teleport"],"protection":{"secure_boot":false,"verity":false,"signed_uki":false,"boot_mode":"coreboot"}}"#,
        );
        let parsed: Heartbeat = serde_json::from_str(&new).expect("newer heartbeat");
        assert_eq!(parsed.capabilities, ["resend", "teleport"]);
        assert_eq!(
            parsed.protection.map(|p| p.boot_mode),
            Some(BootMode::Unknown)
        );
        assert!(parsed.reports_within_limits());
    }

    #[test]
    fn a_partial_queue_or_protection_report_reads_as_the_weaker_claim() {
        let new = OLD.replace(
            "}}",
            r#"},"queue":{"pending":2},"protection":{"verity":true}}"#,
        );
        let parsed: Heartbeat = serde_json::from_str(&new).expect("partial reports");
        assert_eq!(
            parsed.queue,
            Some(QueueState {
                pending: 2,
                ..QueueState::default()
            })
        );
        assert_eq!(
            parsed.protection,
            Some(Protection {
                verity: true,
                ..Protection::default()
            })
        );
        assert_eq!(
            Protection::default().boot_mode,
            BootMode::Unknown,
            "a missing mode is not uefi"
        );
    }

    /// A stick reports what it likes; the Hub must not act on an unbounded or garbled list.
    #[test]
    fn capabilities_and_window_hashes_over_the_limits_are_refused() {
        let mut parsed: Heartbeat = serde_json::from_str(OLD).expect("old heartbeat");
        parsed.capabilities = vec!["resend".to_owned(); crate::capability::MAX_CAPABILITIES + 1];
        assert!(!parsed.reports_within_limits());
        parsed.capabilities = vec!["resend\u{1b}".to_owned()];
        assert!(!parsed.reports_within_limits());
        parsed.capabilities = vec![];
        for bad in ["", "C8", &"c8".repeat(33), &"zz".repeat(32)] {
            parsed.contest_window_sha256 = Some(bad.to_owned());
            assert!(!parsed.reports_within_limits(), "{bad:?}");
            parsed.contest_window_sha256 = None;
            parsed.vjudge_contests_sha256 = Some(bad.to_owned());
            assert!(!parsed.reports_within_limits(), "{bad:?}");
            parsed.vjudge_contests_sha256 = None;
        }
    }
}
