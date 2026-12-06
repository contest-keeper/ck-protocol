//! The organiser's lists of allowed websites, set from the Hub with the `set_allowed_sites` and
//! `replace_allowed_sites` commands (see `docs/commands.md`).
//!
//! The Hub checks every entry before it signs a command and the agent checks it again before it
//! touches the proxy, with the functions in this module, so both sides agree on what is allowed.
//! The `set_allowed_sites` list is an overlay: it is added to the list from the settings file and
//! never removes an entry of that list. The `replace_allowed_sites` list takes the place of both.
//!
//! What counts as a public suffix comes from the `psl` crate (the Public Suffix List, both sections),
//! so the check is only as new as the revision of this crate that a program pins.

use std::fmt::Write as _;

use sha2::{Digest, Sha256};

/// The most entries one list may have.
pub const MAX_ALLOWED_SITES: usize = 200;

/// The longest entry in characters, including a leading `*.`. A host name is 253 at most.
pub const MAX_ALLOWED_SITE_LENGTH: usize = 255;

const MAX_HOST_LENGTH: usize = 253;
const MAX_LABEL_LENGTH: usize = 63;

/// Last labels that name a network that is not the public internet. A stick has no business
/// reaching these through the proxy, and a name under them could point at the venue's own network.
const PRIVATE_SUFFIXES: &[&str] = &[
    "local",
    "localhost",
    "internal",
    "lan",
    "home",
    "corp",
    "intranet",
    "private",
    "invalid",
    "test",
    "arpa",
    "onion",
    "localdomain",
];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SiteError {
    #[error("the list has more than {MAX_ALLOWED_SITES} sites")]
    TooMany,
    #[error("the list names '{0}' twice")]
    Duplicate(String),
    #[error("'{site}' is not an allowed site: {reason}")]
    Invalid { site: String, reason: &'static str },
}

/// Checks one entry: a lowercase host name such as `example.org`, or one leading wildcard such as
/// `*.example.org`, which stands for the name and every name below it.
///
/// # Errors
/// What is wrong with the entry. The error shows at most 80 characters of it.
pub fn validate_allowed_site(site: &str) -> Result<(), SiteError> {
    let invalid = |reason| SiteError::Invalid {
        site: site.chars().take(80).collect(),
        reason,
    };
    if site.len() > MAX_ALLOWED_SITE_LENGTH {
        return Err(invalid("it is too long"));
    }
    let host = site.strip_prefix("*.").unwrap_or(site);
    // Every later check looks at ASCII letters, digits, '-' and '.', so anything else (spaces,
    // ports, paths, schemes, IPv6, non-ASCII lookalike characters, a second '*') stops here.
    if !host
        .bytes()
        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.'))
    {
        return Err(invalid(
            "use lowercase letters, digits, '-' and '.', with at most one leading '*.'",
        ));
    }
    if host.len() > MAX_HOST_LENGTH {
        return Err(invalid("it is too long"));
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return Err(invalid(
            "a name needs a dot; a bare top-level domain is not allowed",
        ));
    }
    for label in &labels {
        if label.is_empty() || label.len() > MAX_LABEL_LENGTH {
            return Err(invalid(
                "a part between dots is empty or longer than 63 characters",
            ));
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err(invalid("a part cannot start or end with '-'"));
        }
        // Encoded (punycode) names can look like another site.
        if label.starts_with("xn--") {
            return Err(invalid("encoded (xn--) names are not allowed"));
        }
    }
    // An address ends in a number ("1.2.3.4", "0x7f.1", "127.0.0.0x1"); a real top-level domain is
    // letters only (an encoded xn-- one was refused above).
    let last = labels[labels.len() - 1];
    if !last.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(invalid(
            "the last part must be letters only; an IP address is not allowed",
        ));
    }
    if PRIVATE_SUFFIXES.contains(&last) {
        return Err(invalid("a private or internal name is not allowed"));
    }
    // The host is itself a public suffix (ICANN or private hosting, such as `co.uk`, `r2.dev` or
    // `s3.amazonaws.com`): the list says it has no owner, so allowing it, or all below it, allows every
    // registrant. A name the list does not know is treated like a one-label suffix, so it has a domain.
    if psl::domain(host.as_bytes()).is_none() {
        return Err(invalid("it is a public suffix shared by many owners"));
    }
    Ok(())
}

