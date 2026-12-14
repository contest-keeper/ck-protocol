use serde::{Deserialize, Deserializer, Serialize};

use crate::api::Api;
use crate::branding::{Branding, render_computer_name};
use crate::contest::{Contest, ContestWindow};
use crate::fallback::FallbackPolicy;
use crate::files::{DocPackage, StickFile};
use crate::identity::IdentityRequired;
use crate::ids::{StickId, Token};
use crate::network::Network;
use crate::recording::Recording;
use crate::time::LocalDateTime;
use crate::wifi::Wifi;

/// The format version written today: the file lives on the `CKCONFIG` partition.
pub const SCHEMA: u32 = 2;

/// CKCONFIG format for a stick that claims its own key on first boot.
pub const ENROLMENT_SCHEMA: u32 = 3;

/// The first format, kept on the EFI partition as `ck/config.json`. Still read for one release so
/// sticks made before `CKCONFIG` keep working; the fields are the same.
pub const LEGACY_SCHEMA: u32 = 1;

/// Volume label of the small FAT partition that holds one stick's identity and settings.
pub const CONFIG_PARTITION_LABEL: &str = "CKCONFIG";

/// Where the agent mounts it, read-only.
pub const CONFIG_MOUNT_POINT: &str = "/ck-config";

/// The config file, at the root of the partition. `branding.wallpaper` names a file next to it.
pub const CONFIG_FILE: &str = "config.json";

/// Where an image lists the public keys that may sign stick settings, one per line. An image that
/// has this file refuses settings without a valid signature from one of them.
pub const CONFIG_PUBLIC_KEYS_PATH: &str = "/etc/ck/config-public-keys";

/// Where schema 1 kept the file, on the EFI partition.
pub const ESP_CONFIG_DIR: &str = "ck";

pub const ESP_CONFIG_FILE: &str = "config.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub contest: Contest,
    pub team: String,
    pub site: String,
    pub branding: Branding,
    /// Written at the top level of the file.
    #[serde(flatten)]
    pub network: Network,
    pub recording: Recording,
    pub api: Api,
    /// The venue network. The secret inside is written only to the stick's config file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wifi: Option<Wifi>,
    /// Lets the contestant add and edit networks. Off by default: the stick only joins the networks
    /// already set up on it.
    pub allow_other_wifi: bool,
    /// The agent switches Bluetooth off with `rfkill` at every boot. Off by default, so sticks made
    /// before this setting existed behave as before.
    pub block_bluetooth: bool,
    /// The agent stops USB mass-storage devices other than the stick it booted from. Off by
    /// default, and left out of the file while off, so a file made before this setting existed is
    /// written back byte for byte.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub block_usb_storage: bool,
    /// What the stick asks the contestant to type before the desktop appears. Left out while
    /// `none`, so a file made before this setting existed is written back byte for byte.
    #[serde(skip_serializing_if = "IdentityRequired::is_none")]
    pub identity_required: IdentityRequired,
    /// Password hash for the `admin` account, in the format `chpasswd -e` takes (for example
    /// `$6$salt$hash`). Only the hash is stored; the agent applies it at boot. Left out means the
    /// account keeps the image default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub admin_password_hash: Option<String>,
    /// Files for the contestant's Desktop or Documents. Their bytes are on the `CKCONFIG`
    /// partition; the agent copies each one that matches its size and checksum. Left out while
    /// empty, so a file made before this setting existed is written back byte for byte.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<StickFile>,
    /// The contest's start and end in UTC, filled by the admin tool from the Hub's contest. A
    /// `set_contest_window` command wins over it until newer settings arrive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contest_window: Option<ContestWindow>,
    /// The `age` X25519 recipient (`age1…`) that recordings, screenshots and evidence are
    /// encrypted to on the stick. Never a private key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_recipient: Option<String>,
    /// TLS pins for the Hub: base64 SHA-256 of a `SubjectPublicKeyInfo`, at most four. Empty means
    /// no pinning.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hub_pins: Vec<String>,
    /// When the stick may open the network fallback. Left out means off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback: Option<FallbackPolicy>,
    /// Shown on the login screen: what is recorded and why. At most 2 000 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub privacy_notice: Option<String>,
    /// The language the stick shows the notice and the how-to in first: a lowercase BCP 47
    /// primary tag such as `ro`, 2 or 3 letters. Left out means English.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice_language: Option<String>,
    /// The programming language the contest uses, a short lowercase code such as `cpp`. Forge picks
    /// the bookmarks and documents from it. Left out means none chosen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Days the stick keeps evidence and encrypted recordings, 30 to 365. Left out means the
    /// stick's own age rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retention_days: Option<u16>,
    /// Documentation packages, each an entry of `files` with target `docs`. At most 16.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<DocPackage>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            contest: Contest::default(),
            team: "default team".to_owned(),
            site: "default site".to_owned(),
            branding: Branding::default(),
            network: Network::default(),
            recording: Recording::default(),
            api: Api::default(),
            wifi: None,
            allow_other_wifi: false,
            block_bluetooth: false,
            block_usb_storage: false,
            identity_required: IdentityRequired::None,
            admin_password_hash: None,
            files: Vec::new(),
            contest_window: None,
            data_recipient: None,
            hub_pins: Vec::new(),
            fallback: None,
            privacy_notice: None,
            notice_language: None,
            language: None,
            retention_days: None,
            docs: Vec::new(),
        }
    }
}

