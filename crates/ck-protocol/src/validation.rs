//! Checks on the settings, with problems described in plain words for the admin.

use crate::api::{is_valid_bookmark_url, is_valid_http_url, is_valid_hub_url};
use crate::branding::{Branding, COMPUTER_NAME_PLACEHOLDERS};
use crate::fallback::{
    FallbackPolicy, MAX_FALLBACK_AFTER_S, MAX_FALLBACK_RESOLVERS, MIN_FALLBACK_AFTER_S,
    is_public_address,
};
use crate::files::{
    DocPackage, FileTarget, MAX_DOC_PACKAGES, MAX_DOCS_ARCHIVE_BYTES, MAX_STICK_FILE_NAME_BYTES,
    MAX_STICK_FILES, MAX_STICK_FILES_TOTAL_BYTES, StickFile, is_valid_doc_name, is_valid_sha256,
    is_valid_stick_file_name, is_valid_stored_name,
};
use crate::network::is_valid_domain;
use crate::settings::{LEGACY_SCHEMA, SCHEMA, Settings, StickConfig};
use crate::wifi::{
    MAX_PASSWORD_LENGTH, MAX_SSID_BYTES, MIN_PASSWORD_LENGTH, is_valid_password, is_valid_ssid,
};

pub const MAX_USB_LABEL_LENGTH: usize = 11;

/// The longest privacy notice, in characters.
pub const MAX_PRIVACY_NOTICE_LENGTH: usize = 2000;

/// The most TLS pins for the Hub.
pub const MAX_HUB_PINS: usize = 4;

/// The shortest and longest `retention_days`.
pub const MIN_RETENTION_DAYS: u16 = 30;
pub const MAX_RETENTION_DAYS: u16 = 365;

/// Longest team or site name. Both end up in one-line files and in heartbeats.
pub const MAX_IDENTITY_LENGTH: usize = 64;

// FAT forbids these in a volume label, besides control characters.
const FORBIDDEN_LABEL_CHARACTERS: &str = "\"*+,./:;<=>?[\\]|";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Problem {
    #[error("the contest must end after it starts")]
    ContestEndsBeforeItStarts,
    #[error("the computer name pattern is empty")]
    ComputerNameEmpty,
    #[error(
        "the computer name pattern has an unknown placeholder '{0}' (use {{team}}, {{site}} or {{n}})"
    )]
    ComputerNameUnknownPlaceholder(String),
    #[error(
        "the computer name pattern may only have letters, digits and '-' besides placeholders (found '{0}')"
    )]
    ComputerNameBadCharacter(char),
    #[error("the USB label is empty")]
    UsbLabelEmpty,
    #[error("the USB label has {0} characters, at most {MAX_USB_LABEL_LENGTH} are allowed")]
    UsbLabelTooLong(usize),
    #[error("the USB label cannot contain '{0}'")]
    UsbLabelBadCharacter(char),
    #[error("the wallpaper '{0}' must be a file name, not a path")]
    WallpaperNotAFileName(String),
    #[error("a bookmark for {0} has no title")]
    BookmarkWithoutTitle(String),
    #[error(
        "the bookmark '{title}' needs an address starting with http://, https:// or file:///opt/ck-docs/ (got '{url}')"
    )]
    BookmarkUrlInvalid { title: String, url: String },
    #[error("the home page needs an address starting with http:// or https:// (got '{0}')")]
    HomePageInvalid(String),
    #[error("'{0}' is not a valid site name")]
    SiteNameInvalid(String),
    #[error("the snapshot interval must be at least 1 second")]
    SnapshotIntervalZero,
    #[error("the recording retention must be at least 1 day")]
    RetentionDaysZero,
    #[error("the admin password hash is not a crypt hash like $6$salt$hash")]
    AdminPasswordHashInvalid,
    #[error("the server address must start with http:// or https:// (got '{0}')")]
    ApiUrlInvalid(String),
    #[error("the server address must use https:// (http:// only for localhost), got '{0}'")]
    ApiUrlNotSecure(String),
    #[error("the heartbeat interval must be at least 1 second")]
    HeartbeatIntervalZero,
    #[error(
        "the {0} must be 1 to {MAX_IDENTITY_LENGTH} characters, without line breaks or other control characters"
    )]
    IdentityTextInvalid(&'static str),
    #[error(
        "the settings file has format version {0}, this program reads versions {LEGACY_SCHEMA} to {SCHEMA}"
    )]
    UnsupportedSchema(u32),
    #[error("the Wi-Fi name must be 1 to {MAX_SSID_BYTES} bytes, without control characters")]
    WifiSsidInvalid,
    #[error(
        "the Wi-Fi password must be {MIN_PASSWORD_LENGTH} to {MAX_PASSWORD_LENGTH} plain ASCII characters"
    )]
    WifiPasswordInvalid,
    #[error("the stick cannot join Wi-Fi networks that use enterprise (802.1X) security")]
    WifiSecurityUnsupported,
    #[error("a secured Wi-Fi network needs a password")]
    WifiPasswordMissing,
    #[error("the machine number must be 1 or more")]
    MachineNumberZero,
    #[error("the stick token is empty")]
    TokenEmpty,
    #[error("the computer name would be empty, so the pattern and the team need letters or digits")]
    ComputerNameUnusable,
    #[error("a stick can carry {MAX_STICK_FILES} files at most, not {0}")]
    TooManyFiles(usize),
    #[error(
        "the file name '{0}' is not allowed: up to {MAX_STICK_FILE_NAME_BYTES} bytes, no folders, no hidden or reserved names"
    )]
    FileNameInvalid(String),
    #[error("two files are called '{0}'")]
    FileNameRepeated(String),
    #[error("the file '{0}' is not stored under a name the stick knows")]
    FileStoredNameInvalid(String),
    #[error("the file '{0}' has no valid checksum")]
    FileChecksumInvalid(String),
    #[error("the files together are larger than {MAX_STICK_FILES_TOTAL_BYTES} bytes")]
    FilesTooLarge,
    #[error("the contest window must end after it starts and last at most 14 days")]
    ContestWindowInvalid,
    #[error("the data recipient must be an age public key (age1...)")]
    DataRecipientInvalid,
    #[error("the Hub can have {MAX_HUB_PINS} pins at most, not {0}")]
    TooManyHubPins(usize),
    #[error("'{0}' is not a base64 SHA-256 pin, or it is listed twice")]
    HubPinInvalid(String),
    #[error(
        "the fallback must wait {MIN_FALLBACK_AFTER_S} to {MAX_FALLBACK_AFTER_S} seconds, not {0}"
    )]
    FallbackWaitInvalid(u16),
    #[error("the fallback can pin {MAX_FALLBACK_RESOLVERS} DNS resolvers at most, not {0}")]
    TooManyFallbackResolvers(usize),
    #[error("the DNS resolver {0} is not a public address")]
    FallbackResolverNotPublic(std::net::IpAddr),
    #[error(
        "the privacy notice must be 1 to {MAX_PRIVACY_NOTICE_LENGTH} characters, without control characters besides line breaks"
    )]
    PrivacyNoticeInvalid,
    #[error("the language must be a lowercase code of 2 or 3 letters such as cpp, not {0:?}")]
    LanguageInvalid(String),
    #[error("the notice language must be a lowercase language code of 2 or 3 letters, not {0:?}")]
    NoticeLanguageInvalid(String),
    #[error("the retention must be {MIN_RETENTION_DAYS} to {MAX_RETENTION_DAYS} days, not {0}")]
    RetentionDaysOutOfRange(u16),
    #[error("a stick can carry {MAX_DOC_PACKAGES} documentation packages at most, not {0}")]
    TooManyDocs(usize),
    #[error(
        "the documentation package name '{0}' is not allowed: lowercase letters, digits, '.', '_' and '-'"
    )]
    DocNameInvalid(String),
    #[error("two documentation packages are called '{0}'")]
    DocNameRepeated(String),
    #[error(
        "the documentation package '{0}' does not match a documentation file of the same size and checksum"
    )]
    DocFileMissing(String),
    #[error("the documentation file '{0}' is not listed as a documentation package")]
    DocFileUnlisted(String),
    #[error(
        "the documentation file '{0}' must be a .tar.zst archive of at most {MAX_DOCS_ARCHIVE_BYTES} bytes"
    )]
    DocArchiveInvalid(String),
}

