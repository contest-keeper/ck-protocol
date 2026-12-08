use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::command::MAX_CONTEST_WINDOW_S;
use crate::time::{LocalDateTime, Timestamp};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    #[default]
    Kilonova,
    Codeforces,
    Vjudge,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Contest {
    pub name: String,
    pub platform: Platform,
    pub contest_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<LocalDateTime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<LocalDateTime>,
    pub practice: bool,
}

/// The contest's start and end in UTC: the window that drives the recorder, the self-test before
/// the contest, the fallback and the alerts. Unlike [`Contest::start`] and [`Contest::end`], which
/// are local times kept for display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContestWindow {
    pub start: Timestamp,
    pub end: Timestamp,
}

impl ContestWindow {
    /// Ends after it starts and lasts at most [`MAX_CONTEST_WINDOW_S`]: the rule of
    /// `set_contest_window` too.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        // The window starts the recorder and closes the fallback: it must be a real window.
        let length = self.end.as_offset_date_time() - self.start.as_offset_date_time();
        self.end > self.start && length <= time::Duration::seconds(MAX_CONTEST_WINDOW_S)
    }

    /// [`contest_window_sha256`] of this window.
    #[must_use]
    pub fn sha256(&self) -> String {
        contest_window_sha256(self.start, self.end)
    }
}

/// SHA-256 as 64 lowercase hex digits of `"<start>\n<end>"`, both written as [`Timestamp`] writes
/// them (RFC 3339, UTC, `Z`, 0, 3, 6 or 9 fraction digits), no trailing newline. The stick reports
/// it for the window in force as `Heartbeat::contest_window_sha256`; the Hub sends
/// `set_contest_window` while it differs from the hash of its own window.
#[must_use]
pub fn contest_window_sha256(start: Timestamp, end: Timestamp) -> String {
    let digest = Sha256::digest(format!("{start}\n{end}").as_bytes());
    let mut hex = String::with_capacity(64);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().expect("time")
    }

    #[test]
    fn the_window_hash_is_fixed_by_the_utc_text_of_both_ends() {
        // printf '2026-12-10T08:00:00Z\n2026-12-10T13:00:00Z' | sha256sum
        assert_eq!(
            contest_window_sha256(at("2026-12-10T08:00:00Z"), at("2026-12-10T13:00:00Z")),
            "c8b49a2fe7017a577f68a366ec25973a81662926ae9b279d585472e30904cee4"
        );
        // An offset is written as UTC, so the same instant has the same hash.
        assert_eq!(
            contest_window_sha256(
                at("2026-12-10T10:00:00+02:00"),
                at("2026-12-10T15:00:00+02:00")
            ),
            "c8b49a2fe7017a577f68a366ec25973a81662926ae9b279d585472e30904cee4"
        );
        // printf '2026-12-10T08:00:00.500Z\n2026-12-10T13:00:00Z' | sha256sum
        assert_eq!(
            contest_window_sha256(at("2026-12-10T08:00:00.5Z"), at("2026-12-10T13:00:00Z")),
            "ae92ad945cb273e454d0d7d73acc29f13d314d1b369f1163b04c3bda51058f25"
        );
    }

    #[test]
    fn a_window_is_checked_like_the_command_and_hashes_like_the_heartbeat() {
        let window = |start: &str, end: &str| ContestWindow {
            start: at(start),
            end: at(end),
        };
        let five_hours = window("2026-12-10T08:00:00Z", "2026-12-10T13:00:00Z");
        assert!(five_hours.is_valid());
        assert_eq!(
            five_hours.sha256(),
            "c8b49a2fe7017a577f68a366ec25973a81662926ae9b279d585472e30904cee4"
        );
        assert!(window("2026-12-10T08:00:00Z", "2026-12-24T08:00:00Z").is_valid());
        for (start, end) in [
            ("2026-12-10T08:00:00Z", "2026-12-10T08:00:00Z"),
            ("2026-12-10T08:00:00Z", "2026-12-10T07:00:00Z"),
            ("2026-12-10T08:00:00Z", "2026-12-24T08:00:01Z"),
        ] {
            assert!(!window(start, end).is_valid(), "{start} {end}");
        }
    }
}
