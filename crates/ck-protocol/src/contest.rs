use serde::{Deserialize, Serialize};

use crate::command::{MAX_CONTEST_WINDOW_S, MAX_VJUDGE_CONTESTS};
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
    crate::files::sha256_hex(
        format!(
            "{start}
{end}"
        )
        .as_bytes(),
    )
}

/// 0 to [`MAX_VJUDGE_CONTESTS`] ids of 1 or more, in ascending order, each once: the rule of
/// `set_vjudge_contests`.
#[must_use]
pub fn is_valid_vjudge_contests(ids: &[u64]) -> bool {
    // One order for one set: otherwise two hashes of the same contests would never agree.
    ids.len() <= MAX_VJUDGE_CONTESTS
        && ids.first().is_none_or(|first| *first >= 1)
        && ids.is_sorted_by(|a, b| a < b)
}

/// SHA-256 as 64 lowercase hex digits of the ids in decimal, in ascending order, joined by `\n`, no
/// trailing newline. The app reports it as `Heartbeat::vjudge_contests_sha256`; the Hub sends
/// `set_vjudge_contests` while it differs from the hash of its own list.
#[must_use]
pub fn vjudge_contests_sha256(ids: &[u64]) -> String {
    let lines: Vec<String> = ids.iter().map(u64::to_string).collect();
    crate::files::sha256_hex(lines.join("\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The apps compute this hash in their own code: `printf '871412\n871500' | shasum -a 256`.
    #[test]
    fn the_hash_of_the_vjudge_contests_is_over_one_id_a_line() {
        assert_eq!(
            vjudge_contests_sha256(&[871_412, 871_500]),
            "1429701ce370023889de6a90b55ecb6d1cf7bd04a27b676bd373e697f49c2437"
        );
        assert_eq!(
            vjudge_contests_sha256(&[]),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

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