/// `config.json` on the `CKCONFIG` partition: the identity of one stick (id, token) and its settings
/// (Hub address, contest, wallpaper name, Wi-Fi). Tell versions apart by `schema`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StickConfig {
    pub schema: u32,
    pub stick_id: StickId,
    pub created_at: LocalDateTime,
    /// Held only by the admin tool's registry and the stick itself.
    pub token: Token,
    /// Which machine of the contest this is, for `{n}` in the computer name. The admin tool counts
    /// them. Sticks made before numbering existed have none and count as 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_number: Option<u32>,
    #[serde(flatten)]
    pub settings: Settings,
}

impl StickConfig {
    #[must_use]
    pub fn computer_name(&self) -> String {
        render_computer_name(
            &self.settings.branding.computer_name_pattern,
            &self.settings.team,
            &self.settings.site,
            self.machine_number.unwrap_or(1),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Token")]
pub struct EnrolmentCode(Token);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("an enrolment code needs five groups of four allowed letters or digits")]
pub struct InvalidEnrolmentCode;

impl EnrolmentCode {
    /// # Errors
    ///
    /// Returns an error if the code is outside the Hub's canonical format.
    pub fn parse(text: &str) -> Result<Self, InvalidEnrolmentCode> {
        Self::try_from(Token::new(text))
    }

    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.expose()
    }
}

impl TryFrom<Token> for EnrolmentCode {
    type Error = InvalidEnrolmentCode;

