# What is signed with the stick's token

The stick's token (32 random bytes as base64) is the key of every HMAC-SHA256 below. The HTTP method,
path and headers are not signed; the stick id header only chooses the key.

| Message | Signed bytes | Replay rule |
|---|---|---|
| Heartbeat | the request body | `seq` must be newer within a `boot_id`; the Hub binds body `stick_id` to the header |
| Event | the request body | `seq` and `prev_hash` chain within a `boot_id` |
| Upload start | the JSON body | the file name is unique per stick |
| Upload status, chunk, complete | `ck-recording-<call>\n<id>[\n<index>\n<chunk sha256>]` | idempotent |
| Command (Hub to stick) | `"ck-command-v1\n"` + `Command::canonical_bytes()`, and the untagged bytes for old sticks | stick id, expiry of at most 1 hour, id list on the stick |

## What keeps two messages apart

Heartbeat, event and upload start have no tag. The bodies the current serializers write have different
shapes, and the Hub's endpoints parse them into types with different required fields; `command.rs` has a
test over three sample bodies, nothing more. The structs ignore unknown JSON fields, so a hand-made body
could satisfy two types at once. That is a convention, not a rule the format enforces: a future endpoint
that parses a body whose fields all have defaults (`Settings` is one) would accept the signed bytes of
any other message. The upload texts are not JSON.

Commands have a tag since this change. The decision for the rest is open and is not made here:
sign `"ck-<message>-v1\n"` + body for heartbeat, event and upload start, announced by a request header
(`X-CK-Signature-Version: 2`) so a Hub accepts both for one release. It needs the Hub and the agent
to move together, so it is not done in this crate alone.

## Known limits

- Anyone with the token signs anything as that stick. The token sits on the stick (see the review of
  2026-12-06, H3).
- `sent_at` of a heartbeat is the stick's clock and is not checked by the Hub against its own.
- `canonical_bytes` of an event or a command is the serialization of the parsed value, so a field a
  newer writer adds is not part of what an older reader hashes or verifies. Add fields to events and
  commands only together with the readers.
- A signature has no time of its own: a captured upload signature is valid for ever, but it only
  repeats what it already authorised.
