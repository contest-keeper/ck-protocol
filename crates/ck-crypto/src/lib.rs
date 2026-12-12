//! Stick secrets and the signatures that prove a report came from a stick.

mod boot_key;
mod config_signature;

pub use boot_key::{
    BOOT_KEY_SALT, BootKey, OFFLINE_KEY_SALT, boot_key, generate_boot_nonce, offline_boot_key,
    sign_command_with_boot_key, sign_tagged, verify_command_with_boot_key, verify_tagged,
};

pub use config_signature::{
    CONFIG_SIGNATURE_FILE, ConfigSignature, ConfigSigningKey, ConfigVerifyingKey, SignatureError,
    parse_verifying_keys, verify_config,
};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ck_protocol::{Command, Refusal, SignedCommand, Token};
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

const TOKEN_BYTES: usize = 32;

/// Makes the secret for a new stick: 32 random bytes as URL-safe base64 without padding.
#[must_use]
pub fn generate_stick_token() -> Token {
    let mut bytes = [0_u8; TOKEN_BYTES];
    rand::fill(&mut bytes);
    Token::new(URL_SAFE_NO_PAD.encode(bytes))
}

/// HMAC-SHA256 of `body` with the stick's secret, as lowercase hex.
#[must_use]
pub fn sign(token: &Token, body: &[u8]) -> String {
    hex::encode(mac(token, body).finalize().into_bytes())
}

/// Checks a signature made by [`sign`]. Malformed hex is simply not valid.
#[must_use]
pub fn verify(token: &Token, body: &[u8], signature: &str) -> bool {
    let Ok(signature) = hex::decode(signature) else {
        return false;
    };
    mac(token, body).verify_slice(&signature).is_ok()
}

/// Signs a Hub command with the stick's secret: the plain signature a stick built before the tag
/// checks, and the tagged one (see [`SignedCommand::tagged_signature`]).
#[must_use]
pub fn sign_command(token: &Token, command: Command) -> SignedCommand {
    let signature = sign(token, &command.canonical_bytes());
    let tagged_signature = Some(sign(token, &command.tagged_bytes()));
    SignedCommand {
        command,
        signature,
        tagged_signature,
    }
}

/// Checks the signature of a command. The other checks (stick, expiry, replay) are in
/// `Command::check` and the agent's list of run ids; see `docs/commands.md`.
///
/// A command with a tagged signature is judged by that one only. One without it is judged by the
/// plain signature, which is what a Hub built before the tag sends; use [`verify_command_tagged`]
/// once every Hub sends the tag.
///
/// # Errors
/// [`Refusal::BadSignature`] when the signature does not match the command.
pub fn verify_command(token: &Token, signed: &SignedCommand) -> Result<(), Refusal> {
    let Some(tagged) = &signed.tagged_signature else {
        return if verify(token, &signed.command.canonical_bytes(), &signed.signature) {
            Ok(())
        } else {
            Err(Refusal::BadSignature)
        };
    };
    verify_command_tagged_with(token, signed, tagged)
}

/// Like [`verify_command`], and refuses a command that has no tagged signature, so a signature
/// made for another message cannot pass as a command.
///
/// # Errors
/// [`Refusal::BadSignature`] when the tagged signature is missing or does not match.
pub fn verify_command_tagged(token: &Token, signed: &SignedCommand) -> Result<(), Refusal> {
    match &signed.tagged_signature {
        Some(tagged) => verify_command_tagged_with(token, signed, tagged),
        None => Err(Refusal::BadSignature),
    }
}

fn verify_command_tagged_with(
    token: &Token,
    signed: &SignedCommand,
    tagged: &str,
) -> Result<(), Refusal> {
    if verify(token, &signed.command.tagged_bytes(), tagged) {
        Ok(())
    } else {
        Err(Refusal::BadSignature)
    }
}

/// SHA-256 of `bytes` as lowercase hex, for settings hashes and code fingerprints.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn mac(token: &Token, body: &[u8]) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(token.expose().as_bytes())
        .expect("HMAC accepts any key length");
    mac.update(body);
    mac
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_rfc_4231_vectors() {
        let cases = [
            (
                "\u{b}".repeat(20),
                "Hi There",
                "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
            ),
            (
                "Jefe".to_owned(),
                "what do ya want for nothing?",
                "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
            ),
        ];
        for (key, data, expected) in cases {
            assert_eq!(sign(&Token::new(key), data.as_bytes()), expected);
        }
    }

    #[test]
    fn rejects_a_changed_body_a_wrong_secret_and_bad_hex() {
        let token = Token::new("secret");
        let signature = sign(&token, b"body");
        assert!(verify(&token, b"body", &signature));
        assert!(!verify(&token, b"body2", &signature));
        assert!(!verify(&Token::new("other"), b"body", &signature));
        assert!(!verify(&token, b"body", "not hex"));
    }

    #[test]
    fn a_signed_command_checks_out_until_it_is_changed() {
        use ck_protocol::{Action, StickId};
        let token = Token::new("secret");
        let command = Command {
            id: "c-1".to_owned(),
            stick_id: StickId::parse("s1").expect("id"),
            issued_at: "2026-11-18T10:00:00Z".parse().expect("time"),
            expires_at: "2026-11-18T10:05:00Z".parse().expect("time"),
            action: Action::Shutdown,
        };
        let mut signed = sign_command(&token, command);
        assert_eq!(verify_command(&token, &signed), Ok(()));
        assert_eq!(
            verify_command(&Token::new("other"), &signed),
            Err(Refusal::BadSignature)
        );
        signed.command.action = Action::LockScreen;
        assert_eq!(verify_command(&token, &signed), Err(Refusal::BadSignature));
    }

    #[test]
    fn the_tagged_signature_is_its_own_message_and_wins_when_present() {
        use ck_protocol::{Action, StickId};
        let token = Token::new("secret");
        let command = Command {
            id: "c-1".to_owned(),
            stick_id: StickId::parse("s1").expect("id"),
            issued_at: "2026-11-18T10:00:00Z".parse().expect("time"),
            expires_at: "2026-11-18T10:05:00Z".parse().expect("time"),
            action: Action::Shutdown,
        };
        let signed = sign_command(&token, command);
        let tagged = signed.tagged_signature.clone().expect("tagged");
        assert_ne!(tagged, signed.signature);
        assert_eq!(verify_command_tagged(&token, &signed), Ok(()));

        // The plain signature of the same command is what a heartbeat-style signature looks like:
        // it must not pass where the tag is demanded, and it is not looked at when a tag is there.
        let mut plain_only = signed.clone();
        plain_only.tagged_signature = None;
        assert_eq!(verify_command(&token, &plain_only), Ok(()));
        assert_eq!(
            verify_command_tagged(&token, &plain_only),
            Err(Refusal::BadSignature)
        );
        let mut swapped = signed.clone();
        swapped.tagged_signature = Some(signed.signature.clone());
        assert_eq!(verify_command(&token, &swapped), Err(Refusal::BadSignature));
        let mut changed = signed;
        changed.command.id = "c-2".to_owned();
        assert_eq!(verify_command(&token, &changed), Err(Refusal::BadSignature));
    }

    #[test]
    fn makes_a_different_secret_every_time() {
        let first = generate_stick_token();
        assert_eq!(first.expose().len(), 43);
        assert_ne!(first, generate_stick_token());
    }
}