    fn try_from(token: Token) -> Result<Self, Self::Error> {
        const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
        let mut groups = token.expose().split('-');
        if groups.clone().count() == 5
            && groups.all(|group| group.len() == 4 && group.bytes().all(|b| ALPHABET.contains(&b)))
        {
            Ok(Self(token))
        } else {
            Err(InvalidEnrolmentCode)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnrolmentConfig {
    #[serde(deserialize_with = "read_enrolment_schema")]
    schema: u32,
    pub stick_id: StickId,
    pub created_at: LocalDateTime,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_number: Option<u32>,
    pub enrolment_code: EnrolmentCode,
    #[serde(
        rename = "token",
        default,
        skip_serializing,
        deserialize_with = "reject_legacy_token"
    )]
    _legacy_token: (),
    #[serde(flatten)]
    pub settings: Settings,
}

impl EnrolmentConfig {
    #[must_use]
    pub fn new(
        stick_id: StickId,
        created_at: LocalDateTime,
        machine_number: Option<u32>,
        enrolment_code: EnrolmentCode,
        settings: Settings,
    ) -> Self {
        Self {
            schema: ENROLMENT_SCHEMA,
            stick_id,
            created_at,
            machine_number,
            enrolment_code,
            _legacy_token: (),
            settings,
        }
    }
}

fn read_enrolment_schema<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    let schema = u32::deserialize(deserializer)?;
    if schema == ENROLMENT_SCHEMA {
        Ok(schema)
    } else {
        Err(serde::de::Error::custom("expected the enrolment schema"))
    }
}

fn reject_legacy_token<'de, D: Deserializer<'de>>(_: D) -> Result<(), D::Error> {
    Err(serde::de::Error::custom(
        "an enrolment config cannot carry a legacy stick token",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file in the Python prototype's layout, with the secret moved to the top level.
    const SAMPLE: &str = r#"{
        "schema": 1,
        "stick_id": "03c9f556",
        "created_at": "2026-11-10T15:22:05",
        "token": "abc",
        "contest": {"name": "Example contest", "platform": "kilonova", "contest_id": ""},
        "team": "Test Team",
        "site": "Lab 1",
        "allowed_domains": [".cppreference.com", ".judge.example.org"],
        "recording": {"mode": "low", "start_delay_s": 60, "start_at": null},
        "api": {"url": "https://hub.example.org", "heartbeat_s": 15},
        "added_by_a_newer_version": true
    }"#;

    #[test]
    fn reads_and_rewrites_a_stick_file() {
        let config: StickConfig = serde_json::from_str(SAMPLE).expect("valid file");
        assert_eq!(config.stick_id.as_str(), "03c9f556");
        assert_eq!(config.settings.network.allowed_domains.len(), 2);
        assert_eq!(config.settings.api.url, "https://hub.example.org");

        let json = serde_json::to_value(&config).expect("serializes");
        assert!(json.get("allowed_domains").is_some() && json.get("network").is_none());
        assert!(!json.to_string().contains("null"));
        assert_eq!(
            serde_json::from_value::<StickConfig>(json).expect("valid file"),
            config
        );
    }

    #[test]
    fn identity_is_not_asked_unless_set_and_an_old_file_keeps_its_bytes() {
        let config: StickConfig = serde_json::from_str(SAMPLE).expect("valid file");
        assert_eq!(config.settings.identity_required, IdentityRequired::None);
        let written = serde_json::to_value(&config).expect("serializes");
        assert!(written.get("identity_required").is_none());

        let asked = SAMPLE.replace("\"team\"", "\"identity_required\": \"name\", \"team\"");
        let config: StickConfig = serde_json::from_str(&asked).expect("valid file");
        assert_eq!(config.settings.identity_required, IdentityRequired::Name);
        let json = serde_json::to_value(&config).expect("serializes");
        assert_eq!(json["identity_required"], "name");
    }

    #[test]
    fn usb_storage_is_not_blocked_unless_asked_and_an_old_file_keeps_its_bytes() {
        let config: StickConfig = serde_json::from_str(SAMPLE).expect("valid file");
        assert!(!config.settings.block_usb_storage);
        let written = serde_json::to_value(&config).expect("serializes");
        assert!(written.get("block_usb_storage").is_none());

        let blocked = SAMPLE.replace("\"team\"", "\"block_usb_storage\": true, \"team\"");
        let config: StickConfig = serde_json::from_str(&blocked).expect("valid file");
        assert!(config.settings.block_usb_storage);
        let json = serde_json::to_value(&config).expect("serializes");
        assert_eq!(json["block_usb_storage"], true);
    }

    #[test]
    fn files_are_left_out_unless_there_are_some_and_an_old_file_keeps_its_bytes() {
        let config: StickConfig = serde_json::from_str(SAMPLE).expect("valid file");
        assert_eq!(config.settings.files.len(), 0);
        let written = serde_json::to_value(&config).expect("serializes");
        assert!(written.get("files").is_none());

        let listed = SAMPLE.replace(
            "\"team\"",
            &format!(
                "\"files\": [{{\"name\": \"a.pdf\", \"target\": \"documents\", \"stored\": \"file-1\", \"size\": 3, \"sha256\": \"{}\"}}], \"team\"",
                "0".repeat(64)
            ),
        );
        let config: StickConfig = serde_json::from_str(&listed).expect("valid file");
        assert_eq!(config.settings.files.len(), 1);
        assert_eq!(config.settings.files[0].target.folder(), Some("Documents"));
        let json = serde_json::to_value(&config).expect("serializes");
        assert_eq!(json["files"][0]["target"], "documents");
    }

    #[test]
    fn other_networks_are_not_allowed_unless_asked() {
        let config: StickConfig = serde_json::from_str(SAMPLE).expect("valid file");
        assert!(
            !config.settings.allow_other_wifi,
            "an older file has no setting"
        );

        let allowed = SAMPLE.replace("\"team\"", "\"allow_other_wifi\": true, \"team\"");
        let config: StickConfig = serde_json::from_str(&allowed).expect("valid file");
        assert!(config.settings.allow_other_wifi);
        let json = serde_json::to_value(&config).expect("serializes");
        assert_eq!(json["allow_other_wifi"], true);
    }

    #[test]
    fn bluetooth_is_not_blocked_unless_asked() {
        let config: StickConfig = serde_json::from_str(SAMPLE).expect("valid file");
        assert!(
            !config.settings.block_bluetooth,
            "an older file has no setting"
        );

        let blocked = SAMPLE.replace("\"team\"", "\"block_bluetooth\": true, \"team\"");
        let config: StickConfig = serde_json::from_str(&blocked).expect("valid file");
        assert!(config.settings.block_bluetooth);
        let json = serde_json::to_value(&config).expect("serializes");
        assert_eq!(json["block_bluetooth"], true);
    }

    #[test]
    fn the_machine_number_is_optional_and_names_the_computer() {
        let mut config: StickConfig = serde_json::from_str(SAMPLE).expect("valid file");
        assert_eq!(config.machine_number, None, "an older file has no number");
        assert!(
            !serde_json::to_string(&config)
                .expect("json")
                .contains("machine_number")
        );
        assert_eq!(config.computer_name(), "test-team-1");

        config.machine_number = Some(7);
        assert_eq!(config.computer_name(), "test-team-7");
        let json = serde_json::to_string(&config).expect("json");
        assert_eq!(
            serde_json::from_str::<StickConfig>(&json).expect("valid file"),
            config
        );
    }

    #[test]
    fn a_stick_file_needs_a_valid_identity() {
        assert!(serde_json::from_str::<StickConfig>(r#"{"team":"T"}"#).is_err());
        assert!(
            serde_json::from_str::<StickConfig>(&SAMPLE.replace("03c9f556", "bad id")).is_err()
        );
    }

    #[test]
    fn enrolment_config_writes_a_code_instead_of_a_long_lived_key() {
        let legacy: StickConfig = serde_json::from_str(SAMPLE).expect("legacy config");
        let code = EnrolmentCode::parse("ABCD-EFGH-JKLM-NPQR-STUV").expect("valid code");
        let config = EnrolmentConfig::new(
            legacy.stick_id,
            legacy.created_at,
            Some(7),
            code,
            legacy.settings,
        );
        let json = serde_json::to_value(&config).expect("writes the config");
        assert_eq!(json["schema"], ENROLMENT_SCHEMA);
        assert_eq!(json["enrolment_code"], "ABCD-EFGH-JKLM-NPQR-STUV");
        assert!(json.get("token").is_none());
        assert!(serde_json::from_value::<StickConfig>(json.clone()).is_err());
        assert_eq!(
            serde_json::from_value::<EnrolmentConfig>(json.clone()).expect("reads the config"),
            config
        );
        assert!(!format!("{config:?}").contains("ABCD-EFGH"));

        let mut wrong_schema = json.clone();
        wrong_schema["schema"] = serde_json::json!(SCHEMA);
        assert!(serde_json::from_value::<EnrolmentConfig>(wrong_schema).is_err());

        let mut mixed = json;
        mixed["token"] = serde_json::Value::Null;
        assert!(serde_json::from_value::<EnrolmentConfig>(mixed).is_err());
    }

    #[test]
    fn an_enrolment_code_has_the_hubs_canonical_format() {
        for bad in [
            "",
            "ABCD-EFGH-IJKL-MNOP-QRST",
            "abcd-EFGH-JKLM-NPQR-STUV",
            "ABCDEFGHJKLMNPQRSTUV",
        ] {
            assert!(EnrolmentCode::parse(bad).is_err());
        }
    }

    #[test]
    fn a_reader_ignores_settings_it_does_not_know() {
        // What an older reader does with a file from a newer writer: the new key is dropped.
        let newer = SAMPLE.replace(
            "\"team\"",
            "\"notice_language\": \"ro\", \"from_a_newer_writer\": 1, \"team\"",
        );
        let config: StickConfig = serde_json::from_str(&newer).expect("unknown keys are ignored");
        let written = serde_json::to_value(&config).expect("serializes");
        assert!(written.get("from_a_newer_writer").is_none());
        assert_eq!(config.settings.notice_language.as_deref(), Some("ro"));
    }

    #[test]
    fn the_new_settings_are_left_out_while_unset_and_survive_a_round_trip() {
        let config: StickConfig = serde_json::from_str(SAMPLE).expect("valid file");
        let written = serde_json::to_value(&config).expect("serializes");
        for field in [
            "contest_window",
            "data_recipient",
            "hub_pins",
            "fallback",
            "privacy_notice",
            "notice_language",
            "language",
            "retention_days",
            "docs",
        ] {
            assert!(written.get(field).is_none(), "{field}");
        }
        assert_eq!(
            config.settings.fallback, None,
            "an old file has the fallback off"
        );

        let set = SAMPLE.replace(
            "\"team\"",
            r#""contest_window": {"start": "2026-12-10T08:00:00Z", "end": "2026-12-10T13:00:00Z"},
            "data_recipient": "age15feryxhrdz9m6y09mr8wrerwzgj6f8ntxvhxyrdlm5aahn0t09nl4ujy86",
            "hub_pins": ["diFrl2knkd+hZ33dSQ2LacRZxLySXKUnJeiLdM79VWI="],
            "fallback": {"enabled": true, "after_s": 120, "resolvers": ["1.1.1.1"]},
            "privacy_notice": "We record the screen.",
            "notice_language": "ro",
            "language": "cpp",
            "retention_days": 90,
            "docs": [{"name": "cppreference", "file": "cpp.tar.zst", "sha256": "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd", "size": 10}],
            "files": [{"name": "cpp.tar.zst", "target": "docs", "stored": "file-1", "size": 10, "sha256": "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd"}],
            "team""#,
        );
        let config: StickConfig = serde_json::from_str(&set).expect("valid file");
        assert_eq!(config.settings.retention_days, Some(90));
        assert_eq!(config.settings.language.as_deref(), Some("cpp"));
        assert_eq!(config.settings.notice_language.as_deref(), Some("ro"));
        assert_eq!(config.settings.docs[0].name, "cppreference");
        assert_eq!(
            config.settings.contest_window.map(|w| w.sha256()),
            Some("c8b49a2fe7017a577f68a366ec25973a81662926ae9b279d585472e30904cee4".to_owned())
        );
        let json = serde_json::to_value(&config).expect("serializes");
        assert_eq!(json["fallback"]["resolvers"][0], "1.1.1.1");
        assert_eq!(
            serde_json::from_value::<StickConfig>(json).expect("valid file"),
            config
        );
        assert_eq!(config.validate(), []);
    }
}
