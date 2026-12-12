//! Rotating a stick's secret (`POST /api/v1/stick/session`) and the tags and headers of the signed
//! messages. The design is in `docs/signatures.md`; the key derivation is in `ck-crypto`.

use serde::{Deserialize, Serialize};

use crate::event::is_valid_boot_id;
use crate::files::is_valid_sha256;
use crate::heartbeat::Protection;
use crate::ids::{StickId, Token};
use crate::time::Timestamp;

pub const SESSION_PATH: &str = "/api/v1/stick/session";

/// The `secret_id` of a stick's first secret, the one it was enrolled with.
pub const ENROL_SECRET_ID: &str = "enrol";

/// Which secret a request's boot started with. Not signed: the Hub looks the secret up by it and
/// then checks that the boot is bound to that secret, never trusting the header alone.
pub const SECRET_ID_HEADER: &str = "X-CK-Secret-Id";

/// Which key signs a request: [`KEY_ONLINE`] or [`KEY_OFFLINE`]. The Hub tries only that one.
pub const KEY_HEADER: &str = "X-CK-Key";
pub const KEY_ONLINE: &str = "online";
pub const KEY_OFFLINE: &str = "offline";

/// `2` when the body is signed behind its domain tag (the `*_SIGNATURE_DOMAIN` constants).
/// Left out, the body is signed as it is (version 1).
pub const SIGNATURE_VERSION_HEADER: &str = "X-CK-Signature-Version";
pub const SIGNATURE_VERSION_TAGGED: &str = "2";

/// Signed in front of the body of a heartbeat, with signature version 2.
pub const HEARTBEAT_SIGNATURE_DOMAIN: &[u8] = b"ck-heartbeat-v1\n";
/// Signed in front of the body of an event, with signature version 2.
pub const EVENT_SIGNATURE_DOMAIN: &[u8] = b"ck-event-v1\n";
/// Signed in front of the body of an upload start, with signature version 2.
pub const UPLOAD_START_SIGNATURE_DOMAIN: &[u8] = b"ck-upload-start-v1\n";
/// Signed in front of the body of a [`SessionRequest`]. A session request is always tagged.
pub const SESSION_SIGNATURE_DOMAIN: &[u8] = b"ck-session-v1\n";

/// The most offline boots one session request may list.
pub const MAX_OFFLINE_BOOTS: usize = 32;

/// The longest secret id.
pub const MAX_SECRET_ID_LENGTH: usize = 64;

/// 1 to [`MAX_SECRET_ID_LENGTH`] letters, digits or `-`, or [`ENROL_SECRET_ID`].
#[must_use]
pub fn is_valid_secret_id(id: &str) -> bool {
    // It goes into a header and a store key: no space, control character or separator.
    (1..=MAX_SECRET_ID_LENGTH).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// 32 bytes as URL-safe base64 without padding (43 characters): the shape of a stick secret made
/// by `ck_crypto::generate_stick_token` and of a boot nonce.
#[must_use]
pub fn is_valid_32_byte_base64(text: &str) -> bool {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let value = |b: &u8| ALPHABET.iter().position(|c| c == b);
    let bytes = text.as_bytes();
    // The last character carries two spare bits that must be zero, so each value has one spelling.
    bytes.len() == 43
        && bytes.iter().all(|b| value(b).is_some())
        && value(&bytes[42]).is_some_and(|v| v % 4 == 0)
}

/// What a stick sends to rotate its secret, signed with the secret it holds now behind
/// [`SESSION_SIGNATURE_DOMAIN`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRequest {
    pub stick_id: StickId,
    pub boot_id: String,
    /// The id of the secret that signs this request, as the Hub gave it at the last rotation;
    /// [`ENROL_SECRET_ID`] for the first.
    pub secret_id: String,
    /// SHA-256 of what identifies this stick's hardware and image, 64 lowercase hex digits.
    pub fingerprint_sha256: String,
    /// The stick's own report, which a changed OS can fake: see [`Protection`].
    pub protection: Protection,
    pub sent_at: Timestamp,
    /// Boots this secret signed while offline that the Hub has not bound yet, at most
    /// [`MAX_OFFLINE_BOOTS`]. Only these, and boots already bound to this secret, may still be
    /// verified with it after the rotation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offline_boots: Vec<String>,
}