impl Settings {
    /// An empty list means the settings can be used.
    #[must_use]
    pub fn validate(&self) -> Vec<Problem> {
        let mut problems = Vec::new();

        if let (Some(start), Some(end)) = (self.contest.start, self.contest.end)
            && end <= start
        {
            problems.push(Problem::ContestEndsBeforeItStarts);
        }

        for (field, text) in [("team", &self.team), ("site", &self.site)] {
            if !is_valid_identity_text(text) {
                problems.push(Problem::IdentityTextInvalid(field));
            }
        }

        check_branding(&self.branding, &mut problems);

        for site in &self.network.allowed_domains {
            if !is_valid_domain(site) {
                problems.push(Problem::SiteNameInvalid(site.clone()));
            }
        }

        if self.recording.snapshot_interval_s == Some(0) {
            problems.push(Problem::SnapshotIntervalZero);
        }

        if self.recording.retention_days == Some(0) {
            problems.push(Problem::RetentionDaysZero);
        }

        if let Some(hash) = &self.admin_password_hash
            && !is_valid_password_hash(hash)
        {
            // The hash is not copied into the problem.
            problems.push(Problem::AdminPasswordHashInvalid);
        }

        check_files(
            &self.files,
            self.branding.wallpaper.as_deref(),
            &mut problems,
        );

        if !self.api.url.is_empty() {
            if !is_valid_http_url(&self.api.url) {
                problems.push(Problem::ApiUrlInvalid(self.api.url.clone()));
            } else if !is_valid_hub_url(&self.api.url) {
                // The agent sends the enrolment code only over https or to this machine.
                problems.push(Problem::ApiUrlNotSecure(self.api.url.clone()));
            }
        }
        if self.api.heartbeat_s == 0 {
            problems.push(Problem::HeartbeatIntervalZero);
        }

        self.check_additions(&mut problems);

        if let Some(wifi) = &self.wifi {
            if !is_valid_ssid(&wifi.ssid) {
                problems.push(Problem::WifiSsidInvalid);
            }
            // The password is never copied into a problem, so it cannot end up in a message.
            if let Some(password) = &wifi.password
                && !is_valid_password(password.expose())
            {
                problems.push(Problem::WifiPasswordInvalid);
            }
            // A secured network without a key can never be joined.
            if matches!(
                wifi.security,
                Some(crate::wifi::WifiSecurity::WpaPsk | crate::wifi::WifiSecurity::Wpa3Sae)
            ) && wifi.password.is_none()
            {
                problems.push(Problem::WifiPasswordMissing);
            }
            // The stick has no way to store 802.1X credentials, so it would never connect.
            if wifi.security == Some(crate::wifi::WifiSecurity::WpaEnterprise) {
                problems.push(Problem::WifiSecurityUnsupported);
            }
        }

        problems
    }
}

