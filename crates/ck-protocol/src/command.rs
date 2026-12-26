//! What the Hub can tell a stick to do, and what the stick says back.
//!
//! The design, the checks and the replay rule are in `docs/commands.md`. This module holds the data
//! and the checks that need no secret; signing is in `ck-crypto`.

use serde::{Deserialize, Serialize};

use crate::allowed_sites::validate_allowed_sites;
use crate::capability;
use crate::contest::{ContestWindow, is_valid_vjudge_contests};
use crate::event::is_valid_boot_id;
use crate::identity::IdentityRequired;
use crate::ids::StickId;
use crate::time::Timestamp;
use crate::validation::has_direction_control;

/// A command may be valid for at most this long.
pub const MAX_LIFETIME_S: i64 = 3600;

/// How far ahead of the stick's clock `issued_at` may be.
pub const CLOCK_SKEW_S: i64 = 300;

pub const MAX_MESSAGE_LENGTH: usize = 500;

const MAX_ID_LENGTH: usize = 64;

/// `to_seq - from_seq` of a `resend` is below this: at most this many events at once.
pub const MAX_RESEND_SPAN: u64 = 20_000;
/// The longest `pause`, in minutes.
pub const MAX_PAUSE_MINUTES: u16 = 120;
/// The longest `pause` reason, in characters.
pub const MAX_PAUSE_REASON_LENGTH: usize = 200;
/// The longest contest window `set_contest_window` may set, in seconds: 14 days.
pub const MAX_CONTEST_WINDOW_S: i64 = 14 * 24 * 3600;
/// The most contests `set_vjudge_contests` may name.
pub const MAX_VJUDGE_CONTESTS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Action {
    /// Shown as a desktop notification.
    Message {
        text: String,
    },
    LockScreen,
    UnlockScreen,
    Shutdown,
    /// Take one picture of the screen and upload it as a `snapshot` recording named
    /// [`screenshot_file`]. Send it only to a stick whose heartbeat has `screenshot`.
    Screenshot,
    /// Start the screen recorder now, with the mode in the stick's settings. A stick whose settings say
    /// `off` refuses: this never turns recording on where the settings do not allow it. Send it only to
    /// a stick whose heartbeat has `recording_control`.
    StartRecording,
    /// Stop the screen recorder until the next start or boot. Same capability as `start_recording`.
    StopRecording,
    /// The organiser's complete list of extra allowed websites, a full replace: the same list again
    /// changes nothing and an empty list clears it. The stick adds it on top of the settings file's
    /// list, never removes an entry of that list, keeps it until the next `set_allowed_sites` and
    /// reports its hash as `allowed_sites_sha256`. Every entry must pass
    /// [`validate_allowed_sites`]. Send it only to a stick whose heartbeat has `allowed_sites_sha256`.
    SetAllowedSites {
        sites: Vec<String>,
    },
    /// Replaces everything the stick's proxy allows with `sites`, the entries of the settings file
    /// and of the image included. An empty list blocks every site. Wins over `set_allowed_sites`,
    /// whose list is kept but unused, until the next `replace_allowed_sites` or
    /// `reset_allowed_sites`. Every entry must pass [`validate_allowed_sites`]. Send it only to a
    /// stick whose heartbeat has `firewall`.
    ReplaceAllowedSites {
        sites: Vec<String>,
    },
    /// Removes the list of `replace_allowed_sites`: the stick goes back to its own list (settings
    /// or image) with the `set_allowed_sites` list on top. Same capability.
    ResetAllowedSites,
    /// Change what the stick asks at startup, like lock and unlock. Takes effect at the next boot
    /// and is kept until the next `set_identity_required`. Send it only to a stick whose heartbeat
    /// has `identity_required`.
    SetIdentityRequired {
        mode: IdentityRequired,
    },
    /// Send again the events `from_seq` to `to_seq` (inclusive) of boot `boot_id` that the Hub is
    /// missing. At most [`MAX_RESEND_SPAN`] events at once. An event the stick no longer has is
    /// reported as a `queue_gap` with cause `resend_missing` and this `boot_id`. Capability `resend`.
    Resend {
        boot_id: String,
        from_seq: u64,
        to_seq: u64,
    },
    /// Run the self-test now and report it as a `self_test` event with trigger `command`.
    /// Capability `self_test`.
    SelfTest,
    /// Pause the contest on this stick for 1 to [`MAX_PAUSE_MINUTES`] minutes: the stick reports
    /// it with `pause` events. `reason` is shown to the contestant, at most
    /// [`MAX_PAUSE_REASON_LENGTH`] characters. Capability `pause`.
    Pause {
        minutes: u16,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// End a pause before its time. Capability `pause`.
    Resume,
    /// The contest window in force, in UTC. Wins over the settings' window until newer settings
    /// arrive. At most [`MAX_CONTEST_WINDOW_S`] long. Capability `countdown`.
    SetContestWindow {
        start: Timestamp,
        end: Timestamp,
    },
    /// An organiser's note. The stick appends it to its evidence log and does not show it.
    /// Capability `evidence`.
    Note {
        text: String,
    },
    /// The vJudge contests of this contestant, a full replace: on vjudge.net the app opens only
    /// their pages and what those need. An empty list removes the limit. Must pass
    /// [`is_valid_vjudge_contests`]. Capability `vjudge_contests`.
    SetVjudgeContests {
        ids: Vec<u64>,
    },
}

impl Action {
    /// The name in [`capability`] a stick must list in its heartbeat before the Hub sends it
    /// this action. `None` for the actions from before capabilities, which have their own heartbeat
    /// field (see `docs/commands.md`).
    #[must_use]
    pub fn capability(&self) -> Option<&'static str> {
        match self {
            Self::Resend { .. } => Some(capability::RESEND),
            Self::SelfTest => Some(capability::SELF_TEST),
            Self::Pause { .. } | Self::Resume => Some(capability::PAUSE),
            Self::SetContestWindow { .. } => Some(capability::COUNTDOWN),
            Self::Note { .. } => Some(capability::EVIDENCE),
            Self::SetVjudgeContests { .. } => Some(capability::VJUDGE_CONTESTS),
            Self::Message { .. }
            | Self::LockScreen
            | Self::UnlockScreen
            | Self::Shutdown
            | Self::Screenshot
            | Self::StartRecording
            | Self::StopRecording
            | Self::SetAllowedSites { .. }
            | Self::ReplaceAllowedSites { .. }
            | Self::ResetAllowedSites
            | Self::SetIdentityRequired { .. } => None,
        }
    }
}

