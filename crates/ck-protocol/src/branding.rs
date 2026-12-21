//! What contestants see on the machine. The admin chooses all of it.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Branding {
    pub display_name: String,
    /// Placeholders: `{team}`, `{site}` and `{n}`. Empty (only when the admin clears it, so older images that refuse
    /// an empty one never get it by default): the stick takes the name typed at first boot, else
    /// [`FALLBACK_COMPUTER_NAME_PATTERN`].
    pub computer_name_pattern: String,
    /// At most 11 characters, FAT rules.
    pub usb_label: String,
    /// File name only; the file sits next to `config.json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallpaper: Option<String>,
    pub bookmarks: Vec<Bookmark>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_page: Option<String>,
    pub welcome_text: String,
}

impl Default for Branding {
    fn default() -> Self {
        Self {
            display_name: String::new(),
            computer_name_pattern: FALLBACK_COMPUTER_NAME_PATTERN.to_owned(),
            usb_label: "CONTEST".to_owned(),
            wallpaper: None,
            bookmarks: Vec::new(),
            home_page: None,
            welcome_text: String::new(),
        }
    }
}

pub const COMPUTER_NAME_PLACEHOLDERS: [&str; 3] = ["{team}", "{site}", "{n}"];

pub const MAX_COMPUTER_NAME_LENGTH: usize = 63;

/// The name of a stick whose pattern is empty, until (or unless) a name is typed at first boot.
pub const FALLBACK_COMPUTER_NAME_PATTERN: &str = "{team}-{n}";

/// Fills the placeholders and makes the result a valid host name: lowercase letters and digits,
/// each run of anything else becomes one `-`, no `-` at the ends, at most 63 characters.
#[must_use]
pub fn render_computer_name(pattern: &str, team: &str, site: &str, number: u32) -> String {
    let pattern = if pattern.is_empty() {
        FALLBACK_COMPUTER_NAME_PATTERN
    } else {
        pattern
    };
    let filled = pattern
        .replace("{team}", team)
        .replace("{site}", site)
        .replace("{n}", &number.to_string());

    let mut name = String::new();
    for character in filled.chars() {
        if character.is_ascii_alphanumeric() {
            name.push(character.to_ascii_lowercase());
        } else if !name.ends_with('-') {
            name.push('-');
        }
    }
    let trimmed = name.trim_matches('-');
    trimmed
        .chars()
        .take(MAX_COMPUTER_NAME_LENGTH)
        .collect::<String>()
        .trim_end_matches('-')
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_valid_host_name() {
        assert_eq!(
            render_computer_name("{site}-{team}-{n}", "Team A", "Lab 1", 7),
            "lab-1-team-a-7"
        );
        assert_eq!(
            render_computer_name("", "Team A", "Lab 1", 7),
            "team-a-7",
            "an empty pattern falls back to the team and number"
        );
        assert_eq!(
            render_computer_name("{team}", "  Ünï  cødé!! ", "", 1),
            "n-c-d"
        );
        let long = render_computer_name("{team}", &"a-".repeat(60), "", 1);
        assert!(long.len() <= MAX_COMPUTER_NAME_LENGTH && !long.ends_with('-'));
    }
}