impl Settings {
    /// The fields added with the contest window. Each is checked only when it is set, so a file
    /// made before them gets no new problem.
    fn check_additions(&self, problems: &mut Vec<Problem>) {
        if let Some(window) = &self.contest_window
            && !window.is_valid()
        {
            problems.push(Problem::ContestWindowInvalid);
        }
        // Recordings are encrypted to this key: a wrong one would make them unreadable by anyone.
        if let Some(recipient) = &self.data_recipient
            && !is_valid_age_recipient(recipient)
        {
            problems.push(Problem::DataRecipientInvalid);
        }
        check_hub_pins(&self.hub_pins, problems);
        if let Some(policy) = &self.fallback {
            check_fallback(policy, problems);
        }
        if let Some(notice) = &self.privacy_notice
            && !is_valid_privacy_notice(notice)
        {
            problems.push(Problem::PrivacyNoticeInvalid);
        }
        if let Some(code) = &self.notice_language
            && !is_valid_language_code(code)
        {
            problems.push(Problem::NoticeLanguageInvalid(code.clone()));
        }
        if let Some(code) = &self.language
            && !is_valid_language_code(code)
        {
            problems.push(Problem::LanguageInvalid(code.clone()));
        }
        // Too short loses evidence a contest still needs; too long keeps personal data past need.
        if let Some(days) = self.retention_days
            && !(MIN_RETENTION_DAYS..=MAX_RETENTION_DAYS).contains(&days)
        {
            problems.push(Problem::RetentionDaysOutOfRange(days));
        }
        check_docs(&self.docs, &self.files, problems);
    }
}

/// An `age` X25519 recipient: `age1` and 58 Bech32 characters, lowercase. The checksum is left to
/// the `age` parser on the stick and in the admin tool.
fn is_valid_age_recipient(text: &str) -> bool {
    const BECH32: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    text.len() == 62
        && text
            .strip_prefix("age1")
            .is_some_and(|data| data.chars().all(|c| BECH32.contains(c)))
}

/// Standard base64 of 32 bytes: 43 characters and one `=`, the last character with its two spare
/// bits at zero, so each pin has exactly one spelling.
fn is_valid_hub_pin(text: &str) -> bool {
    const BASE64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = text.as_bytes();
    let value = |b: &u8| BASE64.iter().position(|c| c == b);
    bytes.len() == 44
        && bytes[43] == b'='
        && bytes[..43].iter().all(|b| value(b).is_some())
        && value(&bytes[42]).is_some_and(|v| v % 4 == 0)
}

fn check_hub_pins(pins: &[String], problems: &mut Vec<Problem>) {
    if pins.len() > MAX_HUB_PINS {
        problems.push(Problem::TooManyHubPins(pins.len()));
    }
    for (at, pin) in pins.iter().enumerate() {
        // A garbled pin would lock the stick out of its own Hub.
        if !is_valid_hub_pin(pin) || pins[..at].contains(pin) {
            problems.push(Problem::HubPinInvalid(pin.clone()));
        }
    }
}

fn check_fallback(policy: &FallbackPolicy, problems: &mut Vec<Problem>) {
    // A short wait opens the fallback on a blip; a long one leaves the contestant stuck.
    if !(MIN_FALLBACK_AFTER_S..=MAX_FALLBACK_AFTER_S).contains(&policy.after_s) {
        problems.push(Problem::FallbackWaitInvalid(policy.after_s));
    }
    if policy.resolvers.len() > MAX_FALLBACK_RESOLVERS {
        problems.push(Problem::TooManyFallbackResolvers(policy.resolvers.len()));
    }
    for resolver in &policy.resolvers {
        // A resolver inside the venue could answer anything while the fallback is open.
        if !is_public_address(*resolver) {
            problems.push(Problem::FallbackResolverNotPublic(*resolver));
        }
    }
}

/// 1 to [`MAX_PRIVACY_NOTICE_LENGTH`] characters, line breaks allowed, no other control or
/// direction character.
fn is_valid_privacy_notice(text: &str) -> bool {
    // It is shown on the login screen: nothing may drive a terminal or reorder what is read.
    (1..=MAX_PRIVACY_NOTICE_LENGTH).contains(&text.chars().count())
        && !text.chars().any(|c| c.is_control() && c != '\n')
        && !has_direction_control(text)
}

/// 2 or 3 lowercase ASCII letters, a BCP 47 primary language tag.
fn is_valid_language_code(code: &str) -> bool {
    matches!(code.len(), 2 | 3) && code.bytes().all(|b| b.is_ascii_lowercase())
}

/// Every package names one `docs` file with its size and checksum, and every `docs` file is
/// named by one package, so the agent never unpacks an archive nobody listed.
fn check_docs(docs: &[DocPackage], files: &[StickFile], problems: &mut Vec<Problem>) {
    if docs.len() > MAX_DOC_PACKAGES {
        problems.push(Problem::TooManyDocs(docs.len()));
    }
    let mut names: Vec<&str> = Vec::new();
    for package in docs {
        if !is_valid_doc_name(&package.name) {
            problems.push(Problem::DocNameInvalid(package.name.clone()));
        }
        // Two packages in one folder would unpack over each other.
        if names.contains(&package.name.as_str()) {
            problems.push(Problem::DocNameRepeated(package.name.clone()));
        }
        names.push(&package.name);
        let matches = files.iter().any(|file| {
            file.target == FileTarget::Docs
                && file.name == package.file
                && file.sha256 == package.sha256
                && file.size == package.size
        });
        if !matches {
            problems.push(Problem::DocFileMissing(package.name.clone()));
        }
    }
    for file in files.iter().filter(|f| f.target == FileTarget::Docs) {
        let listed = docs.iter().filter(|p| p.file == file.name).count();
        if listed != 1 {
            problems.push(Problem::DocFileUnlisted(file.name.clone()));
        }
    }
}

