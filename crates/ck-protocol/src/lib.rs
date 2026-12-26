//! The data types shared by Keeper OS, Keeper Forge and Keeper Hub.
//!
//! The admin tool writes a [`StickConfig`] as `config.json` on the stick's `CKCONFIG` partition. The
//! agent applies it at boot and sends [`Heartbeat`]s to the Hub. This crate holds only data types
//! and pure functions: no files, no network and no clock.
//!
//! Field names are `snake_case`. A value that is missing is left out when writing, never `null`, and
//! unknown fields are ignored when reading, so a newer writer does not break an older reader.

pub mod allowed_sites;
pub mod api;
pub mod branding;
pub mod capability;
pub mod command;
pub mod connectivity;
pub mod contest;
pub mod event;
pub mod fallback;
pub mod files;
pub mod heartbeat;
pub mod identity;
pub mod ids;
pub mod network;
pub mod recording;
pub mod session;
pub mod settings;
pub mod time;
pub mod validation;
pub mod wifi;

pub use self::time::{LocalDateTime, ParseLocalDateTimeError, ParseTimestampError, Timestamp};
pub use allowed_sites::{
    MAX_ALLOWED_SITE_LENGTH, MAX_ALLOWED_SITES, SiteError, allowed_sites_sha256, from_proxy_domain,
    to_proxy_domain, validate_allowed_site, validate_allowed_sites,
};
pub use api::{Api, is_valid_bookmark_url, is_valid_offline_docs_url};
pub use branding::{Bookmark, Branding, render_computer_name};
pub use command::{
    AckResult, Action, COMMAND_SIGNATURE_DOMAIN, Command, CommandAck, HeartbeatReply,
    MAX_CONTEST_WINDOW_S, MAX_PAUSE_MINUTES, MAX_PAUSE_REASON_LENGTH, MAX_RESEND_SPAN,
    MAX_VJUDGE_CONTESTS, Refusal, SignedCommand, is_valid_command_id, screenshot_file,
};
pub use connectivity::{ActiveNetwork, BluetoothDevice, Connectivity, NetworkKind};
pub use contest::{
    Contest, ContestWindow, Platform, contest_window_sha256, is_valid_vjudge_contests,
    vjudge_contests_sha256,
};
pub use event::{
    AccountActivity, AccountActivityKind, BootReport, ChainError, Check, ContestRelation, Device,
    DeviceReport, DeviceTrigger, Event, EventKind, EvidenceKind, EvidenceRef, FIRST_PREV_HASH,
    FallbackReason, FallbackReport, FallbackState, GapCause, MAX_DEVICE_TEXT_LENGTH, MAX_DEVICES,
    MAX_DEVICES_EVENT_BYTES, NetworkAlert, PauseReport, PauseState, PersonName, QueueGap,
    SelfTestReport, SelfTestTrigger, StickMessage, TeamName, devices_sha256, duplicate_event_body,
    is_valid_boot_id, verify_chain,
};
pub use fallback::{FallbackPolicy, is_public_address};
pub use files::{
    DocPackage, FileTarget, MAX_DOC_PACKAGES, MAX_DOCS_ARCHIVE_BYTES, MAX_STICK_FILE_NAME_BYTES,
    MAX_STICK_FILES, MAX_STICK_FILES_TOTAL_BYTES, StickFile, is_valid_doc_name, is_valid_sha256,
    is_valid_stick_file_name, is_valid_stored_name, stored_name,
};
pub use heartbeat::{
    Battery, BootMode, ConfigTrust, EventHead, Firewall, Heartbeat, Protection, QueueState,
    RecorderState, RecorderStatus,
};
pub use identity::IdentityRequired;
pub use ids::{InvalidStickId, StickId, Token};
pub use network::Network;
pub use recording::{Recording, RecordingMode, UploadMode};
pub use session::{
    ENROL_SECRET_ID, EVENT_SIGNATURE_DOMAIN, HEARTBEAT_SIGNATURE_DOMAIN, KEY_HEADER, KEY_OFFLINE,
    KEY_ONLINE, MAX_OFFLINE_BOOTS, SECRET_ID_HEADER, SESSION_PATH, SESSION_SIGNATURE_DOMAIN,
    SIGNATURE_VERSION_HEADER, SIGNATURE_VERSION_TAGGED, SessionReply, SessionRequest,
    UPLOAD_START_SIGNATURE_DOMAIN, is_valid_32_byte_base64, is_valid_secret_id,
};
pub use settings::{
    CONFIG_FILE, CONFIG_MOUNT_POINT, CONFIG_PARTITION_LABEL, CONFIG_PUBLIC_KEYS_PATH,
    ENROLMENT_SCHEMA, ESP_CONFIG_DIR, ESP_CONFIG_FILE, EnrolmentCode, EnrolmentConfig,
    InvalidEnrolmentCode, LEGACY_SCHEMA, SCHEMA, Settings, StickConfig,
};
pub use validation::Problem;
pub use wifi::{Wifi, WifiPassword, WifiSecurity};

pub const STICK_HEADER: &str = "X-CK-Stick";
pub const SIGNATURE_HEADER: &str = "X-CK-Signature";
pub const HEARTBEAT_PATH: &str = "/api/v1/heartbeat";
