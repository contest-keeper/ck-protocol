//! The per-boot key and the tagged signatures of `docs/signatures.md` (signature version 2).

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ck_protocol::{COMMAND_SIGNATURE_DOMAIN, Command, Refusal, SignedCommand, StickId, Token};
use hkdf::Hkdf;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

/// The HKDF salt of the key of a boot whose session worked.
pub const BOOT_KEY_SALT: &[u8] = b"ck-boot-key-v1";
/// The HKDF salt of the key of a boot that has no session yet.
pub const OFFLINE_KEY_SALT: &[u8] = b"ck-offline-key-v1";

const BOOT_NONCE_BYTES: usize = 32;

/// The 32-byte key that signs everything one boot sends. Its `Debug` hides the value.
#[derive(Clone)]
pub struct BootKey([u8; 32]);

/// Compares every byte, so the time taken does not reveal where two keys first differ.
impl PartialEq for BootKey {
    fn eq(&self, other: &Self) -> bool {
        let mut difference = 0_u8;
        for (x, y) in self.0.iter().zip(&other.0) {
            difference |= x ^ y;
        }
        difference == 0
    }
}

impl Eq for BootKey {}

impl BootKey {
    #[must_use]
    pub fn expose(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for BootKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BootKey(hidden)")
    }
}

/// The key of a boot whose session worked (*online-keyed*):
/// `HKDF-SHA256(ikm = secret || nonce, salt = "ck-boot-key-v1", info = stick_id "\n" boot_id)`.
///
/// `secret` is the secret this boot started with (the one its session request was signed with),
/// as the bytes of its text. `boot_nonce` is the reply's, URL-safe base64 of 32 bytes; it is
/// decoded first. `None` when it is not 32 bytes.
#[must_use]
pub fn boot_key(
    secret: &Token,
    boot_nonce: &str,
    stick_id: &StickId,
    boot_id: &str,
) -> Option<BootKey> {
    let nonce = URL_SAFE_NO_PAD.decode(boot_nonce).ok()?;
    // Without the nonce the key is the offline one: anyone with a copy of the secret has it.
    if nonce.len() != BOOT_NONCE_BYTES {
        return None;
    }
    let ikm = [secret.expose().as_bytes(), &nonce].concat();
    Some(derive(&ikm, BOOT_KEY_SALT, stick_id, boot_id))
}

/// The key of a boot that has no session yet (*offline-keyed*):
/// `HKDF-SHA256(ikm = secret, salt = "ck-offline-key-v1", info = stick_id "\n" boot_id)`.
/// Anyone holding a copy of the secret can make it, so the Hub counts what it signs as weak.
#[must_use]
pub fn offline_boot_key(secret: &Token, stick_id: &StickId, boot_id: &str) -> BootKey {
    derive(
        secret.expose().as_bytes(),
        OFFLINE_KEY_SALT,
        stick_id,
        boot_id,
    )
}