impl StickConfig {
    #[must_use]
    pub fn validate(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if !(LEGACY_SCHEMA..=SCHEMA).contains(&self.schema) {
            problems.push(Problem::UnsupportedSchema(self.schema));
        }
        if self.machine_number == Some(0) {
            problems.push(Problem::MachineNumberZero);
        }
        // HMAC takes an empty key, so an empty token makes every signature forgeable.
        if self.token.expose().is_empty() {
            problems.push(Problem::TokenEmpty);
        }
        problems.extend(self.settings.validate());
        // The pattern may be fine on its own and still give nothing for this team and site.
        if self.computer_name().is_empty() {
            problems.push(Problem::ComputerNameUnusable);
        }
        problems
    }
}

/// A crypt hash: `$id$...` with no spaces, colons or control characters, so it fits one field of
/// the `chpasswd -e` input. Plain text and empty values are refused.
fn is_valid_password_hash(hash: &str) -> bool {
    // `$id$salt$hash`, with optional parameters (`$6$rounds=5000$salt$hash`, `$y$j9T$salt$hash`).
    // Every field must have text: an empty salt or an empty final hash would pass chpasswd and
    // then no password would ever match.
    let mut fields = hash.split('$');
    let starts_with_dollar = fields.next() == Some("");
    let rest: Vec<&str> = fields.collect();
    starts_with_dollar
        && rest.len() >= 3
        && rest.iter().all(|field| !field.is_empty())
        && hash.len() <= 256
        && hash.chars().all(|c| c.is_ascii_graphic() && c != ':')
}

