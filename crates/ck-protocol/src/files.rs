//! Files the admin puts on the contestant's Desktop or in Documents, and documentation archives.
//!
//! The bytes sit on the `CKCONFIG` partition under generated names; this list, which is part of the
//! signed settings, says what each file is called on the stick, where it goes and which bytes it
//! must have. The agent copies a file only when its size and SHA-256 match the list.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Most files a stick can carry.
pub const MAX_STICK_FILES: usize = 20;

/// Longest file name on the contestant's Desktop, in bytes (ext4 allows 255; this leaves room).
pub const MAX_STICK_FILE_NAME_BYTES: usize = 100;

/// All the files together. `CKCONFIG` is 16 MiB and also holds the settings and the wallpaper, so
/// the admin tool may allow less, never more.
pub const MAX_STICK_FILES_TOTAL_BYTES: u64 = 12 * 1024 * 1024;

/// The largest documentation archive.
pub const MAX_DOCS_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;

/// The most documentation packages in one settings file.
pub const MAX_DOC_PACKAGES: usize = 16;

/// The longest package name: it becomes a folder under `/opt/ck-docs`.
pub const MAX_DOC_NAME_LENGTH: usize = 64;

/// Where a file is put.
///
/// An agent built before `docs` cannot read a settings file that has a `docs` file: write one only
/// for an image that knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum FileTarget {
    Desktop,
    Documents,
    /// A documentation archive (`.tar.zst`, at most [`MAX_DOCS_ARCHIVE_BYTES`]) that the agent
    /// unpacks into `/opt/ck-docs/<name>/`, read-only and never executable. Listed in
    /// `Settings::docs`, which names it. Not counted in [`MAX_STICK_FILES_TOTAL_BYTES`], but counted
    /// in [`MAX_STICK_FILES`] with the other files.
    Docs,
}

impl FileTarget {
    /// The folder in the contestant's home directory, or `None` for an archive the agent unpacks
    /// outside it.
    #[must_use]
    pub fn folder(self) -> Option<&'static str> {
        match self {
            Self::Desktop => Some("Desktop"),
            Self::Documents => Some("Documents"),
            Self::Docs => None,
        }
    }
}

/// One documentation package: an archive of `files` with target `docs`, unpacked into
/// `/opt/ck-docs/<name>/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocPackage {
    /// The folder under `/opt/ck-docs`. See [`is_valid_doc_name`].
    pub name: String,
    /// The `name` of the entry of `files` that holds the archive.
    pub file: String,
    /// Lowercase hex SHA-256 of the archive: the same as its entry in `files`.
    pub sha256: String,
    /// In bytes: the same as its entry in `files`.
    pub size: u64,
}

/// 1 to [`MAX_DOC_NAME_LENGTH`] lowercase letters, digits, `.`, `_` or `-`, starting with a letter
/// or digit.
#[must_use]
pub fn is_valid_doc_name(name: &str) -> bool {
    // The name is a folder the agent creates as root: no path, no `..`, no hidden folder.
    (1..=MAX_DOC_NAME_LENGTH).contains(&name.len())
        && name
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && name.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
}

/// One file for the stick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StickFile {
    /// The name the contestant sees. See [`is_valid_stick_file_name`].
    pub name: String,
    pub target: FileTarget,
    /// The file on `CKCONFIG`: `file-1`, `file-2`, and so on. Never the display name, so a name
    /// cannot clash with the settings, the signature or the wallpaper, or with a FAT short name.
    pub stored: String,
    pub size: u64,
    /// Lowercase hex SHA-256 of the file's bytes.
    pub sha256: String,
}

/// The name of the n-th file on `CKCONFIG`, counting from 1.
#[must_use]
pub fn stored_name(number: usize) -> String {
    format!("file-{number}")
}

/// Whether `name` is one of the names [`stored_name`] makes for a stick that holds at most
/// [`MAX_STICK_FILES`] files.
#[must_use]
pub fn is_valid_stored_name(name: &str) -> bool {
    name.strip_prefix("file-")
        .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|digits| digits.parse::<usize>().ok())
        .is_some_and(|number| {
            (1..=MAX_STICK_FILES).contains(&number) && stored_name(number) == name
        })
}

