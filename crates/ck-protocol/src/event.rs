//! What a stick reports besides heartbeats: a login, a submission, a batch of network activity.
//!
//! Every event carries the hash of the one before it in the same boot, so the Hub can see that
//! an event is missing or was changed. The hash function for the event chain is passed in.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::{is_valid_command_id, is_valid_message_text};
use crate::files::is_valid_sha256;
use crate::heartbeat::{EventHead, Protection};
use crate::ids::StickId;
use crate::time::Timestamp;
use crate::validation::{MAX_IDENTITY_LENGTH, has_direction_control, is_valid_identity_text};
use crate::wifi::is_valid_ssid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum EventKind {
    Login,
    Submission,
    /// A batch of what the stick's proxy carried or refused since the last one: `{"entries": [...]}`.
    Network,
    /// The stick answering a Hub command; the payload is a `CommandAck`.
    CommandAck,
    /// The contestant writing to the organisers; the payload is a [`StickMessage`].
    Message,
    /// The team name typed on the stick; the payload is a [`TeamName`].
    Team,
    /// The contestant's name typed on the stick; the payload is a [`PersonName`].
    Name,
    /// The firewall blocked or flagged something odd; the payload is a [`NetworkAlert`].
    NetworkAlert,
    /// Something done with an online-judge account; the payload is an [`AccountActivity`].
    Account,
    /// The first event of every boot; the payload is a [`BootReport`].
    Boot,
    /// The result of a self-test (at boot, before the contest, on command); the payload is a
    /// [`SelfTestReport`].
    SelfTest,
    /// The network fallback opened or closed; the payload is a [`FallbackReport`].
    Fallback,
    /// An approved pause started or ended; the payload is a [`PauseReport`].
    Pause,
    /// An item was written to the stick's evidence log; the payload is an [`EvidenceRef`].
    Evidence,
    /// Events the stick knows it cannot send; the payload is a [`QueueGap`].
    QueueGap,
    /// The stick's device inventory and the state of its controls; the payload is a [`DeviceReport`].
    Devices,
}

/// The payload of an event of kind `message`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StickMessage {
    pub text: String,
}

impl StickMessage {
    /// The stick checks before queueing, and the Hub again before showing it.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        is_valid_message_text(&self.text)
    }
}

/// The payload of an event of kind `team`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamName {
    pub team: String,
}

impl TeamName {
    /// The rule of the `team` setting, and no padding past its length.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.team.chars().count() <= MAX_IDENTITY_LENGTH
            && is_valid_identity_text(&self.team)
            && !has_direction_control(&self.team)
    }
}

/// The payload of an event of kind `name`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonName {
    pub name: String,
}

impl PersonName {
    /// Same rule as [`TeamName`].
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.name.chars().count() <= MAX_IDENTITY_LENGTH
            && is_valid_identity_text(&self.name)
            && !has_direction_control(&self.name)
    }
}

/// The payload of an event of kind `network_alert`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkAlert {
    /// What was blocked or flagged, for example a host name. Never a URL with a query, cookie or token.
    pub what: String,
    /// The file name of the picture taken at the alert, uploaded as a `snapshot` recording like the
    /// one of the `screenshot` command. Left out when no picture was taken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screenshot: Option<String>,
    /// When the picture shows the screen. The event's own time is when the firewall saw the request,
    /// so the two say how far apart the picture and the action are. Left out by older sticks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screenshot_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AccountActivityKind {
    /// A login; `account` is the account name.
    Login,
    /// A login under another account than the one before it.
    Switch,
    ProblemOpened,
    MessageOpened,
    Submission,
}

/// Whether an activity belongs to the marked contest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ContestRelation {
    Yes,
    No,
    /// The stick could not tell. The Hub decides, it does not read this as `no`.
    #[default]
    Unknown,
}

/// The payload of an event of kind `account`. Never a password, cookie or session id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountActivity {
    pub kind: AccountActivityKind,
    /// The judge, for example `vjudge` or `codeforces`.
    pub platform: String,
    /// The account name, when the stick saw it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// Problem or contest id, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default)]
    pub contest_related: ContestRelation,
}

/// The longest image version in a [`BootReport`].
pub const MAX_IMAGE_VERSION_LENGTH: usize = 128;
/// The most checks in one [`SelfTestReport`].
pub const MAX_SELF_TEST_CHECKS: usize = 64;
/// The longest check name.
pub const MAX_CHECK_NAME_LENGTH: usize = 128;
/// The longest check detail, in characters.
pub const MAX_CHECK_DETAIL_LENGTH: usize = 200;
/// The longest boot id: the kernel's is a 36-character UUID.
pub const MAX_BOOT_ID_LENGTH: usize = 64;
/// The largest evidence item an [`EvidenceRef`] may name.
pub const MAX_EVIDENCE_SIZE: u64 = 512 * 1024 * 1024;