/// Checks a whole list: at most [`MAX_ALLOWED_SITES`] entries, each valid, none twice. An empty
/// list is valid and clears the overlay.
///
/// # Errors
/// The first problem found.
pub fn validate_allowed_sites(sites: &[String]) -> Result<(), SiteError> {
    if sites.len() > MAX_ALLOWED_SITES {
        return Err(SiteError::TooMany);
    }
    for site in sites {
        validate_allowed_site(site)?;
    }
    let mut sorted: Vec<&String> = sites.iter().collect();
    sorted.sort();
    for pair in sorted.windows(2) {
        if pair[0] == pair[1] {
            return Err(SiteError::Duplicate(pair[0].clone()));
        }
    }
    Ok(())
}

/// The entry in the proxy's `dstdomain` syntax, the same as the settings file's `allowed_domains`:
/// `example.org` stays as it is and `*.example.org` becomes `.example.org`. Call it on a valid entry.
#[must_use]
pub fn to_proxy_domain(site: &str) -> String {
    match site.strip_prefix("*.") {
        Some(rest) => format!(".{rest}"),
        None => site.to_owned(),
    }
}

/// The reverse of [`to_proxy_domain`]: `.example.org` becomes `*.example.org`. For showing what a
/// proxy list holds; the result may be an entry [`validate_allowed_site`] refuses.
#[must_use]
pub fn from_proxy_domain(domain: &str) -> String {
    match domain.strip_prefix('.') {
        Some(rest) => format!("*.{rest}"),
        None => domain.to_owned(),
    }
}