/// 32 random bytes as URL-safe base64 without padding, for `SessionReply::boot_nonce`.
#[must_use]
pub fn generate_boot_nonce() -> String {
    let mut bytes = [0_u8; BOOT_NONCE_BYTES];
    rand::fill(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn derive(ikm: &[u8], salt: &[u8], stick_id: &StickId, boot_id: &str) -> BootKey {
    let info = format!("{}\n{boot_id}", stick_id.as_str());
    let mut key = [0_u8; 32];
    Hkdf::<Sha256>::new(Some(salt), ikm)
        .expand(info.as_bytes(), &mut key)
        .expect("32 bytes is a valid HKDF-SHA256 length");
    BootKey(key)
}

/// HMAC-SHA256 of `tag` followed by `body`, with `key`, as lowercase hex. `tag` is one of the
/// `*_SIGNATURE_DOMAIN` constants, so a signature made for one kind of message never passes for
/// another.
#[must_use]
pub fn sign_tagged(tag: &[u8], key: &[u8], body: &[u8]) -> String {
    hex::encode(tagged_mac(tag, key, body).finalize().into_bytes())
}

/// Checks a signature made by [`sign_tagged`] with the same tag. Malformed hex is simply not valid.
#[must_use]
pub fn verify_tagged(tag: &[u8], key: &[u8], body: &[u8], signature: &str) -> bool {
    let Ok(signature) = hex::decode(signature) else {
        return false;
    };
    tagged_mac(tag, key, body).verify_slice(&signature).is_ok()
}

/// Signs a Hub command with a boot key: the tagged signature only. Send it only to a stick that
/// lists the `session` capability; an older stick checks the plain signature, which this leaves
/// out.
#[must_use]
pub fn sign_command_with_boot_key(key: &BootKey, command: Command) -> SignedCommand {
    let tagged = sign_tagged(
        COMMAND_SIGNATURE_DOMAIN,
        key.expose(),
        &command.canonical_bytes(),
    );
    SignedCommand {
        command,
        signature: String::new(),
        tagged_signature: Some(tagged),
    }
}

/// Checks a command signed by [`sign_command_with_boot_key`]. Refuses one without a tagged
/// signature.
///
/// # Errors
/// [`Refusal::BadSignature`] when the tagged signature is missing or does not match.
pub fn verify_command_with_boot_key(key: &BootKey, signed: &SignedCommand) -> Result<(), Refusal> {
    match &signed.tagged_signature {
        Some(tagged)
            if verify_tagged(
                COMMAND_SIGNATURE_DOMAIN,
                key.expose(),
                &signed.command.canonical_bytes(),
                tagged,
            ) =>
        {
            Ok(())
        }
        _ => Err(Refusal::BadSignature),
    }
}

fn tagged_mac(tag: &[u8], key: &[u8], body: &[u8]) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(tag);
    mac.update(body);
    mac
}

#[cfg(test)]
mod tests {
    use ck_protocol::{
        Action, EVENT_SIGNATURE_DOMAIN, HEARTBEAT_SIGNATURE_DOMAIN, SESSION_SIGNATURE_DOMAIN,
        UPLOAD_START_SIGNATURE_DOMAIN,
    };

    use super::*;

    const SECRET: &str = "Zm9vYmFyZm9vYmFyZm9vYmFyZm9vYmFyZm9vYmFyMDA";
    const NONCE: &str = "AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA";
    const BOOT: &str = "7f1d2c3e-0b4a-4c55-9a64-1d2e3f405162";

    fn stick() -> StickId {
        StickId::parse("03c9f556").expect("id")
    }

    fn online() -> BootKey {
        boot_key(&Token::new(SECRET), NONCE, &stick(), BOOT).expect("32-byte nonce")
    }

    /// Fixed vectors, computed with a separate HKDF (Python `hmac`, RFC 5869), so the Hub and the
    /// agent derive the same key.
    #[test]
    fn the_keys_match_fixed_vectors() {
        assert_eq!(
            hex::encode(online().expose()),
            "c815d813ecdb6e977eae5db21df45d5965e901e27c05fb4f2a41e29057417488"
        );
        assert_eq!(
            hex::encode(offline_boot_key(&Token::new(SECRET), &stick(), BOOT).expose()),
            "cccde31109feb602df655a0658a2d1972a6d09cc002397b9cfea2ed1fc6dca11"
        );
        assert_eq!(
            sign_tagged(
                HEARTBEAT_SIGNATURE_DOMAIN,
                online().expose(),
                br#"{"seq":1}"#
            ),
            "2c1485634a64320c863be6bacbd3cf3140f7b5cdf01cde6952faea782de1f665"
        );
    }

    #[test]
    fn each_input_changes_the_key() {
        let secret = Token::new(SECRET);
        let other_nonce = generate_boot_nonce();
        assert_eq!(other_nonce.len(), 43);
        let keys = [
            online(),
            offline_boot_key(&secret, &stick(), BOOT),
            boot_key(&secret, &other_nonce, &stick(), BOOT).expect("nonce"),
            boot_key(&Token::new("x"), NONCE, &stick(), BOOT).expect("nonce"),
            boot_key(
                &secret,
                NONCE,
                &StickId::parse("03c9f557").expect("id"),
                BOOT,
            )
            .expect("nonce"),
            boot_key(&secret, NONCE, &stick(), "other-boot").expect("nonce"),
        ];
        for (at, key) in keys.iter().enumerate() {
            assert!(!keys[..at].contains(key), "key {at} repeats an earlier one");
        }
        assert!(!format!("{:?}", online()).contains("c815"));
    }

    #[test]
    fn a_nonce_that_is_not_32_bytes_gives_no_key() {
        let secret = Token::new(SECRET);
        for bad in [
            "",
            "AQID",
            &NONCE[..42],
            &format!("{NONCE}AA"),
            "not base64!",
        ] {
            assert_eq!(boot_key(&secret, bad, &stick(), BOOT), None, "{bad:?}");
        }
    }

    #[test]
    fn a_signature_under_one_tag_fails_under_every_other() {
        let tags = [
            HEARTBEAT_SIGNATURE_DOMAIN,
            EVENT_SIGNATURE_DOMAIN,
            UPLOAD_START_SIGNATURE_DOMAIN,
            SESSION_SIGNATURE_DOMAIN,
            COMMAND_SIGNATURE_DOMAIN,
            b"",
        ];
        let key = online();
        let body = br#"{"stick_id":"03c9f556"}"#;
        for tag in tags {
            let signature = sign_tagged(tag, key.expose(), body);
            assert!(verify_tagged(tag, key.expose(), body, &signature));
            for other in tags.iter().filter(|other| **other != tag) {
                assert!(
                    !verify_tagged(other, key.expose(), body, &signature),
                    "{:?} passed as {:?}",
                    String::from_utf8_lossy(tag),
                    String::from_utf8_lossy(other)
                );
            }
            assert!(!verify_tagged(tag, key.expose(), b"{}", &signature));
            assert!(!verify_tagged(tag, b"other key", body, &signature));
            assert!(!verify_tagged(tag, key.expose(), body, "zz"));
        }
        // The empty tag is the version-1 signature with the same key.
        assert_eq!(
            sign_tagged(b"", SECRET.as_bytes(), body),
            crate::sign(&Token::new(SECRET), body)
        );
    }

    #[test]
    fn a_command_signed_with_a_boot_key_checks_out_only_with_that_key() {
        let command = Command {
            id: "c-1".into(),
            stick_id: stick(),
            issued_at: "2026-12-10T08:00:00Z".parse().expect("time"),
            expires_at: "2026-12-10T08:05:00Z".parse().expect("time"),
            action: Action::SelfTest,
        };
        let signed = sign_command_with_boot_key(&online(), command);
        assert_eq!(signed.signature, "");
        assert_eq!(verify_command_with_boot_key(&online(), &signed), Ok(()));
        let offline = offline_boot_key(&Token::new(SECRET), &stick(), BOOT);
        assert_eq!(
            verify_command_with_boot_key(&offline, &signed),
            Err(Refusal::BadSignature)
        );
        let untagged = SignedCommand {
            tagged_signature: None,
            ..signed.clone()
        };
        assert_eq!(
            verify_command_with_boot_key(&online(), &untagged),
            Err(Refusal::BadSignature)
        );
        let mut changed = signed;
        changed.command.id = "c-2".into();
        assert_eq!(
            verify_command_with_boot_key(&online(), &changed),
            Err(Refusal::BadSignature)
        );
    }
}