impl SessionRequest {
    /// Every id has its shape, the list is short and has no repeats.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        // Each listed boot keeps an old secret valid: the list must stay short and exact.
        let boots_ok = self.offline_boots.len() <= MAX_OFFLINE_BOOTS
            && self.offline_boots.iter().enumerate().all(|(at, boot)| {
                is_valid_boot_id(boot) && !self.offline_boots[..at].contains(boot)
            });
        is_valid_boot_id(&self.boot_id)
            && is_valid_secret_id(&self.secret_id)
            && is_valid_sha256(&self.fingerprint_sha256)
            && boots_ok
    }
}

/// The Hub's answer to a [`SessionRequest`]. Sent only over TLS, and never logged.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionReply {
    /// Replaces the secret the request was signed with. The stick writes it atomically before it
    /// uses it. It does not replace the token in `config.json`, which is signed with the settings.
    pub next_secret: Token,
    pub next_secret_id: String,
    /// 32 random bytes, URL-safe base64 without padding. Mixed into this boot's key and kept only
    /// in RAM: no disk ever holds it.
    pub boot_nonce: String,
    pub hub_time: Timestamp,
}

impl std::fmt::Debug for SessionReply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionReply")
            .field("next_secret", &self.next_secret)
            .field("next_secret_id", &self.next_secret_id)
            .field("boot_nonce", &"<redacted>")
            .field("hub_time", &self.hub_time)
            .finish()
    }
}

impl SessionReply {
    /// The stick checks before it replaces its secret: a garbled reply must not lock it out.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        is_valid_32_byte_base64(self.next_secret.expose())
            && is_valid_secret_id(&self.next_secret_id)
            && self.next_secret_id != ENROL_SECRET_ID
            && is_valid_32_byte_base64(&self.boot_nonce)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heartbeat::BootMode;

    const SECRET: &str = "Zm9vYmFyZm9vYmFyZm9vYmFyZm9vYmFyZm9vYmFyMDA";
    const NONCE: &str = "AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA";
    const BOOT: &str = "7f1d2c3e-0b4a-4c55-9a64-1d2e3f405162";

    fn request() -> SessionRequest {
        SessionRequest {
            stick_id: StickId::parse("03c9f556").expect("id"),
            boot_id: BOOT.into(),
            secret_id: ENROL_SECRET_ID.into(),
            fingerprint_sha256: "ab".repeat(32),
            protection: Protection {
                secure_boot: true,
                verity: true,
                signed_uki: true,
                boot_mode: BootMode::Uefi,
            },
            sent_at: "2026-12-10T07:30:00Z".parse().expect("time"),
            offline_boots: vec![],
        }
    }

    fn reply() -> SessionReply {
        SessionReply {
            next_secret: Token::new(SECRET),
            next_secret_id: "s-2".into(),
            boot_nonce: NONCE.into(),
            hub_time: "2026-12-10T07:30:01Z".parse().expect("time"),
        }
    }

    #[test]
    fn a_request_survives_a_round_trip_and_leaves_out_an_empty_list() {
        let request = request();
        let json = serde_json::to_value(&request).expect("json");
        assert!(json.get("offline_boots").is_none());
        assert_eq!(json["secret_id"], "enrol");
        assert_eq!(
            serde_json::from_value::<SessionRequest>(json).expect("valid"),
            request
        );
        assert!(request.is_valid());
        let with_boots = SessionRequest {
            offline_boots: vec!["b-1".into(), "b-2".into()],
            ..request
        };
        let json = serde_json::to_value(&with_boots).expect("json");
        assert_eq!(json["offline_boots"], serde_json::json!(["b-1", "b-2"]));
        assert!(with_boots.is_valid());
    }

