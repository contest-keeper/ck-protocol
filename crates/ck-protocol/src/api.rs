use serde::{Deserialize, Serialize};

/// The stick's secret is not here; it belongs to the stick (see `StickConfig`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Api {
    /// Base URL of the Hub. Empty means no reporting.
    pub url: String,
    pub heartbeat_s: u64,
}

impl Default for Api {
    fn default() -> Self {
        Self {
            url: String::new(),
            heartbeat_s: 15,
        }
    }
}

#[must_use]
pub fn is_valid_http_url(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // No "user:password@host": credentials must never travel in an address, and they would be
    // copied into error messages.
    !host.is_empty()
        && !host.starts_with(':')
        && !host.contains('@')
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Where the image keeps its offline documents; the only local place a bookmark may point to.
pub const OFFLINE_DOCS_PREFIX: &str = "file:///opt/ck-docs/";

/// The longest bookmark address accepted, in bytes.
pub const MAX_BOOKMARK_URL_LENGTH: usize = 512;

/// An offline document bookmark: `file:///opt/ck-docs/` plus a plain relative path. Letters,
/// digits, `.`, `_`, `-` and `/` only, so no `%`-encoding, query, fragment, backslash or non-ASCII
/// trick can lead out of the folder.
#[must_use]
pub fn is_valid_offline_docs_url(url: &str) -> bool {
    let Some(path) = url.strip_prefix(OFFLINE_DOCS_PREFIX) else {
        return false;
    };
    // Bounds the size, and keeps the browser policy and the settings reader on the same short list.
    url.len() <= MAX_BOOKMARK_URL_LENGTH
        && !path.is_empty()
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'))
        // An empty or dot segment is `//`, `/./` or `/../`: a way out of the folder.
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

/// A bookmark address: an http(s) page, or an offline document under `/opt/ck-docs/`.
#[must_use]
pub fn is_valid_bookmark_url(url: &str) -> bool {
    (is_valid_http_url(url) && url.len() <= MAX_BOOKMARK_URL_LENGTH)
        || is_valid_offline_docs_url(url)
}

/// The Hub address of a stick: `https://`, or `http://` only to this machine. A stick sends its
/// enrolment code and its reports there, and the agent refuses plain http to anything else.
#[must_use]
pub fn is_valid_hub_url(url: &str) -> bool {
    if !is_valid_http_url(url) {
        return false;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return true;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(ipv6) => ipv6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_web_addresses_and_rejects_other_text() {
        for url in [
            "http://10.0.2.2:8088",
            "https://hub.example.org",
            "https://a.b/c?d#e",
        ] {
            assert!(is_valid_http_url(url), "{url} should be valid");
        }
        for url in [
            "",
            "hub.example.org",
            "ftp://x.org",
            "https://",
            "http://:80",
            "https://a b.org",
            "https://user:secret@hub.example.org",
        ] {
            assert!(!is_valid_http_url(url), "{url:?} should be invalid");
        }
    }

    #[test]
    fn a_hub_address_is_https_or_plain_http_to_this_machine() {
        for url in [
            "https://hub.example.org",
            "http://localhost:8088",
            "http://127.0.0.1:8088/x",
            "http://[::1]:8088",
        ] {
            assert!(is_valid_hub_url(url), "{url} should be valid");
        }
        for url in [
            "http://10.0.2.2:8088",
            "http://hub.example.org",
            "http://localhost.evil.org",
            "http://127.0.0.1.evil.org",
            "ftp://localhost",
        ] {
            assert!(!is_valid_hub_url(url), "{url:?} should be invalid");
        }
    }

    #[test]
    fn a_bookmark_may_open_only_the_offline_docs_folder() {
        for url in [
            "file:///opt/ck-docs/cppreference/index.html",
            "file:///opt/ck-docs/a_b-c.d/x",
            "https://en.cppreference.com/w/",
        ] {
            assert!(is_valid_bookmark_url(url), "{url} should be valid");
        }
        let long = format!(
            "{OFFLINE_DOCS_PREFIX}{}",
            "a".repeat(MAX_BOOKMARK_URL_LENGTH)
        );
        let long_http = format!("https://x.org/{}", "a".repeat(MAX_BOOKMARK_URL_LENGTH));
        for url in [
            "",
            "file:///opt/ck-docs/",
            "file:///opt/ck-docs",
            "file:///opt/ck-docs/../etc/passwd",
            "file:///opt/ck-docs/a/../../etc/passwd",
            "file:///opt/ck-docs/./a",
            "file:///opt/ck-docs//etc/passwd",
            "file:///opt/ck-docs/a/",
            "file:///opt/ck-docs/%2e%2e/etc/passwd",
            "file:///opt/ck-docs/%2E%2E%2fetc",
            "file:///opt/ck-docs/..%2f..%2fetc",
            "file:///opt/ck-docs/a\\..\\b",
            "file:///opt/ck-docs/a?x=1",
            "file:///opt/ck-docs/a#frag",
            "file:///opt/ck-docs/a b",
            "file:///opt/ck-docs/a\nb",
            "file:///opt/ck-docs/\u{202e}a",
            "file:///opt/ck-docs/rom\u{e2}n\u{103}",
            "file:///opt/ck-docs/a:b",
            "file:///opt/ck-docs/a@b",
            "file:///opt/ck-docsx/a",
            "file:///OPT/ck-docs/a",
            "FILE:///opt/ck-docs/a",
            "file://localhost/opt/ck-docs/a",
            "file://host/opt/ck-docs/a",
            "file:/opt/ck-docs/a",
            "file:///opt/ck-docs-evil/a",
            "file:///etc/passwd",
            "file:///opt/other/a",
            "file:///opt/ck-docs/..",
            "javascript:alert(1)",
            "data:text/html,x",
            "ftp://x.org/a",
            "view-source:file:///opt/ck-docs/a",
            "about:blank",
            "chrome://settings",
            long.as_str(),
            long_http.as_str(),
        ] {
            assert!(!is_valid_bookmark_url(url), "{url:?} should be invalid");
        }
    }
}