/// Text-direction overrides and isolates. They are format characters, not control characters, so
/// `char::is_control` lets them through, and they can reorder what an organiser reads (`gpj.exe`).
/// Checked on what a stick sends; not in `Settings::validate`, so a settings file that is already
/// signed does not become unusable.
pub(crate) fn has_direction_control(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

pub(crate) fn is_valid_identity_text(text: &str) -> bool {
    let length = text.trim().chars().count();
    (1..=MAX_IDENTITY_LENGTH).contains(&length) && !text.chars().any(char::is_control)
}

fn check_branding(branding: &Branding, problems: &mut Vec<Problem>) {
    check_computer_name_pattern(&branding.computer_name_pattern, problems);
    check_usb_label(&branding.usb_label, problems);

    if let Some(wallpaper) = &branding.wallpaper
        && (wallpaper.is_empty()
            // A colon makes a drive-relative path or an alternate data stream on Windows, and a
            // control character can hide the real name.
            || wallpaper.contains(['/', '\\', ':'])
            || wallpaper.chars().any(char::is_control)
            || wallpaper == "."
            || wallpaper == "..")
    {
        problems.push(Problem::WallpaperNotAFileName(wallpaper.clone()));
    }

    for bookmark in &branding.bookmarks {
        if bookmark.title.trim().is_empty() {
            problems.push(Problem::BookmarkWithoutTitle(bookmark.url.clone()));
        }
        if !is_valid_bookmark_url(&bookmark.url) {
            problems.push(Problem::BookmarkUrlInvalid {
                title: bookmark.title.clone(),
                url: bookmark.url.clone(),
            });
        }
    }

    if let Some(home_page) = &branding.home_page
        && !is_valid_http_url(home_page)
    {
        problems.push(Problem::HomePageInvalid(home_page.clone()));
    }
}

/// Guards the home folder of the contestant: the agent writes what these entries say, as root.
fn check_files(files: &[StickFile], wallpaper: Option<&str>, problems: &mut Vec<Problem>) {
    if files.len() > MAX_STICK_FILES {
        problems.push(Problem::TooManyFiles(files.len()));
    }
    let mut names: Vec<(FileTarget, String)> = Vec::new();
    let mut stored: Vec<&str> = Vec::new();
    let mut total: u64 = 0;
    for file in files {
        if !is_valid_stick_file_name(&file.name) {
            problems.push(Problem::FileNameInvalid(file.name.clone()));
        }
        // The same name twice in one folder would overwrite itself; the file system is case
        // sensitive but a contestant who moves files to Windows is not.
        let key = (file.target, file.name.to_lowercase());
        if names.contains(&key) {
            problems.push(Problem::FileNameRepeated(file.name.clone()));
        }
        names.push(key);
        // Two entries on one stored file would let one hash vouch for two names.
        if !is_valid_stored_name(&file.stored) || stored.contains(&file.stored.as_str()) {
            problems.push(Problem::FileStoredNameInvalid(file.name.clone()));
        }
        stored.push(&file.stored);
        // The wallpaper is written to the same partition, and FAT ignores case: one would replace
        // the other.
        if wallpaper.is_some_and(|name| name.eq_ignore_ascii_case(&file.stored)) {
            problems.push(Problem::FileStoredNameInvalid(file.name.clone()));
        }
        if !is_valid_sha256(&file.sha256) {
            problems.push(Problem::FileChecksumInvalid(file.name.clone()));
        }
        if file.target == FileTarget::Docs {
            // The agent unpacks only a zstd tar, and its size is bounded on its own.
            if !file.name.ends_with(".tar.zst") || file.size > MAX_DOCS_ARCHIVE_BYTES {
                problems.push(Problem::DocArchiveInvalid(file.name.clone()));
            }
            continue;
        }
        total = total.saturating_add(file.size);
    }
    if total > MAX_STICK_FILES_TOTAL_BYTES {
        problems.push(Problem::FilesTooLarge);
    }
}

fn check_computer_name_pattern(pattern: &str, problems: &mut Vec<Problem>) {
    if pattern.is_empty() {
        problems.push(Problem::ComputerNameEmpty);
        return;
    }

    let mut rest = pattern;
    while !rest.is_empty() {
        if rest.starts_with('{') {
            let end = rest.find('}').map_or(rest.len(), |at| at + 1);
            let token = &rest[..end];
            if !COMPUTER_NAME_PLACEHOLDERS.contains(&token) {
                problems.push(Problem::ComputerNameUnknownPlaceholder(token.to_owned()));
            }
            rest = &rest[end..];
        } else {
            let mut characters = rest.chars();
            if let Some(character) = characters.next() {
                if !(character.is_ascii_alphanumeric() || character == '-') {
                    problems.push(Problem::ComputerNameBadCharacter(character));
                }
                rest = characters.as_str();
            }
        }
    }
}

fn check_usb_label(label: &str, problems: &mut Vec<Problem>) {
    if label.is_empty() {
        problems.push(Problem::UsbLabelEmpty);
        return;
    }
    let length = label.chars().count();
    if length > MAX_USB_LABEL_LENGTH {
        problems.push(Problem::UsbLabelTooLong(length));
    }
    if let Some(bad) = label
        .chars()
        .find(|c| !c.is_ascii() || c.is_ascii_control() || FORBIDDEN_LABEL_CHARACTERS.contains(*c))
    {
        problems.push(Problem::UsbLabelBadCharacter(bad));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::branding::Bookmark;
    use crate::files::FileTarget;
    use crate::ids::{StickId, Token};

    const NO_PROBLEMS: [Problem; 0] = [];

    fn problems_with(change: impl FnOnce(&mut Settings)) -> Vec<Problem> {
        let mut settings = Settings::default();
        change(&mut settings);
        settings.validate()
    }

    #[test]
    fn the_defaults_have_no_problems() {
        assert_eq!(Settings::default().validate(), NO_PROBLEMS);
    }

    #[test]
    fn team_and_site_are_short_single_line_text() {
        let team = |text: &str| problems_with(|s| s.team = text.to_owned());
        assert_eq!(team("Team A"), NO_PROBLEMS);
        assert_eq!(team("   "), [Problem::IdentityTextInvalid("team")]);
        assert_eq!(team("a\nb"), [Problem::IdentityTextInvalid("team")]);
        assert_eq!(
            team(&"x".repeat(65)),
            [Problem::IdentityTextInvalid("team")]
        );
        let site = |text: &str| problems_with(|s| s.site = text.to_owned());
        assert_eq!(site("Lab\r1"), [Problem::IdentityTextInvalid("site")]);
    }

    #[test]
    fn a_contest_must_end_after_it_starts() {
        let problems = problems_with(|s| {
            s.contest.start = Some("2026-11-15T14:00".parse().expect("valid time"));
            s.contest.end = Some("2026-11-15T09:00".parse().expect("valid time"));
        });
        assert_eq!(problems, [Problem::ContestEndsBeforeItStarts]);
    }

    #[test]
    fn checks_the_computer_name_pattern() {
        let pattern =
            |text: &str| problems_with(|s| s.branding.computer_name_pattern = text.to_owned());
        assert_eq!(pattern("{site}-{team}-{n}"), NO_PROBLEMS);
        assert_eq!(pattern(""), [Problem::ComputerNameEmpty]);
        assert_eq!(
            pattern("{team}-{seat}"),
            [Problem::ComputerNameUnknownPlaceholder("{seat}".to_owned())]
        );
        assert_eq!(pattern("pc_{n}"), [Problem::ComputerNameBadCharacter('_')]);
    }

    #[test]
    fn checks_the_usb_label() {
        let label = |text: &str| problems_with(|s| s.branding.usb_label = text.to_owned());
        assert_eq!(label("ELEVENCHARS"), NO_PROBLEMS);
        assert_eq!(label(""), [Problem::UsbLabelEmpty]);
        assert_eq!(label("TWELVE CHARS"), [Problem::UsbLabelTooLong(12)]);
        assert_eq!(label("A:B"), [Problem::UsbLabelBadCharacter(':')]);
    }

    #[test]
    fn checks_files_and_web_addresses() {
        let problems = problems_with(|s| {
            s.branding.wallpaper = Some("../wall.png".to_owned());
            s.branding.bookmarks = vec![Bookmark {
                title: "Bad".to_owned(),
                url: "judge.example.org".to_owned(),
            }];
            s.branding.home_page = Some("javascript:alert(1)".to_owned());
            s.network.allowed_domains = vec!["not a site".to_owned()];
            s.api.url = "ftp://x.org".to_owned();
        });
        assert_eq!(problems.len(), 5);
    }

    #[test]
    fn the_hub_address_must_be_https_unless_it_is_this_machine() {
        let url = |text: &str| problems_with(|s| s.api.url = text.to_owned());
        assert_eq!(url(""), NO_PROBLEMS, "no server is allowed");
        assert_eq!(url("https://hub.example.org"), NO_PROBLEMS);
        assert_eq!(url("http://localhost:8088"), NO_PROBLEMS);
        assert_eq!(
            url("http://10.0.2.2:8088"),
            [Problem::ApiUrlNotSecure("http://10.0.2.2:8088".to_owned())]
        );
    }

    #[test]
    fn a_wallpaper_name_cannot_reach_another_drive_or_stream() {
        for name in [
            "C:wall.png",
            "wall.png:stream",
            "wall\n.png",
            "wall\u{0}.png",
        ] {
            let problems = problems_with(|s| s.branding.wallpaper = Some(name.to_owned()));
            assert_eq!(
                problems,
                [Problem::WallpaperNotAFileName(name.to_owned())],
                "{name:?}"
            );
        }
    }

    #[test]
    fn checks_the_wifi_settings_without_repeating_the_password() {
        use crate::wifi::{Wifi, WifiPassword};
        let wifi = |ssid: &str, password: Option<&str>| {
            problems_with(|s| {
                s.wifi = Some(Wifi {
                    ssid: ssid.to_owned(),
                    password: password.map(WifiPassword::new),
                    security: None,
                    hidden: false,
                });
            })
        };
        assert_eq!(wifi("venue", Some("12345678")), NO_PROBLEMS);
        assert_eq!(wifi("open", None), NO_PROBLEMS);
        assert_eq!(wifi("", None), [Problem::WifiSsidInvalid]);
        assert_eq!(wifi("venue", Some("short")), [Problem::WifiPasswordInvalid]);
        let message = Problem::WifiPasswordInvalid.to_string();
        assert!(!message.contains("short"));
        let enterprise = problems_with(|s| {
            s.wifi = Some(Wifi {
                ssid: "corp".to_owned(),
                password: None,
                security: Some(crate::wifi::WifiSecurity::WpaEnterprise),
                hidden: false,
            });
        });
        assert_eq!(enterprise, [Problem::WifiSecurityUnsupported]);
        let keyless = problems_with(|s| {
            s.wifi = Some(Wifi {
                ssid: "corp".to_owned(),
                password: None,
                security: Some(crate::wifi::WifiSecurity::Wpa3Sae),
                hidden: false,
            });
        });
        assert_eq!(keyless, [Problem::WifiPasswordMissing]);
    }

    #[test]
    fn the_retention_is_at_least_one_day() {
        assert_eq!(
            problems_with(|s| s.recording.retention_days = Some(0)),
            [Problem::RetentionDaysZero]
        );
        assert_eq!(
            problems_with(|s| s.recording.retention_days = Some(30)),
            NO_PROBLEMS
        );
    }

    #[test]
    fn the_admin_password_must_be_a_hash() {
        let hash = |text: &str| problems_with(|s| s.admin_password_hash = Some(text.to_owned()));
        assert_eq!(hash("$6$salt$abcdef"), NO_PROBLEMS);
        assert_eq!(hash("$y$j9T$salt$abcdef"), NO_PROBLEMS);
        assert_eq!(hash("$6$rounds=5000$salt$abcdef"), NO_PROBLEMS);
        for bad in [
            "",
            "plain-password",
            "$",
            "$6",
            "$$x",
            "$6$",
            "$6$$",
            "$6$salt$",
            "$6$rounds=5000$salt$",
            "$y$j9T$salt$",
            "$6$a b$c",
            "$6$a:b$c",
        ] {
            assert_eq!(hash(bad), [Problem::AdminPasswordHashInvalid], "{bad:?}");
        }
        assert_eq!(problems_with(|_| {}), NO_PROBLEMS);
    }

    fn file(name: &str, number: usize) -> StickFile {
        StickFile {
            name: name.to_owned(),
            target: FileTarget::Desktop,
            stored: crate::files::stored_name(number),
            size: 10,
            sha256: "ab".repeat(32),
        }
    }

    #[test]
    fn a_list_of_files_is_checked_before_the_agent_writes_anything() {
        let files = |list: Vec<StickFile>| problems_with(|s| s.files = list);
        assert_eq!(files(vec![file("a.pdf", 1), file("b.pdf", 2)]), NO_PROBLEMS);
        assert_eq!(
            files(vec![file("../a.pdf", 1)]),
            [Problem::FileNameInvalid("../a.pdf".to_owned())]
        );
        assert_eq!(
            files(vec![file("a.pdf", 1), file("A.PDF", 2)]),
            [Problem::FileNameRepeated("A.PDF".to_owned())]
        );
        let mut elsewhere = file("A.PDF", 2);
        elsewhere.target = FileTarget::Documents;
        assert_eq!(files(vec![file("a.pdf", 1), elsewhere]), NO_PROBLEMS);
        assert_eq!(
            files(vec![file("a.pdf", 1), file("b.pdf", 1)]),
            [Problem::FileStoredNameInvalid("b.pdf".to_owned())]
        );
        let mut by_name = file("a.pdf", 1);
        by_name.stored = "config.json".to_owned();
        assert_eq!(
            files(vec![by_name]),
            [Problem::FileStoredNameInvalid("a.pdf".to_owned())]
        );
        let mut unsummed = file("a.pdf", 1);
        unsummed.sha256 = "xyz".to_owned();
        assert_eq!(
            files(vec![unsummed]),
            [Problem::FileChecksumInvalid("a.pdf".to_owned())]
        );
    }

    #[test]
    fn a_file_cannot_be_stored_under_the_name_of_the_wallpaper() {
        let problems = problems_with(|s| {
            s.branding.wallpaper = Some("FILE-1".to_owned());
            s.files = vec![file("a.pdf", 1)];
        });
        assert_eq!(
            problems,
            [Problem::FileStoredNameInvalid("a.pdf".to_owned())]
        );
        let fine = problems_with(|s| {
            s.branding.wallpaper = Some("wall.png".to_owned());
            s.files = vec![file("a.pdf", 1)];
        });
        assert_eq!(fine, NO_PROBLEMS);
    }

    #[test]
    fn too_many_or_too_large_files_are_refused() {
        let many: Vec<StickFile> = (1..=MAX_STICK_FILES + 1)
            .map(|n| file(&format!("f{n}.txt"), n.min(MAX_STICK_FILES)))
            .collect();
        let problems = problems_with(|s| s.files = many);
        assert!(problems.contains(&Problem::TooManyFiles(MAX_STICK_FILES + 1)));

        let mut first = file("a.bin", 1);
        first.size = MAX_STICK_FILES_TOTAL_BYTES;
        let mut second = file("b.bin", 2);
        second.size = 1;
        assert_eq!(
            problems_with(|s| s.files = vec![first.clone()]),
            NO_PROBLEMS
        );
        assert_eq!(
            problems_with(|s| s.files = vec![first, second]),
            [Problem::FilesTooLarge]
        );
        let mut huge = file("c.bin", 1);
        huge.size = u64::MAX;
        let mut more = file("d.bin", 2);
        more.size = u64::MAX;
        assert_eq!(
            problems_with(|s| s.files = vec![huge, more]),
            [Problem::FilesTooLarge],
            "the sum cannot wrap around"
        );
    }

    #[test]
    fn a_stick_file_needs_the_current_format() {
        let mut config = StickConfig {
            schema: SCHEMA,
            stick_id: StickId::parse("s1").expect("valid id"),
            created_at: "2026-11-10T15:22".parse().expect("valid time"),
            token: Token::new("t"),
            machine_number: None,
            settings: Settings::default(),
        };
        assert_eq!(config.validate(), NO_PROBLEMS);
        config.schema = LEGACY_SCHEMA;
        assert_eq!(
            config.validate(),
            NO_PROBLEMS,
            "the first format is still read"
        );
        config.schema = SCHEMA + 1;
        assert_eq!(config.validate(), [Problem::UnsupportedSchema(SCHEMA + 1)]);
        config.schema = 0;
        assert_eq!(config.validate(), [Problem::UnsupportedSchema(0)]);
        config.schema = SCHEMA;

        config.token = Token::new("");
        assert_eq!(config.validate(), [Problem::TokenEmpty]);
        config.token = Token::new("t");

        config.machine_number = Some(0);
        assert_eq!(config.validate(), [Problem::MachineNumberZero]);
        config.machine_number = Some(3);
        assert_eq!(config.validate(), NO_PROBLEMS);

        // Nothing usable is left of the name once the characters a host name cannot have are gone.
        config.settings.branding.computer_name_pattern = "{team}".to_owned();
        config.settings.team = "!!!".to_owned();
        assert_eq!(config.validate(), [Problem::ComputerNameUnusable]);
    }

    const PIN: &str = "diFrl2knkd+hZ33dSQ2LacRZxLySXKUnJeiLdM79VWI=";
    const RECIPIENT: &str = "age15feryxhrdz9m6y09mr8wrerwzgj6f8ntxvhxyrdlm5aahn0t09nl4ujy86";

    fn at(text: &str) -> crate::Timestamp {
        text.parse().expect("time")
    }

    #[test]
    fn a_contest_window_must_be_a_real_window() {
        let window = |start: &str, end: &str| {
            problems_with(|s| {
                s.contest_window = Some(crate::ContestWindow {
                    start: at(start),
                    end: at(end),
                });
            })
        };
        assert_eq!(
            window("2026-12-10T08:00:00Z", "2026-12-10T13:00:00Z"),
            NO_PROBLEMS
        );
        assert_eq!(
            window("2026-12-10T08:00:00Z", "2026-12-10T08:00:00Z"),
            [Problem::ContestWindowInvalid]
        );
        assert_eq!(
            window("2026-12-10T08:00:00Z", "2026-12-25T08:00:00Z"),
            [Problem::ContestWindowInvalid]
        );
    }

    #[test]
    fn the_data_recipient_must_be_an_age_public_key() {
        let recipient = |text: &str| problems_with(|s| s.data_recipient = Some(text.to_owned()));
        assert_eq!(recipient(RECIPIENT), NO_PROBLEMS);
        let secret_key = format!("AGE-SECRET-KEY-1{}", &RECIPIENT[4..]);
        for bad in [
            "",
            &RECIPIENT[..61],
            &format!("{RECIPIENT}q"),
            &RECIPIENT.to_uppercase(),
            &RECIPIENT.replacen('f', "b", 1),
            &RECIPIENT.replacen("age1", "age2", 1),
            &secret_key,
        ] {
            assert_eq!(recipient(bad), [Problem::DataRecipientInvalid], "{bad:?}");
        }
    }

    #[test]
    fn hub_pins_are_canonical_base64_sha256_and_at_most_four() {
        let pins = |list: &[&str]| {
            problems_with(|s| s.hub_pins = list.iter().map(|p| (*p).to_owned()).collect())
        };
        let other = "UWAGeUddVMfc6fJWIMVsLncfEGKCDRdfyqav0tQYDl0=";
        assert_eq!(pins(&[PIN, other]), NO_PROBLEMS);
        assert_eq!(pins(&[PIN; 5]).first(), Some(&Problem::TooManyHubPins(5)));
        // The same 32 bytes with a spare bit set at the end: not the one spelling.
        let not_canonical = PIN.replace("VWI=", "VWJ=");
        for bad in [
            "",
            &PIN[..43],
            &PIN.replace('=', "A"),
            &PIN.replace('+', "-"),
            &not_canonical,
            "sha256/diFrl2knkd+hZ33dSQ2LacRZxLySXKUnJeiLdM79VWI=",
        ] {
            assert_eq!(
                pins(&[bad]),
                [Problem::HubPinInvalid(bad.to_owned())],
                "{bad:?}"
            );
        }
        assert_eq!(pins(&[PIN, PIN]), [Problem::HubPinInvalid(PIN.to_owned())]);
    }

    #[test]
    fn the_fallback_waits_a_bounded_time_and_pins_only_public_resolvers() {
        use crate::fallback::FallbackPolicy;
        let policy = |after_s: u16, resolvers: &[&str]| {
            problems_with(|s| {
                s.fallback = Some(FallbackPolicy {
                    enabled: true,
                    after_s,
                    resolvers: resolvers.iter().map(|r| r.parse().expect("ip")).collect(),
                });
            })
        };
        assert_eq!(policy(120, &["1.1.1.1", "9.9.9.9"]), NO_PROBLEMS);
        assert_eq!(policy(60, &[]), NO_PROBLEMS);
        assert_eq!(policy(600, &[]), NO_PROBLEMS);
        assert_eq!(policy(59, &[]), [Problem::FallbackWaitInvalid(59)]);
        assert_eq!(policy(601, &[]), [Problem::FallbackWaitInvalid(601)]);
        assert_eq!(
            policy(120, &["1.1.1.1"; 5]),
            [Problem::TooManyFallbackResolvers(5)]
        );
        assert_eq!(
            policy(120, &["192.168.1.1"]),
            [Problem::FallbackResolverNotPublic(
                "192.168.1.1".parse().expect("ip")
            )]
        );
    }

    #[test]
    fn the_privacy_notice_is_bounded_text_with_line_breaks() {
        let notice = |text: &str| problems_with(|s| s.privacy_notice = Some(text.to_owned()));
        assert_eq!(
            notice("We record the screen.\nAsk the organiser."),
            NO_PROBLEMS
        );
        assert_eq!(notice(&"x".repeat(MAX_PRIVACY_NOTICE_LENGTH)), NO_PROBLEMS);
        for bad in [
            "",
            &*"x".repeat(MAX_PRIVACY_NOTICE_LENGTH + 1),
            "a\rb",
            "a\u{1b}[2J",
            "a\u{202e}b",
        ] {
            assert_eq!(notice(bad), [Problem::PrivacyNoticeInvalid], "{bad:?}");
        }
    }

    #[test]
    fn the_notice_language_is_a_short_lowercase_code() {
        let language = |code: &str| problems_with(|s| s.notice_language = Some(code.to_owned()));
        for good in ["en", "ro", "fil"] {
            assert_eq!(language(good), NO_PROBLEMS, "{good}");
        }
        for bad in ["", "e", "EN", "En", "ro-RO", "română", "e1", "abcd", " en"] {
            assert_eq!(
                language(bad),
                [Problem::NoticeLanguageInvalid(bad.to_owned())],
                "{bad:?}"
            );
        }
    }

    #[test]
    fn retention_is_thirty_to_a_year() {
        let days = |n: u16| problems_with(|s| s.retention_days = Some(n));
        assert_eq!(days(MIN_RETENTION_DAYS), NO_PROBLEMS);
        assert_eq!(days(MAX_RETENTION_DAYS), NO_PROBLEMS);
        for bad in [0, MIN_RETENTION_DAYS - 1, MAX_RETENTION_DAYS + 1] {
            assert_eq!(days(bad), [Problem::RetentionDaysOutOfRange(bad)]);
        }
    }

    fn docs_file(name: &str, number: usize, size: u64) -> StickFile {
        StickFile {
            name: name.to_owned(),
            target: FileTarget::Docs,
            stored: crate::files::stored_name(number),
            size,
            sha256: "cd".repeat(32),
        }
    }

    fn package(name: &str, file: &str, size: u64) -> DocPackage {
        DocPackage {
            name: name.to_owned(),
            file: file.to_owned(),
            sha256: "cd".repeat(32),
            size,
        }
    }

    #[test]
    fn documentation_archives_are_listed_once_and_matched_exactly() {
        let big = 100 * 1024 * 1024;
        let docs = |files: Vec<StickFile>, packages: Vec<DocPackage>| {
            problems_with(|s| {
                s.files = files;
                s.docs = packages;
            })
        };
        // Not counted in the small total for the home folder.
        assert_eq!(
            docs(
                vec![docs_file("cpp.tar.zst", 1, big)],
                vec![package("cppreference", "cpp.tar.zst", big)]
            ),
            NO_PROBLEMS
        );
        assert_eq!(
            docs(
                vec![docs_file("cpp.zip", 1, 10)],
                vec![package("cpp", "cpp.zip", 10)]
            ),
            [Problem::DocArchiveInvalid("cpp.zip".to_owned())]
        );
        let too_big = MAX_DOCS_ARCHIVE_BYTES + 1;
        assert_eq!(
            docs(
                vec![docs_file("cpp.tar.zst", 1, too_big)],
                vec![package("cpp", "cpp.tar.zst", too_big)]
            ),
            [Problem::DocArchiveInvalid("cpp.tar.zst".to_owned())]
        );
        assert_eq!(
            docs(
                vec![docs_file("cpp.tar.zst", 1, 10)],
                vec![package("../etc", "cpp.tar.zst", 10)]
            ),
            [Problem::DocNameInvalid("../etc".to_owned())]
        );
        assert_eq!(
            docs(
                vec![docs_file("cpp.tar.zst", 1, 10)],
                vec![package("cpp", "cpp.tar.zst", 11)]
            ),
            [Problem::DocFileMissing("cpp".to_owned())]
        );
        assert_eq!(
            docs(vec![docs_file("cpp.tar.zst", 1, 10)], vec![]),
            [Problem::DocFileUnlisted("cpp.tar.zst".to_owned())]
        );
        // A package must point at a docs file, not at a file for the home folder.
        assert_eq!(
            docs(
                vec![file("cpp.tar.zst", 1)],
                vec![package("cpp", "cpp.tar.zst", 10)]
            ),
            [Problem::DocFileMissing("cpp".to_owned())]
        );
        assert_eq!(
            docs(
                vec![docs_file("a.tar.zst", 1, 10), docs_file("b.tar.zst", 2, 10)],
                vec![package("x", "a.tar.zst", 10), package("x", "b.tar.zst", 10)]
            ),
            [Problem::DocNameRepeated("x".to_owned())]
        );
        assert_eq!(
            docs(
                vec![docs_file("a.tar.zst", 1, 10)],
                vec![package("x", "a.tar.zst", 10), package("y", "a.tar.zst", 10)]
            ),
            [Problem::DocFileUnlisted("a.tar.zst".to_owned())]
        );
        let many: Vec<_> = (0..=MAX_DOC_PACKAGES)
            .map(|n| package(&format!("p{n}"), "a.tar.zst", 10))
            .collect();
        assert_eq!(
            docs(vec![docs_file("a.tar.zst", 1, 10)], many).first(),
            Some(&Problem::TooManyDocs(MAX_DOC_PACKAGES + 1))
        );
    }
}