/// 1 to [`MAX_BOOT_ID_LENGTH`] letters, digits or `-`: the shape of a kernel boot id.
#[must_use]
pub fn is_valid_boot_id(text: &str) -> bool {
    // A boot id names files and keys on both sides: no path, space or control character.
    (1..=MAX_BOOT_ID_LENGTH).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// One line of text the Hub shows: 1 to `max` characters, no control or direction character.
fn is_valid_line(text: &str, max: usize) -> bool {
    // A control or direction character could drive a terminal or hide text where it is shown.
    (1..=max).contains(&text.chars().count())
        && !text.chars().any(char::is_control)
        && !has_direction_control(text)
}

/// The payload of an event of kind `boot`: the first event of every boot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootReport {
    pub image_version: String,
    /// The stick's own report, which a changed OS can fake: see [`Protection`].
    pub protection: Protection,
    /// SHA-256 of what identifies this stick's hardware and image (W2c), 64 lowercase hex digits.
    pub fingerprint_sha256: String,
    /// The boot before this one, when the stick knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_boot_id: Option<String>,
    /// The previous boot ended with an orderly shutdown.
    pub clean_shutdown: bool,
}

impl BootReport {
    /// The stick checks before queueing, and the Hub again before storing it.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        is_valid_line(&self.image_version, MAX_IMAGE_VERSION_LENGTH)
            && is_valid_sha256(&self.fingerprint_sha256)
            && self
                .previous_boot_id
                .as_deref()
                .is_none_or(is_valid_boot_id)
    }
}

/// What started a self-test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SelfTestTrigger {
    Boot,
    Command,
    Schedule,
}

/// One check of a self-test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    /// Lowercase letters, digits, `.`, `_` and `-`, for example `lang.cpp` or
    /// `proxy.judge.codeforces.com`.
    pub name: String,
    pub ok: bool,
    /// What went wrong, in one line of at most [`MAX_CHECK_DETAIL_LENGTH`] characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub duration_ms: u64,
}

impl Check {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        // The name becomes a key in the Hub's views: a plain dotted name only.
        let name_ok = (1..=MAX_CHECK_NAME_LENGTH).contains(&self.name.len())
            && self.name.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
            });
        name_ok
            && self
                .detail
                .as_deref()
                .is_none_or(|d| is_valid_line(d, MAX_CHECK_DETAIL_LENGTH))
    }
}

/// The payload of an event of kind `self_test`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfTestReport {
    pub trigger: SelfTestTrigger,
    pub checks: Vec<Check>,
}

impl SelfTestReport {
    /// At most [`MAX_SELF_TEST_CHECKS`] checks, each valid.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.checks.len() <= MAX_SELF_TEST_CHECKS && self.checks.iter().all(Check::is_valid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FallbackState {
    Opened,
    Closed,
}

/// Why the fallback opened or closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FallbackReason {
    /// Opens it: the Hub and every judge were unreachable for the policy's time.
    HubAndJudgesUnreachable,
    /// Closes it: the Hub answered again.
    HubBack,
    /// Closes it: the contest window ended.
    ContestOver,
}

/// The payload of an event of kind `fallback`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FallbackReport {
    pub state: FallbackState,
    /// By the stick's clock.
    pub at: Timestamp,
    /// The Wi-Fi network the stick was on, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssid: Option<String>,
    /// SHA-256 of the access point's hardware address, so the Hub can tell access points apart
    /// without storing the address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bssid_sha256: Option<String>,
    pub reason: FallbackReason,
}

impl FallbackReport {
    /// Also refuses a reason that does not fit the state: only `hub_and_judges_unreachable` opens
    /// the fallback, and it never closes it.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let reason_fits = matches!(
            (self.state, self.reason),
            (
                FallbackState::Opened,
                FallbackReason::HubAndJudgesUnreachable
            ) | (
                FallbackState::Closed,
                FallbackReason::HubBack | FallbackReason::ContestOver
            )
        );
        reason_fits
            && self
                .ssid
                .as_deref()
                .is_none_or(|s| is_valid_ssid(s) && !has_direction_control(s))
            && self.bssid_sha256.as_deref().is_none_or(is_valid_sha256)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PauseState {
    Started,
    Ended,
}

/// The payload of an event of kind `pause`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PauseReport {
    pub state: PauseState,
    /// The `pause` or `resume` command that caused it. Always set for `started`; left out only when
    /// a pause ran out on its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command_id: Option<String>,
}

