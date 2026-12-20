# What is signed with the stick's secret

**In short:** each stick shares a secret with the Hub. Everything the stick sends (heartbeats, events,
uploads) and every command the Hub sends back carries a signature made with that secret, so neither side
accepts a message someone else made up. With version 2 signatures (and tagged commands), each kind of message
is signed under its own tag, so a signature for one kind cannot be reused for another; older sticks still send
untagged version 1 signatures. Sticks that support it swap their secret at each boot where they reach the Hub
(a boot that starts offline uses a key made from its current secret), which lets the Hub notice a copied stick.

Every signature below is HMAC-SHA256, as lowercase hex. The key is the stick's token (32 random
bytes as URL-safe base64; the bytes of that text are the key), or, for a stick that rotates its
secret, the boot key of the boot that sends (see "Sessions and boot keys"). The HTTP method, path and
headers are not signed; the stick id header only chooses the key.

| Message | Signed bytes (version 2) | Version 1 | Replay rule |
|---|---|---|---|
| Heartbeat | `"ck-heartbeat-v1\n"` + the request body | the body | `seq` must be newer within a `boot_id`; the Hub binds body `stick_id` to the header |
| Event | `"ck-event-v1\n"` + the request body | the body | `seq` and `prev_hash` chain within a `boot_id` |
| Upload start | `"ck-upload-start-v1\n"` + the JSON body | the body | the file name is unique per stick |
| Upload status, chunk, complete | `ck-recording-<call>\n<id>[\n<index>\n<chunk sha256>]` | the same | idempotent |
| Session request | `"ck-session-v1\n"` + the JSON body | none: always tagged | one rotation per secret, see below |
| Command (Hub to stick) | `"ck-command-v1\n"` + `Command::canonical_bytes()` | the untagged bytes, for old sticks | stick id, expiry of at most 1 hour, id list on the stick |

The tags are constants in `ck-protocol` (`*_SIGNATURE_DOMAIN`); `ck_crypto::sign_tagged` and
`verify_tagged` sign and check `tag + body`. A signature made under one tag fails under every other
(tested), so the bytes of one kind of message cannot be passed off as another.

## Signature versions

A request signed behind its tag carries `X-CK-Signature-Version: 2`. Without the header the body is
signed as it is (version 1), which is what every stick built before this change sends. The Hub
accepts both for one release and then version 2 only; a stick moves to version 2 with the release
that adds the header. The upload texts already start with their own `ck-recording-<call>` text, so
they are the same in both versions. Commands carry both signatures until every stick checks the tag
(`docs/commands.md`).

Before version 2, heartbeat, event and upload start were kept apart only by the shape of their
bodies: the structs ignore unknown JSON fields, so a hand-made body could satisfy two types at once.

## Sessions and boot keys

A stick that lists the `session` capability rotates its secret at every boot it can reach the Hub:
`POST /api/v1/stick/session` (`SESSION_PATH`) with a `SessionRequest`, signed with the secret it
holds now under `ck-session-v1` and carrying `X-CK-Secret-Id` (see below). The reply
(`SessionReply`) gives `next_secret` with its `next_secret_id`, which replaces the current secret
(written atomically before it is used), a `boot_nonce` and `hub_time`. The first secret's id is
`enrol`. Both types have `is_valid()`; the stick checks the reply before it replaces anything.

**Keys.** Everything a boot sends after that (heartbeats, events, upload messages, command acks) is
signed with its boot key, and the Hub signs that boot's commands with it too
(`ck_crypto::sign_command_with_boot_key`, tagged signature only):

- *online-keyed*, after the session worked: `ck_crypto::boot_key(secret, boot_nonce, stick_id,
  boot_id)` = HKDF-SHA256 with `ikm` = the secret's text bytes followed by the 32 decoded nonce
  bytes, `salt` = `ck-boot-key-v1`, `info` = `<stick_id>\n<boot_id>`, 32 bytes.
- *offline-keyed*, before any session of this boot: `ck_crypto::offline_boot_key(secret, stick_id,
  boot_id)`, the same with `ikm` = the secret alone and `salt` = `ck-offline-key-v1`. Anyone with a
  copy of the secret can make it, so the Hub counts what it signs as weak and never lets it clear a
  judge submission on its own. A boot that started offline switches to the online key for its later
  messages once its session works.

`secret` is the secret the boot **started with**, the one its session request was signed with, not
the `next_secret` it received; after the rotation it is kept only in RAM. The nonce is never written
to disk. `boot_id` is the kernel's, which any program on the stick can read, so the nonce is what
makes the online key secret.

**Headers.** Each request of such a boot carries `X-CK-Secret-Id` (the id of its starting secret)
and `X-CK-Key: online|offline`; the Hub tries only the key named. The secret id header is not signed:
the Hub looks the secret up by it and then checks the binding below, never the header alone.

**Binding (Hub).** Each `boot_id` is bound to exactly one `secret_id`, the first one the Hub sees for
it. A rotated secret still verifies only the boots already bound to it and the boots listed in
`offline_boots` of the session request that rotated it (at most 32). Any other boot signed under a
rotated secret is a clone. Refusals: `409` when `secret_id` was already rotated and the request is not a
repeat (the body says nothing more), `401` for a bad signature, `429` for the rate limit. The Hub keeps every
`(secret_id, secret)` of a stick until the retention period ends, so data signed offline under an
older secret still verifies.

**Lost reply.** The Hub commits a rotation before the stick stores the reply. It keeps the reply of
the last rotation of each secret, so a byte-identical repeat of the session request (same
`boot_id` and signature) gets the same reply instead of `409`: the stick retries within its boot
until it has written `next_secret`. If the stick crashes between receiving the reply and writing
the secret, it still holds the old secret, and its next boot (new `boot_id`) is refused with `409`
for good; the Hub has no other way to hand the secret out, because that would let a clone take it.
The stick then reports it needs re-enrolment, and the owner enrols it again, which issues a new
first secret (`enrol`). Until then the stick keeps no session and signs nothing new under a boot key.

**Compatibility.** A stick without `session` keeps signing with its token, exactly as before; the Hub
accepts both, per stick. The token in `config.json` is signed with the settings, so the agent never
overwrites it: after the first session the Hub marks that token rotated and treats any later use as a
clone. New sticks are written with the enrolment schema, which has no token in the file.

## Known limits

- Anyone with the token, or with a copy of a stick's current secret, signs anything as that stick
  until the next rotation; the binding above lets the Hub tell a copy from the stick, it does not
  prevent the copy.
- `sent_at` of a heartbeat is the stick's clock and is not checked by the Hub against its own.
- `canonical_bytes` of an event or a command is the serialization of the parsed value, so a field a
  newer writer adds is not part of what an older reader hashes or verifies. Add fields to events and
  commands only together with the readers.
- A signature has no time of its own: a captured upload signature is valid for ever, but it only
  repeats what it already authorised.
