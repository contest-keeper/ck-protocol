//! What a stick reports besides heartbeats: a login, a submission, a batch of network activity.
//!
//! Every event carries the hash of the one before it in the same boot, so the Hub can see that
//! an event is missing or was changed. This crate holds only the data and the check; the hash
//! function is passed in, because hashing belongs to `ck-crypto`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::command::is_valid_message_text;
use crate::heartbeat::EventHead;
use crate::ids::StickId;
use crate::time::Timestamp;
use crate::validation::{MAX_IDENTITY_LENGTH, has_direction_control, is_valid_identity_text};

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

/// The `prev_hash` of the first event of a boot.
pub const FIRST_PREV_HASH: &str = "";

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
        };
        assert_eq!(
            serde_json::to_value(&alert).expect("json"),
            json!({ "what": "chat.example.org" })
        );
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