/// SHA-256 as 64 lowercase hex digits over the list in canonical form: the entries sorted by byte
/// order, joined with a single `\n`, no trailing newline. The empty list hashes the empty text. The
/// agent reports it in the heartbeat as `allowed_sites_sha256` and the Hub compares it with its own.
#[must_use]
pub fn allowed_sites_sha256(sites: &[String]) -> String {
    let mut sorted: Vec<&str> = sites.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    sorted.dedup();
    let digest = Sha256::digest(sorted.join("\n").as_bytes());
    let mut hex = String::with_capacity(64);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(sites: &[&str]) -> Vec<String> {
        sites.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_proxy_domain_reads_back_as_the_entry_it_came_from() {
        for site in ["example.org", "*.example.org"] {
            assert_eq!(from_proxy_domain(&to_proxy_domain(site)), site);
        }
    }

    #[test]
    fn accepts_host_names_and_one_leading_wildcard() {
        for site in [
            "example.org",
            "*.example.org",
            "a-b.example.org",
            "x1.y2.example.co.uk",
            "*.cppreference.com",
            "1password.com",
            "*.sub.github.io",
        ] {
            assert_eq!(validate_allowed_site(site), Ok(()), "{site}");
        }
    }

    #[test]
    fn refuses_what_is_not_a_plain_public_host_name() {
        let long_label = format!("{}.org", "a".repeat(64));
        let long_name = format!("{}.org", "a.".repeat(130));
        let long_entry = format!("{}.org", "a".repeat(260));
        for site in [
            "",
            "*",
            "*.",
            "example",
            "localhost",
            "*.localhost",
            "Example.org",
            "EXAMPLE.ORG",
            "example.org.",
            ".example.org",
            "ex ample.org",
            " example.org",
            "example.org ",
            "example.org\n",
            "example.org:8080",
            "example.org/path",
            "https://example.org",
            "user@example.org",
            "example..org",
            "-a.org",
            "a-.org",
            "a.-b.org",
            "*.*.example.org",
            "a.*.example.org",
            "**.example.org",
            "*example.org",
            "*.com",
            "*.org",
            "*.co.uk",
            "*.github.io",
            "co.uk",
            "1.2.3.4",
            "*.1.2.3",
            "127.0.0.1",
            "0x7f.1",
            "127.0.0.0x1",
            "0x7f.0x0.0x0.0x1",
            "a.b.c1",
            "a.b.c-d",
            "0177.0.0.1",
            "2130706433",
            "10.0.0.1",
            "[::1]",
            "::1",
            "2001:db8::1",
            "printer.local",
            "host.internal",
            "router.lan",
            "intranet.corp",
            "*.local",
            "x.home.arpa",
            "xn--e1afmkfd.org",
            "*.xn--80ak6aa92e.com",
            "пример.рф",
            "exämple.org",
            "example.org\u{0}",
            "exa\u{202e}mple.org",
            "e\u{200b}xample.org",
            "example.org?x=1",
            "exa_mple.org",
            long_label.as_str(),
            long_name.as_str(),
            long_entry.as_str(),
        ] {
            assert!(
                validate_allowed_site(site).is_err(),
                "{site:?} should be refused"
            );
        }
    }

    /// Suffixes the old hand-written table did not have: second-level registries, private hosting
    /// domains and nested ones. A wildcard over any of them allows every registrant below it.
    #[test]
    fn public_suffixes_of_the_whole_list_are_refused() {
        for suffix in [
            "com.ua",
            "com.pl",
            "co.id",
            "com.vn",
            "school.sch.uk",
            "onrender.com",
            "fly.dev",
            "r2.dev",
            "ngrok-free.app",
            "trycloudflare.com",
            "googleapis.com",
            "pythonanywhere.com",
            "s3.amazonaws.com",
            "blob.core.windows.net",
            "azurestaticapps.net",
            "localdomain",
        ] {
            for entry in [suffix.to_owned(), format!("*.{suffix}")] {
                assert!(
                    validate_allowed_site(&entry).is_err(),
                    "{entry} should be refused"
                );
            }
        }
        // One level below a suffix is a registrant's own name.
        for entry in [
            "a.onrender.com",
            "*.a.onrender.com",
            "a.com.ua",
            "bucket.s3.amazonaws.com",
        ] {
            assert_eq!(validate_allowed_site(entry), Ok(()), "{entry}");
        }
    }

    #[test]
    fn the_longest_allowed_name_passes_and_one_more_character_does_not() {
        let label = "a".repeat(63);
        let name = format!("{label}.{label}.{label}.{}.org", "b".repeat(57));
        assert_eq!(name.len(), 253);
        assert_eq!(validate_allowed_site(&name), Ok(()));
        assert!(validate_allowed_site(&format!("c{name}")).is_err());
        assert_eq!(validate_allowed_site(&format!("*.{name}")), Ok(()));
    }

    #[test]
    fn a_list_has_a_size_limit_and_no_repeats() {
        assert_eq!(validate_allowed_sites(&[]), Ok(()));
        let full: Vec<String> = (0..MAX_ALLOWED_SITES)
            .map(|i| format!("s{i}.example.org"))
            .collect();
        assert_eq!(validate_allowed_sites(&full), Ok(()));
        let mut over = full.clone();
        over.push("extra.example.org".to_owned());
        assert_eq!(validate_allowed_sites(&over), Err(SiteError::TooMany));
        assert_eq!(
            validate_allowed_sites(&list(&["a.org", "b.org", "a.org"])),
            Err(SiteError::Duplicate("a.org".to_owned()))
        );
        // A name and its wildcard are different entries.
        assert_eq!(validate_allowed_sites(&list(&["a.org", "*.a.org"])), Ok(()));
        assert!(matches!(
            validate_allowed_sites(&list(&["a.org", "bad host"])),
            Err(SiteError::Invalid { .. })
        ));
    }

    #[test]
    fn an_error_does_not_echo_a_whole_hostile_entry() {
        let error = validate_allowed_site(&"x".repeat(5000)).expect_err("too long");
        assert!(error.to_string().len() < 200);
    }

    #[test]
    fn a_wildcard_becomes_the_proxy_leading_dot() {
        assert_eq!(to_proxy_domain("*.example.org"), ".example.org");
        assert_eq!(to_proxy_domain("example.org"), "example.org");
    }

    #[test]
    fn the_hash_is_over_the_sorted_newline_joined_list() {
        // printf 'a.org\nb.org' | sha256sum
        assert_eq!(
            allowed_sites_sha256(&list(&["b.org", "a.org"])),
            "39378200b382ecc578df99a611828fbdd5e317fcacd80d76fb84c1d9102d85e2"
        );
        // No trailing newline: the empty list is the hash of the empty text.
        assert_eq!(
            allowed_sites_sha256(&[]),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_ne!(
            allowed_sites_sha256(&list(&["a.org"])),
            allowed_sites_sha256(&list(&["a.org", "*.a.org"]))
        );
    }
}