impl PauseReport {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        // Only a pause command starts a pause: a start without one is not an approved pause.
        if self.state == PauseState::Started && self.command_id.is_none() {
            return false;
        }
        // The Hub looks the command up by this id: only the shape it issues.
        self.command_id.as_deref().is_none_or(is_valid_command_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum EvidenceKind {
    Screenshot,
    Log,
    SelfTest,
}

/// The payload of an event of kind `evidence`: a reference to an item of the stick's evidence
/// log, never its content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceRef {
    /// SHA-256 of the item as written (encrypted), 64 lowercase hex digits.
    pub sha256: String,
    /// In bytes, at most [`MAX_EVIDENCE_SIZE`].
    pub size: u64,
    pub kind: EvidenceKind,
}

impl EvidenceRef {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        // The Hub reserves room for the item it will receive: the size must be a real one.
        is_valid_sha256(&self.sha256) && self.size <= MAX_EVIDENCE_SIZE
    }
}

/// Why events cannot be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum GapCause {
    /// The queue was full and refused them.
    Full,
    /// They were lost on the stick (a damaged queue file, a crash).
    Lost,
    /// The Hub asked for them with `resend` and the stick no longer has them.
    ResendMissing,
}

/// The payload of an event of kind `queue_gap`: the events `from_seq` to `to_seq` (inclusive) of
/// boot `boot_id` will never arrive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueGap {
    /// The boot the missing events belong to, when it is not the boot of this event: a `resend`
    /// can ask for the events of an earlier boot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot_id: Option<String>,
    pub from_seq: u64,
    pub to_seq: u64,
    pub cause: GapCause,
}

impl QueueGap {
    /// `from_seq` is at least 1, `to_seq` is not before it, and `boot_id` has the boot-id shape.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        // An empty or backwards range would mark no event, or the wrong ones, as lost.
        self.from_seq >= 1
            && self.to_seq >= self.from_seq
            && self.boot_id.as_deref().is_none_or(is_valid_boot_id)
    }
}

/// What prompted a device inventory report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum DeviceTrigger {
    Boot,
    Change,
    SelfTest,
}

/// The most devices the Hub can accept in one report.
pub const MAX_DEVICES: usize = 128;
/// The longest device bus, class or name, in characters.
pub const MAX_DEVICE_TEXT_LENGTH: usize = 80;
/// The most bytes the Hub accepts for one signed `devices` event body; heartbeats and older event
/// kinds keep the smaller 64 KiB bound. The count and text limits keep a valid report under it.
pub const MAX_DEVICES_EVENT_BYTES: usize = 160 * 1024;

/// One device seen by the stick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub bus: String,
    pub class: String,
    /// Two four-digit hexadecimal IDs separated by a colon, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor_product: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// SHA-256 of the device serial or MAC address, salted with the stick ID. Only the format is
    /// checked here: the payload carries no stick ID, so the Hub cannot tell an unsalted hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub serial_sha256: Option<String>,
    /// Whether the configured controls allow this device.
    pub allowed: bool,
    /// Whether the device was actually blocked.
    pub blocked: bool,
    /// `true` on the stick the running system booted from. Absent from sticks built before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot: Option<bool>,
    /// `true` for a part of the computer, `false` for something plugged in, absent when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal: Option<bool>,
}

impl Device {
    fn is_valid(&self) -> bool {
        is_valid_line(&self.bus, MAX_DEVICE_TEXT_LENGTH)
            && is_valid_line(&self.class, MAX_DEVICE_TEXT_LENGTH)
            && self.vendor_product.as_deref().is_none_or(|pair| {
                pair.split_once(':').is_some_and(|(vendor, product)| {
                    [vendor, product]
                        .into_iter()
                        .all(|id| id.len() == 4 && id.bytes().all(|b| b.is_ascii_hexdigit()))
                })
            })
            && self
                .name
                .as_deref()
                .is_none_or(|name| is_valid_line(name, MAX_DEVICE_TEXT_LENGTH))
            && self.serial_sha256.as_deref().is_none_or(is_valid_sha256)
    }
}

/// The payload of a [`Devices`](EventKind::Devices) event. A Hub built before this kind refuses
/// the whole event, so a stick sends it only to a Hub known to accept `devices` events.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceReport {
    pub trigger: DeviceTrigger,
    /// The stick's report of whether the configured device controls are in force.
    pub policy_in_force: bool,
    pub devices: Vec<Device>,
}

impl DeviceReport {
    /// The stick checks before queueing, and the Hub again before storing the inventory.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        // A report must fit the store, and the Hub displays device names, classes and buses.
        self.devices.len() <= MAX_DEVICES && self.devices.iter().all(Device::is_valid)
    }
}