/// The file name of the picture a stick uploads for the screenshot command `command_id`: how the
/// Hub finds the picture of a command.
#[must_use]
pub fn screenshot_file(command_id: &str) -> String {
    format!("screenshot-{command_id}.jpg")
}

/// 1 to 64 letters, digits or `-`: the shape of a command id (the Hub uses a UUID).
#[must_use]
pub fn is_valid_command_id(id: &str) -> bool {
    (1..=MAX_ID_LENGTH).contains(&id.len())
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// 1 to [`MAX_MESSAGE_LENGTH`] characters, no control characters besides line breaks. Holds for
/// messages in both directions.
#[must_use]
pub fn is_valid_message_text(text: &str) -> bool {
    // A control character could drive a terminal or hide text in whatever shows the message.
    (1..=MAX_MESSAGE_LENGTH).contains(&text.chars().count())
        && !text.chars().any(|c| c.is_control() && c != '\n')
        && !has_direction_control(text)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Command {
    /// Unique per command; the stick runs each id once.
    pub id: String,
    pub stick_id: StickId,
    pub issued_at: Timestamp,
    pub expires_at: Timestamp,
    pub action: Action,
}

impl Command {
    /// The bytes that are signed: the compact JSON of the command, fields in a fixed order.
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("a command always serializes")
    }

    /// [`Self::canonical_bytes`] behind [`COMMAND_SIGNATURE_DOMAIN`]: what the tagged signature covers.
    #[must_use]
    pub fn tagged_bytes(&self) -> Vec<u8> {
        [COMMAND_SIGNATURE_DOMAIN, &self.canonical_bytes()].concat()
    }

    /// Everything that can be checked without the secret. `now` is the stick's clock.
    ///
    /// # Errors
    /// The first reason the stick must not run this command.
    pub fn check(&self, stick: &StickId, now: Timestamp) -> Result<(), Refusal> {
        if &self.stick_id != stick {
            return Err(Refusal::WrongStick);
        }
        let issued = self.issued_at.as_offset_date_time();
        let expires = self.expires_at.as_offset_date_time();
        let now = now.as_offset_date_time();
        if expires <= now {
            return Err(Refusal::Expired);
        }
        // A clock within five minutes of the last representable date would make a plain `+` panic.
        let latest_issue = now
            .checked_add(time::Duration::seconds(CLOCK_SKEW_S))
            .unwrap_or(time::OffsetDateTime::new_utc(
                time::Date::MAX,
                time::Time::MAX,
            ));
        if issued > latest_issue {
            return Err(Refusal::NotYetValid);
        }
        if expires <= issued || expires - issued > time::Duration::seconds(MAX_LIFETIME_S) {
            return Err(Refusal::BadLifetime);
        }
        if !self.is_well_formed() {
            return Err(Refusal::Malformed);
        }
        Ok(())
    }

    fn is_well_formed(&self) -> bool {
        let id_ok = is_valid_command_id(&self.id);
        let action_ok = match &self.action {
            Action::Message { text } | Action::Note { text } => is_valid_message_text(text),
            // A wide range would make the stick read and send its whole queue at once.
            Action::Resend {
                boot_id,
                from_seq,
                to_seq,
            } => {
                is_valid_boot_id(boot_id)
                    && *from_seq >= 1
                    && to_seq >= from_seq
                    && to_seq - from_seq < MAX_RESEND_SPAN
            }
            // A pause stops the contest clock for one contestant: it stays short and its text
            // is shown on the stick.
            Action::Pause { minutes, reason } => {
                (1..=MAX_PAUSE_MINUTES).contains(minutes)
                    && reason.as_deref().is_none_or(|r| {
                        is_valid_message_text(r) && r.chars().count() <= MAX_PAUSE_REASON_LENGTH
                    })
            }
            // The window starts the recorder and closes the fallback: it must be a real window.
            Action::SetContestWindow { start, end } => ContestWindow {
                start: *start,
                end: *end,
            }
            .is_valid(),
            Action::SetVjudgeContests { ids } => is_valid_vjudge_contests(ids),
            // A stick must never hand the proxy an entry the Hub would not have signed.
            Action::SetAllowedSites { sites } | Action::ReplaceAllowedSites { sites } => {
                validate_allowed_sites(sites).is_ok()
            }
            _ => true,
        };
        id_ok && action_ok
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedCommand {
    pub command: Command,
    /// Lowercase hex HMAC-SHA256 of `command.canonical_bytes()`. The only signature a stick built
    /// before `tagged_signature` checks, so it stays until every stick has the new check. A Hub that
    /// has dropped it leaves it out (read as empty), and then only a valid `tagged_signature` lets
    /// the command pass.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub signature: String,
    /// Lowercase hex HMAC-SHA256 of [`COMMAND_SIGNATURE_DOMAIN`] followed by
    /// `command.canonical_bytes()`. A signature made for a command cannot be taken for the
    /// signature of a heartbeat, an event or an upload, whose bytes are signed with the same key.
    /// When it is present it is the one that is checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tagged_signature: Option<String>,
}

/// What is signed in front of a command's bytes in [`SignedCommand::tagged_signature`].
pub const COMMAND_SIGNATURE_DOMAIN: &[u8] = b"ck-command-v1\n";

/// Why a stick did not run a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Refusal {
    #[error("the signature is not valid")]
    BadSignature,
    #[error("the command is for another stick")]
    WrongStick,
    #[error("the command has expired")]
    Expired,
    #[error("the command is dated in the future")]
    NotYetValid,
    #[error("the command is valid for longer than an hour, or ends before it starts")]
    BadLifetime,
    #[error("the command was already run")]
    Replayed,
    #[error("the command id, text or site list is not valid")]
    Malformed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AckResult {
    Ok,
    Refused,
    Failed,
}

/// The payload of an event of kind `command_ack`. It never repeats the message text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandAck {
    pub command_id: String,
    pub result: AckResult,
    /// Set when `result` is `refused`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<Refusal>,
}

/// The Hub's answer to a heartbeat.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HeartbeatReply {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<SignedCommand>,
    /// The Hub's clock when it answered. The stick shows the countdown by it and reports its own
    /// clock difference as `Heartbeat::clock_offset_ms`. Not signed: it only changes what the
    /// countdown displays, never when the contest window opens or closes. An older stick ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hub_time: Option<Timestamp>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().expect("time")
    }

    fn stick() -> StickId {
        StickId::parse("03c9f556").expect("id")
    }

    fn command(action: Action) -> Command {
        Command {
            id: "c-1".to_owned(),
            stick_id: stick(),
            issued_at: at("2026-11-18T10:00:00Z"),
            expires_at: at("2026-11-18T10:05:00Z"),
            action,
        }
    }

    #[test]
    fn actions_are_written_with_a_type_tag() {
        let message = command(Action::Message { text: "hi".into() });
        let json = serde_json::to_value(message).expect("json");
        assert_eq!(
            json["action"],
            serde_json::json!({"type": "message", "text": "hi"})
        );
        let json = serde_json::to_value(command(Action::LockScreen)).expect("json");
        assert_eq!(json["action"], serde_json::json!({"type": "lock_screen"}));
        let json = serde_json::to_value(command(Action::Shutdown)).expect("json");
        assert_eq!(json["action"], serde_json::json!({"type": "shutdown"}));
        let json = serde_json::to_value(command(Action::Screenshot)).expect("json");
        assert_eq!(json["action"], serde_json::json!({"type": "screenshot"}));
        assert_eq!(screenshot_file("c-1"), "screenshot-c-1.jpg");
        for (action, name) in [
            (Action::StartRecording, "start_recording"),
            (Action::StopRecording, "stop_recording"),
        ] {
            let json = serde_json::to_value(command(action.clone())).expect("json");
            assert_eq!(json["action"], serde_json::json!({ "type": name }));
            let back: Action = serde_json::from_value(json["action"].clone()).expect("known");
            assert_eq!(back, action);
        }
    }

    #[test]
    fn set_identity_required_is_written_with_its_mode() {
        let action = Action::SetIdentityRequired {
            mode: IdentityRequired::Team,
        };
        let json = serde_json::to_value(command(action.clone())).expect("json");
        assert_eq!(
            json["action"],
            serde_json::json!({"type": "set_identity_required", "mode": "team"})
        );
        let back: Action = serde_json::from_value(json["action"].clone()).expect("known");
        assert_eq!(back, action);
        // Only the three modes exist: "both" must not parse.
        let both = serde_json::json!({"type": "set_identity_required", "mode": "both"});
        assert!(serde_json::from_value::<Action>(both).is_err());
    }

    #[test]
    fn a_replacing_list_is_written_checked_and_distinct_from_the_added_one() {
        let json = serde_json::json!({"type": "replace_allowed_sites", "sites": ["a.org"]});
        let action: Action = serde_json::from_value(json.clone()).expect("action");
        assert_eq!(serde_json::to_value(&action).expect("json"), json);
        assert_eq!(
            serde_json::to_value(Action::ResetAllowedSites).expect("json"),
            serde_json::json!({"type": "reset_allowed_sites"})
        );
        // A replacement without a list must not read as "block nothing" or as a reset.
        let bare = serde_json::json!({"type": "replace_allowed_sites"});
        assert!(serde_json::from_value::<Action>(bare).is_err());
        let check = |sites: &[&str]| {
            command(Action::ReplaceAllowedSites {
                sites: sites.iter().map(|s| (*s).to_owned()).collect(),
            })
            .check(&stick(), at("2026-11-18T10:01:00Z"))
        };
        assert_eq!(check(&[]), Ok(()));
        assert_eq!(check(&["a.org", "*.b.org"]), Ok(()));
        for bad in [&["*.com"][..], &["a.org", "a.org"], &["a.org\n.com"]] {
            assert_eq!(check(bad), Err(Refusal::Malformed), "{bad:?}");
        }
    }

    #[test]
    fn set_allowed_sites_is_written_with_its_list() {
        let action = Action::SetAllowedSites {
            sites: vec!["example.org".into(), "*.judge.example.org".into()],
        };
        let json = serde_json::to_value(command(action.clone())).expect("json");
        assert_eq!(
            json["action"],
            serde_json::json!({"type": "set_allowed_sites", "sites": ["example.org", "*.judge.example.org"]})
        );
        let back: Action = serde_json::from_value(json["action"].clone()).expect("known");
        assert_eq!(back, action);
        // An empty list is a command too: it clears the overlay.
        let empty = serde_json::json!({"type": "set_allowed_sites", "sites": []});
        let back: Action = serde_json::from_value(empty).expect("known");
        assert_eq!(back, Action::SetAllowedSites { sites: vec![] });
        // The list is required: a missing one must not read as "clear everything".
        assert!(
            serde_json::from_value::<Action>(serde_json::json!({"type": "set_allowed_sites"}))
                .is_err()
        );
    }

    #[test]
    fn set_allowed_sites_is_checked_like_any_command_and_its_list_is_validated() {
        let now = at("2026-11-18T10:01:00Z");
        let good = command(Action::SetAllowedSites {
            sites: vec!["example.org".into()],
        });
        assert_eq!(good.check(&stick(), now), Ok(()));
        let clear = command(Action::SetAllowedSites { sites: vec![] });
        assert_eq!(clear.check(&stick(), now), Ok(()));
        // The one-hour lifetime still applies: the stick keeps the result, not the command.
        let mut long = good.clone();
        long.expires_at = at("2026-11-18T11:00:01Z");
        assert_eq!(long.check(&stick(), now), Err(Refusal::BadLifetime));
        for bad in ["127.0.0.1", "*.com", "localhost", "Example.org", "a.org:80"] {
            let c = command(Action::SetAllowedSites {
                sites: vec![bad.into()],
            });
            assert_eq!(c.check(&stick(), now), Err(Refusal::Malformed), "{bad}");
        }
        let twice = command(Action::SetAllowedSites {
            sites: vec!["a.org".into(), "a.org".into()],
        });
        assert_eq!(twice.check(&stick(), now), Err(Refusal::Malformed));
    }

    #[test]
    fn an_unknown_action_is_not_read_so_an_old_stick_runs_nothing() {
        // What an agent that predates `set_allowed_sites` sees: the command does not parse, so it
        // is never run.
        let json = serde_json::json!({"type": "set_allowed_sites_v9", "sites": []});
        assert!(serde_json::from_value::<Action>(json).is_err());
    }

    #[test]
    fn an_unlock_command_round_trips_with_the_same_type_tag() {
        let action = serde_json::json!({"type": "unlock_screen"});
        let unlock: Action = serde_json::from_value(action.clone()).expect("known action");
        let command = command(unlock);
        assert_eq!(command.check(&stick(), at("2026-11-18T10:01:00Z")), Ok(()));
        assert_eq!(
            serde_json::to_value(command).expect("json")["action"],
            action
        );
    }

    #[test]
    fn a_fresh_command_for_this_stick_passes() {
        let c = command(Action::Shutdown);
        assert_eq!(c.check(&stick(), at("2026-11-18T10:01:00Z")), Ok(()));
        // The stick's clock a little behind the Hub's is fine.
        assert_eq!(c.check(&stick(), at("2026-11-18T09:57:00Z")), Ok(()));
    }

    #[test]
    fn refuses_other_sticks_expired_and_future_commands() {
        let c = command(Action::LockScreen);
        let other = StickId::parse("other").expect("id");
        let now = at("2026-11-18T10:01:00Z");
        assert_eq!(c.check(&other, now), Err(Refusal::WrongStick));
        assert_eq!(
            c.check(&stick(), at("2026-11-18T10:05:00Z")),
            Err(Refusal::Expired)
        );
        assert_eq!(
            c.check(&stick(), at("2026-11-18T09:50:00Z")),
            Err(Refusal::NotYetValid)
        );
    }

    #[test]
    fn a_clock_at_the_end_of_the_calendar_refuses_instead_of_panicking() {
        let c = command(Action::LockScreen);
        let end = at("9999-12-31T23:59:59Z");
        assert_eq!(c.check(&stick(), end), Err(Refusal::Expired));
        let mut late = command(Action::LockScreen);
        late.issued_at = at("9999-12-31T23:59:00Z");
        late.expires_at = at("9999-12-31T23:59:58Z");
        assert_eq!(late.check(&stick(), at("9999-12-31T23:58:00Z")), Ok(()));
        assert_eq!(
            late.check(&stick(), at("9999-12-31T23:59:59Z")),
            Err(Refusal::Expired)
        );
    }

    #[test]
    fn refuses_a_lifetime_over_an_hour_and_bad_text() {
        let now = at("2026-11-18T10:01:00Z");
        let mut c = command(Action::LockScreen);
        c.expires_at = at("2026-11-18T11:00:01Z");
        assert_eq!(c.check(&stick(), now), Err(Refusal::BadLifetime));

        let long = command(Action::Message {
            text: "x".repeat(501),
        });
        assert_eq!(long.check(&stick(), now), Err(Refusal::Malformed));
        let empty = command(Action::Message {
            text: String::new(),
        });
        assert_eq!(empty.check(&stick(), now), Err(Refusal::Malformed));
        let mut bad_id = command(Action::Shutdown);
        bad_id.id = "a b".to_owned();
        assert_eq!(bad_id.check(&stick(), now), Err(Refusal::Malformed));
    }

    /// Why the Hub sends a new action only to a stick that advertises it: read as a whole, a reply
    /// with an action from a newer Hub loses the other commands too.
    #[test]
    fn a_whole_reply_with_an_unknown_action_does_not_parse() {
        let known = SignedCommand {
            command: command(Action::LockScreen),
            signature: "00".to_owned(),
            tagged_signature: None,
        };
        let mut unknown = serde_json::to_value(&known).expect("json");
        unknown["command"]["action"]["type"] = "from_the_future".into();
        let reply = serde_json::json!({ "commands": [unknown, known] });
        assert!(serde_json::from_value::<HeartbeatReply>(reply).is_err());
    }

    /// Every body a stick signs with its token, and the command a Hub signs with the same token,
    /// must be unreadable as each other's type, or a signature made for one could be replayed as
    /// the other. Nothing in the signed bytes says which message it is, so this shape check is
    /// what keeps them apart for the legacy signature; the tag does it for the new one.
    #[test]
    fn a_command_and_the_bodies_a_stick_signs_cannot_be_read_as_each_other() {
        let heartbeat = r#"{"stick_id":"03c9f556","boot_id":"b","seq":3,"sent_at":"2026-11-10T09:30:00Z","uptime_s":45,"hostname":"h","image_version":"v","config_sha256":"0","team":"T","site":"S","recording":{"mode":"low","state":"recording"}}"#;
        let event = r#"{"stick_id":"03c9f556","boot_id":"b","seq":1,"prev_hash":"","sent_at":"2026-11-10T09:30:00Z","kind":"login","payload":{}}"#;
        let command = String::from_utf8(command(Action::Shutdown).canonical_bytes()).expect("text");
        for (text, is_command) in [(heartbeat, false), (event, false), (command.as_str(), true)] {
            assert_eq!(
                serde_json::from_str::<Command>(text).is_ok(),
                is_command,
                "{text}"
            );
            assert_eq!(
                serde_json::from_str::<crate::Heartbeat>(text).is_ok(),
                text == heartbeat,
                "{text}"
            );
            assert_eq!(
                serde_json::from_str::<crate::Event>(text).is_ok(),
                text == event,
                "{text}"
            );
        }
    }

    #[test]
    fn a_reply_from_before_the_tagged_signature_still_reads() {
        let old = r#"{"commands":[{"command":{"id":"c-1","stick_id":"03c9f556","issued_at":"2026-11-18T10:00:00Z","expires_at":"2026-11-18T10:05:00Z","action":{"type":"shutdown"}},"signature":"00"}]}"#;
        let reply: HeartbeatReply = serde_json::from_str(old).expect("old reply");
        assert_eq!(reply.commands[0].tagged_signature, None);
        assert_eq!(serde_json::to_string(&reply).expect("json"), old);
    }

    #[test]
    fn a_command_without_the_plain_signature_reads_and_only_the_tag_can_vouch_for_it() {
        let text = r#"{"command":{"id":"c-1","stick_id":"03c9f556","issued_at":"2026-11-18T10:00:00Z","expires_at":"2026-11-18T10:05:00Z","action":{"type":"shutdown"}},"tagged_signature":"00"}"#;
        let signed: SignedCommand = serde_json::from_str(text).expect("tag only");
        assert_eq!(signed.signature, "");
        assert_eq!(serde_json::to_string(&signed).expect("json"), text);
    }

    #[test]
    fn an_empty_reply_has_no_commands_and_an_ack_leaves_out_nulls() {
        assert_eq!(
            serde_json::to_string(&HeartbeatReply::default()).expect("json"),
            "{}"
        );
        let reply: HeartbeatReply = serde_json::from_str("{}").expect("valid");
        assert_eq!(reply.commands, []);
        assert_eq!(reply.hub_time, None);
        let ack = CommandAck {
            command_id: "c-1".into(),
            result: AckResult::Ok,
            refusal: None,
        };
        assert_eq!(
            serde_json::to_string(&ack).expect("json"),
            r#"{"command_id":"c-1","result":"ok"}"#
        );
    }

    #[test]
    fn the_hub_time_survives_a_round_trip_and_an_old_reply_still_reads() {
        let reply = HeartbeatReply {
            commands: vec![],
            hub_time: Some(at("2026-12-10T08:00:00.250Z")),
        };
        let json = serde_json::to_string(&reply).expect("json");
        assert_eq!(json, r#"{"hub_time":"2026-12-10T08:00:00.250Z"}"#);
        assert_eq!(
            serde_json::from_str::<HeartbeatReply>(&json).expect("valid"),
            reply
        );
        let old: HeartbeatReply = serde_json::from_str(r#"{"commands":[]}"#).expect("old reply");
        assert_eq!(old, HeartbeatReply::default());
        // A garbled time is refused rather than read as "no time".
        assert!(serde_json::from_str::<HeartbeatReply>(r#"{"hub_time":"soon"}"#).is_err());
    }

    fn check(action: Action) -> Result<(), Refusal> {
        command(action).check(&stick(), at("2026-11-18T10:01:00Z"))
    }

    #[test]
    fn the_new_actions_are_written_with_a_type_tag_and_read_back() {
        let cases = [
            (
                Action::Resend {
                    boot_id: "b-1".into(),
                    from_seq: 3,
                    to_seq: 9,
                },
                serde_json::json!({"type": "resend", "boot_id": "b-1", "from_seq": 3, "to_seq": 9}),
            ),
            (Action::SelfTest, serde_json::json!({"type": "self_test"})),
            (
                Action::Pause {
                    minutes: 10,
                    reason: None,
                },
                serde_json::json!({"type": "pause", "minutes": 10}),
            ),
            (
                Action::Pause {
                    minutes: 10,
                    reason: Some("power cut".into()),
                },
                serde_json::json!({"type": "pause", "minutes": 10, "reason": "power cut"}),
            ),
            (Action::Resume, serde_json::json!({"type": "resume"})),
            (
                Action::SetContestWindow {
                    start: at("2026-12-10T08:00:00Z"),
                    end: at("2026-12-10T13:00:00Z"),
                },
                serde_json::json!({"type": "set_contest_window", "start": "2026-12-10T08:00:00Z", "end": "2026-12-10T13:00:00Z"}),
            ),
            (
                Action::Note {
                    text: "seen talking".into(),
                },
                serde_json::json!({"type": "note", "text": "seen talking"}),
            ),
            (
                Action::SetVjudgeContests {
                    ids: vec![871_412, 871_500],
                },
                serde_json::json!({"type": "set_vjudge_contests", "ids": [871_412, 871_500]}),
            ),
        ];
        for (action, json) in cases {
            assert_eq!(serde_json::to_value(&action).expect("json"), json);
            assert_eq!(
                serde_json::from_value::<Action>(json).expect("known"),
                action
            );
            assert_eq!(check(action.clone()), Ok(()), "{action:?}");
        }
        // A window or a resend without its fields must not read as something else.
        for bare in [
            "resend",
            "set_contest_window",
            "note",
            "pause",
            "set_vjudge_contests",
        ] {
            let json = serde_json::json!({ "type": bare });
            assert!(serde_json::from_value::<Action>(json).is_err(), "{bare}");
        }
    }

    #[test]
    fn every_new_action_needs_its_capability_and_the_old_ones_need_none() {
        let window = Action::SetContestWindow {
            start: at("2026-12-10T08:00:00Z"),
            end: at("2026-12-10T13:00:00Z"),
        };
        for (action, name) in [
            (
                Action::Resend {
                    boot_id: "b".into(),
                    from_seq: 1,
                    to_seq: 1,
                },
                "resend",
            ),
            (Action::SelfTest, "self_test"),
            (
                Action::Pause {
                    minutes: 1,
                    reason: None,
                },
                "pause",
            ),
            (Action::Resume, "pause"),
            (window, "countdown"),
            (Action::Note { text: "x".into() }, "evidence"),
            (Action::SetVjudgeContests { ids: vec![] }, "vjudge_contests"),
        ] {
            assert_eq!(action.capability(), Some(name), "{action:?}");
            assert!(capability::ALL.contains(&name));
        }
        for old in [
            Action::Message { text: "x".into() },
            Action::Shutdown,
            Action::Screenshot,
            Action::ResetAllowedSites,
        ] {
            assert_eq!(old.capability(), None, "{old:?}");
        }
    }

    #[test]
    fn a_resend_outside_its_limits_is_refused() {
        let resend = |boot_id: &str, from_seq, to_seq| {
            check(Action::Resend {
                boot_id: boot_id.into(),
                from_seq,
                to_seq,
            })
        };
        assert_eq!(resend("b", 1, MAX_RESEND_SPAN), Ok(()));
        assert_eq!(resend(&"a".repeat(64), 7, 7), Ok(()));
        for (boot_id, from_seq, to_seq) in [
            ("b", 0, 5),
            ("b", 5, 4),
            ("b", 1, MAX_RESEND_SPAN + 1),
            ("b", 1, u64::MAX),
            ("", 1, 1),
            ("../b", 1, 1),
            ("b 1", 1, 1),
            (&*"a".repeat(65), 1, 1),
        ] {
            assert_eq!(
                resend(boot_id, from_seq, to_seq),
                Err(Refusal::Malformed),
                "{boot_id:?} {from_seq} {to_seq}"
            );
        }
    }

    #[test]
    fn a_pause_outside_its_limits_is_refused() {
        let pause = |minutes, reason: Option<&str>| {
            check(Action::Pause {
                minutes,
                reason: reason.map(Into::into),
            })
        };
        assert_eq!(pause(1, None), Ok(()));
        assert_eq!(pause(MAX_PAUSE_MINUTES, Some(&"x".repeat(200))), Ok(()));
        assert_eq!(pause(5, Some("two\nlines")), Ok(()));
        for (minutes, reason) in [
            (0, None),
            (MAX_PAUSE_MINUTES + 1, None),
            (u16::MAX, None),
            (5, Some("")),
            (5, Some(&*"x".repeat(MAX_PAUSE_REASON_LENGTH + 1))),
            (5, Some("a\u{1b}[31m")),
            (5, Some("a\u{202e}b")),
        ] {
            assert_eq!(
                pause(minutes, reason),
                Err(Refusal::Malformed),
                "{minutes} {reason:?}"
            );
        }
    }

    #[test]
    fn vjudge_contests_out_of_order_repeated_or_too_many_are_refused() {
        let contests = |ids: Vec<u64>| check(Action::SetVjudgeContests { ids });
        assert_eq!(contests(vec![]), Ok(()));
        assert_eq!(contests((1..=20).collect()), Ok(()));
        for bad in [vec![0], vec![2, 1], vec![1, 1], (1..=21).collect()] {
            assert_eq!(contests(bad.clone()), Err(Refusal::Malformed), "{bad:?}");
        }
    }

    #[test]
    fn a_contest_window_that_is_empty_backwards_or_too_long_is_refused() {
        let window = |start: &str, end: &str| {
            check(Action::SetContestWindow {
                start: at(start),
                end: at(end),
            })
        };
        assert_eq!(
            window("2026-12-10T08:00:00Z", "2026-12-24T08:00:00Z"),
            Ok(())
        );
        for (start, end) in [
            ("2026-12-10T08:00:00Z", "2026-12-10T08:00:00Z"),
            ("2026-12-10T08:00:00Z", "2026-12-10T07:59:59Z"),
            ("2026-12-10T08:00:00Z", "2026-12-24T08:00:01Z"),
            ("0000-01-01T00:00:00Z", "9999-12-31T23:59:59Z"),
        ] {
            assert_eq!(window(start, end), Err(Refusal::Malformed), "{start} {end}");
        }
    }

    #[test]
    fn a_note_follows_the_message_text_rules() {
        let note = |text: &str| check(Action::Note { text: text.into() });
        assert_eq!(note(&"x".repeat(MAX_MESSAGE_LENGTH)), Ok(()));
        for bad in [
            "",
            &*"x".repeat(MAX_MESSAGE_LENGTH + 1),
            "a\u{1b}",
            "a\u{2067}b",
        ] {
            assert_eq!(note(bad), Err(Refusal::Malformed), "{bad:?}");
        }
    }
}
