//! The names a stick lists in [`Heartbeat::capabilities`](crate::Heartbeat::capabilities): what it
//! can report or take beyond the actions that need no capability.
//!
//! An agent built before an action cannot parse it and drops the **whole** heartbeat reply it is in
//! (`docs/commands.md`), so the Hub sends an action only to a stick that lists its name. Unknown
//! names are ignored. The older booleans (`screen_unlock`, `screenshot`, `recording_control`, …)
//! stay as they are.

/// `Action::Resend`: send again the events of a range the Hub is missing.
pub const RESEND: &str = "resend";
/// `Action::SelfTest`: run the self-test now.
pub const SELF_TEST: &str = "self_test";
/// `Action::Pause` and `Action::Resume`.
pub const PAUSE: &str = "pause";
/// The stick rotates its secret through `/api/v1/stick/session`.
pub const SESSION: &str = "session";
/// The stick can open the network fallback and reports when it does.
pub const FALLBACK: &str = "fallback";
/// The stick keeps the evidence log and takes `Action::Note`.
pub const EVIDENCE: &str = "evidence";
/// The stick shows the countdown from `HeartbeatReply::hub_time` and the contest window, and takes
/// `Action::SetContestWindow`.
pub const COUNTDOWN: &str = "countdown";
/// The stick reports device inventory and its SHA-256 digest.
pub const DEVICES: &str = "devices";
/// The app opens only the pages of the contests in `Action::SetVjudgeContests` on vjudge.net.
pub const VJUDGE_CONTESTS: &str = "vjudge_contests";

/// Every name this crate knows.
pub const ALL: [&str; 9] = [
    RESEND,
    SELF_TEST,
    PAUSE,
    SESSION,
    FALLBACK,
    EVIDENCE,
    COUNTDOWN,
    DEVICES,
    VJUDGE_CONTESTS,
];

/// A heartbeat lists at most this many names; the Hub refuses a longer list.
pub const MAX_CAPABILITIES: usize = 32;
/// The longest name.
pub const MAX_CAPABILITY_LENGTH: usize = 32;

/// 1 to [`MAX_CAPABILITY_LENGTH`] characters of `a-z`, `0-9` and `_`. A name this crate does not
/// know is still valid: a newer stick may send it.
#[must_use]
pub fn is_valid_capability(name: &str) -> bool {
    // The Hub stores and shows these names: a long or garbled one must not reach its store or a
    // terminal.
    (1..=MAX_CAPABILITY_LENGTH).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// At most [`MAX_CAPABILITIES`] names, each one [valid](is_valid_capability).
#[must_use]
pub fn is_valid_capability_list(names: &[String]) -> bool {
    names.len() <= MAX_CAPABILITIES && names.iter().all(|n| is_valid_capability(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_name_is_valid_and_distinct() {
        for name in ALL {
            assert!(is_valid_capability(name), "{name}");
        }
        let mut sorted = ALL.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL.len());
    }

    #[test]
    fn names_and_lists_over_the_limits_are_refused() {
        assert!(is_valid_capability("from_a_newer_stick_2"));
        for bad in [
            "",
            "Resend",
            "self-test",
            "pause ",
            "évidence",
            "a\u{1b}[31m",
            &"a".repeat(MAX_CAPABILITY_LENGTH + 1),
        ] {
            assert!(!is_valid_capability(bad), "{bad:?}");
        }
        assert!(is_valid_capability(&"a".repeat(MAX_CAPABILITY_LENGTH)));

        let list = |n: usize| vec![RESEND.to_owned(); n];
        assert!(is_valid_capability_list(&[]));
        assert!(is_valid_capability_list(&list(MAX_CAPABILITIES)));
        assert!(!is_valid_capability_list(&list(MAX_CAPABILITIES + 1)));
        assert!(!is_valid_capability_list(&[
            RESEND.to_owned(),
            "Bad".to_owned()
        ]));
    }
}