/// SHA-256 of the compact JSON array of devices. Sort by each value in field declaration order,
/// using byte order for strings, absent values before present ones, and false before true. Write
/// fields in the same order, omitting absent values, with non-ASCII text written as raw UTF-8
/// (not `\uXXXX` escapes). The empty inventory hashes as `[]`.
#[must_use]
pub fn devices_sha256(devices: &[Device]) -> String {
    let mut sorted: Vec<_> = devices.iter().collect();
    sorted.sort_unstable_by_key(|&device| {
        (
            device.bus.as_str(),
            device.class.as_str(),
            device.vendor_product.as_deref(),
            device.name.as_deref(),
            device.serial_sha256.as_deref(),
            device.allowed,
            device.blocked,
            device.boot,
            device.internal,
        )
    });
    let encoded = serde_json::to_vec(&sorted).expect("a device inventory always serializes");
    crate::files::sha256_hex(&encoded)
}

/// The `prev_hash` of the first event of a boot.
pub const FIRST_PREV_HASH: &str = "";

/// The body of the Hub's 409 answer to an event it already holds. The agent matches it exactly to
/// tell a resend from a real conflict, so both sides must build it here.
#[must_use]
pub fn duplicate_event_body(seq: u64) -> String {
    format!("event {seq} was already received")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub stick_id: StickId,
    /// Changes at every boot. The chain starts again with each one.
    pub boot_id: String,
    /// Starts at 1 each boot and goes up by one.
    pub seq: u64,
    /// The hash of the previous event of this boot, or [`FIRST_PREV_HASH`] for the first.
    pub prev_hash: String,
    /// By the stick's clock. The Hub also records its own receive time.
    pub sent_at: Timestamp,
    pub kind: EventKind,
    /// What happened. Its shape depends on `kind` and is fixed with the capture rules (B.3, D.2).
    /// Never a password, a cookie or a session id.
    pub payload: Value,
}

impl Event {
    /// The bytes that are hashed and signed. Fields come out in a fixed order and the keys of the
    /// payload are sorted, so two programs get the same bytes for the same event.
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("an event always serializes")
    }
}