    #[test]
    fn a_request_outside_its_limits_is_refused() {
        let bad = [
            SessionRequest {
                boot_id: "../x".into(),
                ..request()
            },
            SessionRequest {
                secret_id: String::new(),
                ..request()
            },
            SessionRequest {
                secret_id: "s 1".into(),
                ..request()
            },
            SessionRequest {
                secret_id: "s".repeat(MAX_SECRET_ID_LENGTH + 1),
                ..request()
            },
            SessionRequest {
                fingerprint_sha256: "AB".repeat(32),
                ..request()
            },
            SessionRequest {
                offline_boots: vec!["b".into(); 2],
                ..request()
            },
            SessionRequest {
                offline_boots: (0..=MAX_OFFLINE_BOOTS).map(|n| format!("b-{n}")).collect(),
                ..request()
            },
            SessionRequest {
                offline_boots: vec!["b/1".into()],
                ..request()
            },
        ];
        for request in bad {
            assert!(!request.is_valid(), "{request:?}");
        }
        let full = SessionRequest {
            offline_boots: (0..MAX_OFFLINE_BOOTS).map(|n| format!("b-{n}")).collect(),
            ..request()
        };
        assert!(full.is_valid());
    }

    #[test]
    fn a_reply_survives_a_round_trip_and_never_prints_its_secret() {
        let reply = reply();
        let json = serde_json::to_value(&reply).expect("json");
        assert_eq!(json["next_secret"], SECRET);
        assert_eq!(
            serde_json::from_value::<SessionReply>(json).expect("valid"),
            reply
        );
        assert!(reply.is_valid());
        assert!(!format!("{reply:?}").contains(SECRET));
    }

    #[test]
    fn a_reply_that_could_lock_the_stick_out_is_refused() {
        let bad = [
            SessionReply {
                next_secret: Token::new(""),
                ..reply()
            },
            SessionReply {
                next_secret: Token::new(&SECRET[..42]),
                ..reply()
            },
            SessionReply {
                next_secret: Token::new(format!("{}+", &SECRET[..42])),
                ..reply()
            },
            SessionReply {
                next_secret_id: ENROL_SECRET_ID.into(),
                ..reply()
            },
            SessionReply {
                next_secret_id: "s\n2".into(),
                ..reply()
            },
            SessionReply {
                boot_nonce: format!("{NONCE}="),
                ..reply()
            },
            // The same 32 bytes with a spare bit set: not the one spelling.
            SessionReply {
                boot_nonce: format!("{}B", &NONCE[..42]),
                ..reply()
            },
        ];
        for reply in bad {
            assert!(!reply.is_valid(), "{:?}", reply.next_secret_id);
        }
    }

    #[test]
    fn debug_output_hides_the_secret_and_the_boot_nonce() {
        let shown = format!("{:?}", reply());
        assert!(!shown.contains(NONCE), "{shown}");
        assert!(!shown.contains(SECRET), "{shown}");
        assert!(shown.contains("s-2"), "{shown}");
    }

    #[test]
    fn every_domain_tag_is_distinct_and_ends_with_a_line_break() {
        let tags = [
            HEARTBEAT_SIGNATURE_DOMAIN,
            EVENT_SIGNATURE_DOMAIN,
            UPLOAD_START_SIGNATURE_DOMAIN,
            SESSION_SIGNATURE_DOMAIN,
            crate::command::COMMAND_SIGNATURE_DOMAIN,
        ];
        for (at, tag) in tags.iter().enumerate() {
            assert!(tag.starts_with(b"ck-") && tag.ends_with(b"-v1\n"));
            assert!(!tags[..at].contains(tag));
        }
    }
}
