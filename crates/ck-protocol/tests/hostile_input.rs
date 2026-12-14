//! Hostile input: text and JSON from outside never panic the parsers or the validator.
//! The number of cases follows `PROPTEST_CASES`.

use ck_protocol::capability::{MAX_CAPABILITY_LENGTH, is_valid_capability};
use ck_protocol::wifi::{is_valid_password, is_valid_ssid};
use ck_protocol::{
    BootReport, CommandAck, DeviceReport, EnrolmentCode, EnrolmentConfig, EvidenceRef,
    FallbackReport, Heartbeat, HeartbeatReply, MAX_ALLOWED_SITE_LENGTH, MAX_STICK_FILE_NAME_BYTES,
    PauseReport, QueueGap, SelfTestReport, SessionReply, SessionRequest, Settings, SignedCommand,
    StickId, StickMessage, TeamName, allowed_sites_sha256, is_valid_stick_file_name,
    is_valid_stored_name, to_proxy_domain, validate_allowed_site, validate_allowed_sites,
};
use proptest::prelude::*;

/// JSON-looking text, so the generator gets past the first character more often than raw noise.
fn jsonish() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![
            Just("{".to_owned()),
            Just("}".to_owned()),
            Just("[".to_owned()),
            Just("]".to_owned()),
            Just(":".to_owned()),
            Just(",".to_owned()),
            Just("null".to_owned()),
            Just("true".to_owned()),
            Just("\"team\"".to_owned()),
            Just("\"wifi\"".to_owned()),
            Just("\"version\"".to_owned()),
            Just("-1".to_owned()),
            Just("18446744073709551616".to_owned()),
            any::<String>(),
        ],
        0..24,
    )
    .prop_map(|parts| parts.concat())
}

proptest! {
    #[test]
    fn arbitrary_bytes_never_panic_the_json_parsers(bytes in prop::collection::vec(any::<u8>(), 0..512)) {
        let _ = serde_json::from_slice::<Settings>(&bytes);
        let _ = serde_json::from_slice::<SignedCommand>(&bytes);
        let _ = serde_json::from_slice::<CommandAck>(&bytes);
        let _ = serde_json::from_slice::<Heartbeat>(&bytes);
        let _ = serde_json::from_slice::<HeartbeatReply>(&bytes);
        let _ = serde_json::from_slice::<EnrolmentConfig>(&bytes);
        let _ = serde_json::from_slice::<StickMessage>(&bytes);
        let _ = serde_json::from_slice::<TeamName>(&bytes);
    }

    #[test]
    fn jsonish_text_never_panics_parsing_or_validation(text in jsonish()) {
        if let Ok(settings) = serde_json::from_str::<Settings>(&text) {
            let _ = settings.validate();
        }
        let _ = serde_json::from_str::<SignedCommand>(&text);
        let _ = serde_json::from_str::<Heartbeat>(&text);
    }

    #[test]
    fn hostile_event_payloads_never_panic_parsing_or_validation(text in jsonish()) {
        if let Ok(report) = serde_json::from_str::<BootReport>(&text) {
            let _ = report.is_valid();
        }
        if let Ok(report) = serde_json::from_str::<DeviceReport>(&text) {
            let _ = report.is_valid();
        }
        if let Ok(report) = serde_json::from_str::<SelfTestReport>(&text) {
            let _ = report.is_valid();
        }
        if let Ok(report) = serde_json::from_str::<FallbackReport>(&text) {
            let _ = report.is_valid();
        }
        if let Ok(report) = serde_json::from_str::<PauseReport>(&text) {
            let _ = report.is_valid();
        }
        if let Ok(item) = serde_json::from_str::<EvidenceRef>(&text) {
            let _ = item.is_valid();
        }
        if let Ok(gap) = serde_json::from_str::<QueueGap>(&text) {
            let _ = gap.is_valid();
        }
        if let Ok(request) = serde_json::from_str::<SessionRequest>(&text) {
            let _ = request.is_valid();
        }
        if let Ok(reply) = serde_json::from_str::<SessionReply>(&text) {
            let _ = reply.is_valid();
        }
    }

    #[test]
    fn an_accepted_bookmark_is_http_or_a_plain_offline_docs_path(url in any::<String>()) {
        if ck_protocol::is_valid_offline_docs_url(&url) {
            let path = url.strip_prefix("file:///opt/ck-docs/").expect("fixed prefix");
            prop_assert!(url.len() <= 512);
            prop_assert!(path.split('/').all(|s| !s.is_empty() && s != "." && s != ".."));
            prop_assert!(path.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b)));
        }
        let _ = ck_protocol::is_valid_bookmark_url(&url);
    }

    #[test]
    fn hostile_settings_fields_never_panic_the_validator(
        team in any::<String>(),
        site in any::<String>(),
        pattern in any::<String>(),
        label in any::<String>(),
    ) {
        let mut settings = Settings {
            team,
            site,
            ..Settings::default()
        };
        settings.branding.computer_name_pattern = pattern;
        settings.branding.usb_label = label;
        let _ = settings.validate();
    }

    #[test]
    fn ids_and_codes_never_panic_and_accepted_ones_round_trip(text in any::<String>()) {
        if let Ok(id) = StickId::parse(&text) {
            prop_assert_eq!(StickId::parse(id.as_str()).unwrap(), id);
        }
        let _ = EnrolmentCode::parse(&text);
        let _ = is_valid_ssid(&text);
        let _ = is_valid_password(&text);
        let _ = StickMessage { text: text.clone() }.is_valid();
        let _ = TeamName { team: text }.is_valid();
    }

    #[test]
    fn an_accepted_file_name_is_one_plain_visible_component(name in any::<String>()) {
        if is_valid_stick_file_name(&name) {
            prop_assert!(name.len() <= MAX_STICK_FILE_NAME_BYTES);
            prop_assert!(!name.starts_with('.') && name != "..");
            prop_assert!(!name.chars().any(|c| c.is_control() || "/\\:".contains(c)));
            prop_assert!(!name.to_ascii_lowercase().ends_with(".desktop"));
        }
        let _ = is_valid_stored_name(&name);
    }

    #[test]
    fn arbitrary_site_text_never_panics_and_accepted_sites_are_plain_names(site in any::<String>()) {
        if validate_allowed_site(&site).is_ok() {
            prop_assert!(site.len() <= MAX_ALLOWED_SITE_LENGTH);
            prop_assert!(site.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.' | b'*')));
            prop_assert!(!site.trim_start_matches("*.").contains('*'));
            prop_assert!(!to_proxy_domain(&site).contains('*'));
        }
        let _ = validate_allowed_sites(&[site.clone(), site]);
    }

    #[test]
    fn hostile_site_lists_never_panic_and_the_hash_ignores_order(
        mut sites in prop::collection::vec(any::<String>(), 0..300)
    ) {
        let _ = validate_allowed_sites(&sites);
        let forward = allowed_sites_sha256(&sites);
        sites.reverse();
        prop_assert_eq!(forward, allowed_sites_sha256(&sites));
    }

    #[test]
    fn an_accepted_capability_is_a_short_plain_name(name in any::<String>()) {
        if is_valid_capability(&name) {
            prop_assert!(!name.is_empty() && name.len() <= MAX_CAPABILITY_LENGTH);
            prop_assert!(name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'));
        }
    }
}