/// A plain file name that is safe to create in the contestant's home: one path component, no
/// control characters, not hidden, no characters Windows or a shell would treat specially, not a
/// reserved Windows device name (the admin keeps the files on Windows too), and not a `.desktop`
/// launcher, which the desktop would run.
#[must_use]
pub fn is_valid_stick_file_name(name: &str) -> bool {
    // Spaces or dots at the ends are dropped by Windows and hide the real name.
    if name.is_empty()
        || name.len() > MAX_STICK_FILE_NAME_BYTES
        || name != name.trim_matches([' ', '.'])
        || name.starts_with('.')
        || name.chars().any(is_forbidden_in_name)
    {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    // Windows treats the part before the first dot as the device name (`CON.txt` is `CON`).
    let stem = lower.split('.').next().unwrap_or_default().trim_end();
    let reserved = matches!(stem, "con" | "prn" | "aux" | "nul")
        || ["com", "lpt"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|rest| {
                // Windows also reserves COM and LPT followed by a superscript digit.
                let mut digits = rest.chars();
                matches!(
                    digits.next(),
                    Some('1'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}')
                ) && digits.next().is_none()
            })
        });
    !reserved && !lower.ends_with(".desktop")
}

fn is_forbidden_in_name(character: char) -> bool {
    character.is_control()
        || "/\\:*?\"<>|".contains(character)
        // Invisible characters and text-direction overrides make `gpj.exe` read as `exe.jpg`.
        || matches!(
            character,
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'
        )
}

/// The SHA-256 of `data` as 64 lowercase hex digits.
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(data) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// A SHA-256 as 64 lowercase hex digits.
#[must_use]
pub fn is_valid_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_names_pass() {
        for name in [
            "handout.pdf",
            "Problem set 1.pdf",
            "input-01.txt",
            "задачи.pdf",
            "a",
            "archive.tar.gz",
            "readme.desktop.txt",
        ] {
            assert!(is_valid_stick_file_name(name), "{name:?}");
        }
    }

    #[test]
    fn names_that_escape_hide_or_run_are_refused() {
        let long = "x".repeat(MAX_STICK_FILE_NAME_BYTES + 1);
        for name in [
            "",
            ".",
            "..",
            ".bashrc",
            ".hidden.pdf",
            "../etc/passwd",
            "a/b.pdf",
            "a\\b.pdf",
            "C:file.pdf",
            "file.pdf:stream",
            "a\nb.pdf",
            "a\u{0}b.pdf",
            "a\u{7f}b.pdf",
            "a\u{202e}fdp.exe",
            "a\u{200b}b.pdf",
            "what?.pdf",
            "a*.pdf",
            "a|b",
            "a<b>",
            "q\"q",
            " lead.pdf",
            "trail.pdf ",
            "trail.",
            "CON",
            "con.txt",
            "Nul.tar.gz",
            "COM1",
            "lpt9.log",
            "COM\u{b9}.txt",
            "lpt\u{b2}.pdf",
            "com\u{b3}",
            "launcher.desktop",
            "Launcher.DESKTOP",
            long.as_str(),
        ] {
            assert!(!is_valid_stick_file_name(name), "{name:?}");
        }
        assert!(is_valid_stick_file_name("com10.txt"), "only COM1 to COM9");
        assert!(is_valid_stick_file_name("console.txt"));
    }

    #[test]
    fn stored_names_are_the_generated_ones_only() {
        assert_eq!(stored_name(1), "file-1");
        for number in 1..=MAX_STICK_FILES {
            assert!(is_valid_stored_name(&stored_name(number)));
        }
        for name in [
            "",
            "file-",
            "file-0",
            "file-01",
            "file-21",
            "file-1.pdf",
            "File-1",
            "config.json",
            "../file-1",
            "file--1",
            "file-+1",
            "file-١",
        ] {
            assert!(!is_valid_stored_name(name), "{name:?}");
        }
    }

    #[test]
    fn a_checksum_is_64_lowercase_hex_digits() {
        assert!(is_valid_sha256(&"a0".repeat(32)));
        assert!(is_valid_doc_name("cppreference"));
        assert!(is_valid_doc_name("python-3.12_en"));
        for bad in [
            "",
            ".hidden",
            "..",
            "-x",
            "a/b",
            "A",
            "a b",
            &"a".repeat(65),
        ] {
            assert!(!is_valid_doc_name(bad), "{bad:?}");
        }
        assert_eq!(FileTarget::Docs.folder(), None);
        assert_eq!(
            serde_json::to_value(FileTarget::Docs).expect("json"),
            serde_json::json!("docs")
        );
        assert!(!is_valid_sha256(&"A0".repeat(32)));
        assert!(!is_valid_sha256(&"a".repeat(63)));
        assert!(!is_valid_sha256(&"g".repeat(64)));
        assert!(!is_valid_sha256(""));
    }
}