impl Event {
    /// What a heartbeat reports as the end of the chain when this is the last event of the boot.
    #[must_use]
    pub fn head(&self, hash: impl Fn(&[u8]) -> String) -> EventHead {
        EventHead {
            seq: self.seq,
            hash: hash(&self.canonical_bytes()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChainError {
    #[error("event {at} is for another stick or boot than the one before it")]
    Mixed { at: usize },
    #[error("event {at} has sequence {found}, expected {expected}: an event is missing")]
    Gap {
        at: usize,
        found: u64,
        expected: u64,
    },
    #[error("event {at} does not follow the one before it: that event was changed or replaced")]
    BrokenLink { at: usize },
}

/// Checks that `events`, all from one stick and one boot and in order, form an unbroken chain.
///
/// `start_seq` is the sequence number the first event must have: 1 for a whole boot, higher when
/// the list is a later part and `previous_hash` is the hash of the event just before it.
///
/// # Errors
/// The first problem found, with the position of the event in `events`.
pub fn verify_chain(
    events: &[Event],
    start_seq: u64,
    previous_hash: &str,
    hash: impl Fn(&[u8]) -> String,
) -> Result<(), ChainError> {
    let mut expected_prev = previous_hash.to_owned();
    // Counted up after each event only: `start_seq` may come from outside and be `u64::MAX`.
    let mut next_seq = Some(start_seq);
    for (at, event) in events.iter().enumerate() {
        // No number follows `u64::MAX`, so whatever comes after it is out of order.
        let expected_seq = next_seq.unwrap_or(u64::MAX);
        if let Some(first) = events.first()
            && (event.stick_id != first.stick_id || event.boot_id != first.boot_id)
        {
            return Err(ChainError::Mixed { at });
        }
        if next_seq.is_none() || event.seq != expected_seq {
            return Err(ChainError::Gap {
                at,
                found: event.seq,
                expected: expected_seq,
            });
        }
        if event.prev_hash != expected_prev {
            return Err(ChainError::BrokenLink { at });
        }
        expected_prev = hash(&event.canonical_bytes());
        next_seq = expected_seq.checked_add(1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn duplicate_event_body_is_the_wire_text() {
        assert_eq!(duplicate_event_body(7), "event 7 was already received");
    }

    /// A stand-in for SHA-256 that is enough to tell events apart.
    fn hash(bytes: &[u8]) -> String {
        let sum = bytes.iter().fold(0_u64, |acc, b| {
            acc.wrapping_mul(31).wrapping_add(u64::from(*b))
        });
        format!("{sum:016x}")
    }

    fn event(seq: u64, prev_hash: &str, user: &str) -> Event {
        Event {
            stick_id: StickId::parse("03c9f556").expect("id"),
            boot_id: "boot-1".to_owned(),
            seq,
            prev_hash: prev_hash.to_owned(),
            sent_at: "2026-11-12T10:00:00Z".parse().expect("time"),
            kind: EventKind::Login,
            payload: json!({ "username": user, "platform": "kilonova" }),
        }
    }

    /// `count` events, each pointing at the hash of the one before.
    fn chain(count: u64) -> Vec<Event> {
        let mut events: Vec<Event> = Vec::new();
        for seq in 1..=count {
            let prev = events.last().map_or_else(
                || FIRST_PREV_HASH.to_owned(),
                |e| hash(&e.canonical_bytes()),
            );
            events.push(event(seq, &prev, &format!("user{seq}")));
        }
        events
    }

    #[test]
    fn survives_a_round_trip_and_leaves_no_nulls() {
        let original = event(1, FIRST_PREV_HASH, "ana");
        let json = serde_json::to_value(&original).expect("serializes");
        assert_eq!(json["kind"], "login");
        assert_eq!(
            serde_json::from_value::<Event>(json).expect("valid"),
            original
        );
    }

    #[test]
    fn a_network_event_is_written_as_network() {
        let mut batch = event(1, FIRST_PREV_HASH, "ana");
        batch.kind = EventKind::Network;
        batch.payload = json!({ "entries": [] });
        let json = serde_json::to_value(&batch).expect("serializes");
        assert_eq!(json["kind"], "network");
        assert_eq!(serde_json::from_value::<Event>(json).expect("valid"), batch);
    }

    #[test]
    fn alert_and_account_payloads_are_written_and_read_with_optional_parts() {
        let alert = NetworkAlert {
            what: "chat.example.org".into(),
            screenshot: None,
            screenshot_at: None,
        };
        assert_eq!(
            serde_json::to_value(&alert).expect("json"),
            json!({ "what": "chat.example.org" })
        );
        let pictured: NetworkAlert = serde_json::from_value(json!({
            "what": "chat.example.org",
            "screenshot": "alert-blocked-1-1.jpg",
            "screenshot_at": "2026-11-10T09:30:00Z",
        }))
        .expect("json");
        assert!(pictured.screenshot_at.is_some());
        let account: AccountActivity =
            serde_json::from_value(json!({"kind": "switch", "platform": "vjudge"})).expect("json");
        assert_eq!(account.kind, AccountActivityKind::Switch);
        assert_eq!(account.contest_related, ContestRelation::Unknown);
        assert_eq!(
            serde_json::to_value(ContestRelation::No).expect("json"),
            json!("no")
        );
        let name = |name: &str| PersonName { name: name.into() };
        assert!(name("Ana Pop").is_valid());
        assert!(!name(" ").is_valid());
        assert!(!name(&"x".repeat(65)).is_valid());
        for (kind, text) in [
            (EventKind::Name, "name"),
            (EventKind::NetworkAlert, "network_alert"),
            (EventKind::Account, "account"),
        ] {
            assert_eq!(serde_json::to_value(kind).expect("json"), json!(text));
        }
    }

    #[test]
    fn messages_and_team_names_are_written_and_checked() {
        for (kind, name) in [(EventKind::Message, "message"), (EventKind::Team, "team")] {
            assert_eq!(serde_json::to_value(kind).expect("json"), name);
        }
        let message = StickMessage {
            text: "a\nb".into(),
        };
        assert_eq!(
            serde_json::to_value(&message).expect("json"),
            json!({ "text": "a\nb" })
        );
        let text = |text: &str| StickMessage { text: text.into() }.is_valid();
        assert!(message.is_valid() && text(&"x".repeat(500)));
        for bad in [
            "",
            &"x".repeat(501),
            "a\rb",
            "\u{1b}",
            "a\u{202e}fdp.exe",
            "\u{2067}x",
        ] {
            assert!(!text(bad), "{bad:?}");
        }

        let team = |team: &str| TeamName { team: team.into() };
        assert_eq!(
            serde_json::to_value(team("Team A")).expect("json"),
            json!({ "team": "Team A" })
        );
        assert!(team(&"x".repeat(64)).is_valid());
        let padded = format!("a{}", " ".repeat(64));
        for bad in ["", "   ", "a\nb", &"x".repeat(65), &padded, "Team\u{202e}A"] {
            assert!(!team(bad).is_valid(), "{bad:?}");
        }
        let name = PersonName {
            name: "Ana\u{2066}".into(),
        };
        assert!(!name.is_valid());
    }

    fn protection() -> Protection {
        Protection {
            secure_boot: true,
            verity: true,
            signed_uki: true,
            boot_mode: crate::heartbeat::BootMode::Uefi,
        }
    }

    fn boot_report() -> BootReport {
        BootReport {
            image_version: "ck-os 0.9.0".into(),
            protection: protection(),
            fingerprint_sha256: "ab".repeat(32),
            previous_boot_id: Some("7f1d2c3e-0b4a-4c55-9a64-1d2e3f405162".into()),
            clean_shutdown: true,
        }
    }

    #[test]
    fn the_new_kinds_are_written_in_snake_case() {
        for (kind, text) in [
            (EventKind::Boot, "boot"),
            (EventKind::SelfTest, "self_test"),
            (EventKind::Fallback, "fallback"),
            (EventKind::Pause, "pause"),
            (EventKind::Evidence, "evidence"),
            (EventKind::QueueGap, "queue_gap"),
        ] {
            assert_eq!(serde_json::to_value(kind).expect("json"), json!(text));
            assert_eq!(
                serde_json::from_value::<EventKind>(json!(text)).expect("known"),
                kind
            );
        }
    }

    #[test]
    fn a_boot_report_survives_a_round_trip_and_is_checked() {
        let report = boot_report();
        let json = serde_json::to_value(&report).expect("json");
        assert_eq!(json["protection"]["boot_mode"], "uefi");
        assert_eq!(
            serde_json::from_value::<BootReport>(json).expect("valid"),
            report
        );
        assert!(report.is_valid());
        let without = BootReport {
            previous_boot_id: None,
            ..boot_report()
        };
        assert!(
            !serde_json::to_string(&without)
                .expect("json")
                .contains("previous_boot_id")
        );
        let bad = [
            BootReport {
                image_version: String::new(),
                ..boot_report()
            },
            BootReport {
                image_version: "x".repeat(MAX_IMAGE_VERSION_LENGTH + 1),
                ..boot_report()
            },
            BootReport {
                image_version: "v\u{1b}[31m".into(),
                ..boot_report()
            },
            BootReport {
                fingerprint_sha256: "AB".repeat(32),
                ..boot_report()
            },
            BootReport {
                previous_boot_id: Some("../etc".into()),
                ..boot_report()
            },
            BootReport {
                previous_boot_id: Some("a".repeat(MAX_BOOT_ID_LENGTH + 1)),
                ..boot_report()
            },
        ];
        for report in bad {
            assert!(!report.is_valid(), "{report:?}");
        }
    }

    #[test]
    fn a_self_test_report_survives_a_round_trip_and_its_limits_are_refused() {
        let check = |name: &str, detail: Option<&str>| Check {
            name: name.into(),
            ok: detail.is_none(),
            detail: detail.map(Into::into),
            duration_ms: 12,
        };
        let report = SelfTestReport {
            trigger: SelfTestTrigger::Schedule,
            checks: vec![
                check("lang.cpp", None),
                check("proxy.judge.codeforces.com", Some("HTTP 502")),
            ],
        };
        let json = serde_json::to_value(&report).expect("json");
        assert_eq!(json["trigger"], "schedule");
        assert_eq!(
            json["checks"][0],
            json!({"name": "lang.cpp", "ok": true, "duration_ms": 12})
        );
        assert_eq!(
            serde_json::from_value::<SelfTestReport>(json).expect("valid"),
            report
        );
        assert!(report.is_valid());

        let one = |c: Check| SelfTestReport {
            trigger: SelfTestTrigger::Command,
            checks: vec![c],
        };
        assert!(one(check("a", Some(&"x".repeat(MAX_CHECK_DETAIL_LENGTH)))).is_valid());
        for bad in [
            check("", None),
            check("Lang.cpp", None),
            check("lang cpp", None),
            check(&"a".repeat(MAX_CHECK_NAME_LENGTH + 1), None),
            check("a", Some("")),
            check("a", Some(&"x".repeat(MAX_CHECK_DETAIL_LENGTH + 1))),
            check("a", Some("line\nbreak")),
            check("a", Some("x\u{202e}y")),
        ] {
            assert!(!one(bad.clone()).is_valid(), "{bad:?}");
        }
        let many = SelfTestReport {
            trigger: SelfTestTrigger::Boot,
            checks: vec![check("a", None); MAX_SELF_TEST_CHECKS + 1],
        };
        assert!(!many.is_valid());
        assert!(
            SelfTestReport {
                checks: vec![check("a", None); MAX_SELF_TEST_CHECKS],
                ..many
            }
            .is_valid()
        );
    }

    #[test]
    fn a_fallback_report_needs_a_reason_that_fits_its_state() {
        let report = |state, reason| FallbackReport {
            state,
            at: "2026-12-10T09:00:00Z".parse().expect("time"),
            ssid: Some("Venue".into()),
            bssid_sha256: Some("cd".repeat(32)),
            reason,
        };
        let opened = report(
            FallbackState::Opened,
            FallbackReason::HubAndJudgesUnreachable,
        );
        let json = serde_json::to_value(&opened).expect("json");
        assert_eq!(json["state"], "opened");
        assert_eq!(json["reason"], "hub_and_judges_unreachable");
        assert_eq!(
            serde_json::from_value::<FallbackReport>(json).expect("valid"),
            opened
        );
        assert!(opened.is_valid());
        assert!(report(FallbackState::Closed, FallbackReason::HubBack).is_valid());
        assert!(report(FallbackState::Closed, FallbackReason::ContestOver).is_valid());
        assert!(!report(FallbackState::Opened, FallbackReason::HubBack).is_valid());
        assert!(!report(FallbackState::Opened, FallbackReason::ContestOver).is_valid());
        assert!(
            !report(
                FallbackState::Closed,
                FallbackReason::HubAndJudgesUnreachable
            )
            .is_valid()
        );
        for ssid in [
            String::new(),
            "x".repeat(33),
            "a\u{1b}".into(),
            "a\u{2066}".into(),
        ] {
            let bad = FallbackReport {
                ssid: Some(ssid),
                ..opened.clone()
            };
            assert!(!bad.is_valid(), "{bad:?}");
        }
        let bad = FallbackReport {
            bssid_sha256: Some("00:11:22:33:44:55".into()),
            ..opened
        };
        assert!(!bad.is_valid());
    }

    #[test]
    fn a_pause_report_survives_a_round_trip_and_a_start_needs_its_command() {
        let pause = PauseReport {
            state: PauseState::Started,
            command_id: Some("c-1".into()),
        };
        assert_eq!(
            serde_json::to_value(&pause).expect("json"),
            json!({"state": "started", "command_id": "c-1"})
        );
        assert!(pause.is_valid());
        let ran_out = PauseReport {
            state: PauseState::Ended,
            command_id: None,
        };
        assert_eq!(
            serde_json::to_value(&ran_out).expect("json"),
            json!({"state": "ended"})
        );
        for bad in ["", "c 1", &"c".repeat(65)] {
            let report = PauseReport {
                command_id: Some(bad.into()),
                ..pause.clone()
            };
            assert!(!report.is_valid(), "{bad:?}");
        }
        assert!(ran_out.is_valid());
        let unapproved = PauseReport {
            state: PauseState::Started,
            command_id: None,
        };
        assert!(!unapproved.is_valid());
    }

    #[test]
    fn an_evidence_reference_survives_a_round_trip_and_its_size_is_capped() {
        let evidence = EvidenceRef {
            sha256: "ef".repeat(32),
            size: 2048,
            kind: EvidenceKind::SelfTest,
        };
        let json = serde_json::to_value(&evidence).expect("json");
        assert_eq!(json["kind"], "self_test");
        assert_eq!(
            serde_json::from_value::<EvidenceRef>(json).expect("valid"),
            evidence
        );
        assert!(evidence.is_valid());
        assert!(
            EvidenceRef {
                size: MAX_EVIDENCE_SIZE,
                ..evidence.clone()
            }
            .is_valid()
        );
        assert!(
            !EvidenceRef {
                size: MAX_EVIDENCE_SIZE + 1,
                ..evidence.clone()
            }
            .is_valid()
        );
        assert!(
            !EvidenceRef {
                sha256: "ef".repeat(31),
                ..evidence
            }
            .is_valid()
        );
    }

    #[test]
    fn a_queue_gap_survives_a_round_trip_and_names_a_real_range() {
        let gap = QueueGap {
            boot_id: None,
            from_seq: 5,
            to_seq: 9,
            cause: GapCause::ResendMissing,
        };
        assert_eq!(
            serde_json::to_value(&gap).expect("json"),
            json!({"from_seq": 5, "to_seq": 9, "cause": "resend_missing"})
        );
        assert!(gap.is_valid());
        let earlier = QueueGap {
            boot_id: Some("7f1d2c3e-0b4a-4c55-9a64-1d2e3f405162".into()),
            ..gap.clone()
        };
        assert_eq!(
            serde_json::to_value(&earlier).expect("json")["boot_id"],
            "7f1d2c3e-0b4a-4c55-9a64-1d2e3f405162"
        );
        assert!(earlier.is_valid());
        assert!(
            !QueueGap {
                boot_id: Some("../b".into()),
                ..gap.clone()
            }
            .is_valid()
        );
        assert!(
            QueueGap {
                to_seq: 5,
                ..gap.clone()
            }
            .is_valid()
        );
        assert!(
            !QueueGap {
                from_seq: 0,
                ..gap.clone()
            }
            .is_valid()
        );
        assert!(!QueueGap { to_seq: 4, ..gap }.is_valid());
    }

    /// An older Hub refuses a kind it does not know, and the stick then drops the event for good:
    /// the Hub must be updated before sticks that send a new kind.
    #[test]
    fn an_event_of_an_unknown_kind_does_not_parse() {
        let mut json = serde_json::to_value(event(1, FIRST_PREV_HASH, "ana")).expect("serializes");
        json["kind"] = "from_the_future".into();
        assert!(serde_json::from_value::<Event>(json).is_err());
    }

    /// Written by the `chrono` version. Re-serializing must give the same bytes, or the hashes of
    /// events already sent would stop matching.
    #[test]
    fn an_event_from_before_the_time_crate_swap_keeps_its_bytes() {
        let old = r#"{"stick_id":"03c9f556","boot_id":"boot-1","seq":2,"prev_hash":"ab","sent_at":"2026-11-12T10:00:00.250Z","kind":"login","payload":{"platform":"kilonova","username":"ana"}}"#;
        let parsed: Event = serde_json::from_str(old).expect("old event");
        assert_eq!(parsed.canonical_bytes(), old.as_bytes());
    }

    #[test]
    fn the_bytes_do_not_depend_on_the_order_the_payload_was_written_in() {
        let mut a = event(1, FIRST_PREV_HASH, "ana");
        let mut b = a.clone();
        a.payload = json!({ "username": "ana", "platform": "kilonova" });
        b.payload = json!({ "platform": "kilonova", "username": "ana" });
        assert_eq!(a.canonical_bytes(), b.canonical_bytes());
    }

    #[test]
    fn an_unbroken_chain_passes_and_a_later_part_can_continue_an_earlier_one() {
        let events = chain(4);
        assert_eq!(verify_chain(&events, 1, FIRST_PREV_HASH, hash), Ok(()));
        assert_eq!(verify_chain(&[], 1, FIRST_PREV_HASH, hash), Ok(()));

        let before = hash(&events[1].canonical_bytes());
        assert_eq!(verify_chain(&events[2..], 3, &before, hash), Ok(()));
    }

    #[test]
    fn the_last_sequence_number_does_not_overflow() {
        assert_eq!(verify_chain(&[], u64::MAX, FIRST_PREV_HASH, hash), Ok(()));
        let last = event(u64::MAX, FIRST_PREV_HASH, "ana");
        let one = std::slice::from_ref(&last);
        assert_eq!(verify_chain(one, u64::MAX, FIRST_PREV_HASH, hash), Ok(()));
        let mut after = last.clone();
        after.prev_hash = hash(&last.canonical_bytes());
        assert_eq!(
            verify_chain(&[last, after], u64::MAX, FIRST_PREV_HASH, hash),
            Err(ChainError::Gap {
                at: 1,
                found: u64::MAX,
                expected: u64::MAX
            })
        );
    }

    /// The head a heartbeat reports is what the next event carries as `prev_hash`, so the Hub can
    /// compare the two without any new rule.
    #[test]
    fn the_head_of_the_chain_is_the_prev_hash_of_the_next_event() {
        let events = chain(3);
        let head = events[1].head(hash);
        assert_eq!(head.seq, 2);
        assert_eq!(head.hash, events[2].prev_hash);
    }

    #[test]
    fn a_missing_event_is_a_gap() {
        let mut events = chain(4);
        events.remove(1);
        assert_eq!(
            verify_chain(&events, 1, FIRST_PREV_HASH, hash),
            Err(ChainError::Gap {
                at: 1,
                found: 3,
                expected: 2
            })
        );
    }

    #[test]
    fn a_changed_event_breaks_the_link_after_it() {
        let mut events = chain(4);
        events[1].payload = json!({ "username": "someone else", "platform": "kilonova" });
        assert_eq!(
            verify_chain(&events, 1, FIRST_PREV_HASH, hash),
            Err(ChainError::BrokenLink { at: 2 })
        );
    }

    #[test]
    fn a_first_event_that_claims_a_previous_one_and_mixed_boots_are_refused() {
        let events = vec![event(1, "deadbeef", "ana")];
        assert_eq!(
            verify_chain(&events, 1, FIRST_PREV_HASH, hash),
            Err(ChainError::BrokenLink { at: 0 })
        );

        let mut events = chain(3);
        events[2].boot_id = "boot-2".to_owned();
        assert_eq!(
            verify_chain(&events, 1, FIRST_PREV_HASH, hash),
            Err(ChainError::Mixed { at: 2 })
        );
    }
}
