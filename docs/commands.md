# Hub commands to a stick

**In short:** the organizer clicks a button in Keeper Hub (send a message, lock the screen, allow a site, ...)
and the stick gets it with its next heartbeat: within about 15 seconds at the default interval. The stick then
reports whether it ran the command, refused it or failed. The Hub cannot reach a stick directly, so it hands the command
over in its answer to the stick's next heartbeat. Every command is signed, is meant for one stick only and
expires within an hour.

The data types are in `ck-protocol` (`command.rs`) and the signing helpers in `ck-crypto`. The Hub sends
commands and the agent in `ck-os` runs them.

## Delivery

Sticks sit behind the venue network and the Hub cannot call them, so commands travel in the reply to
the stick's heartbeat: `HeartbeatReply { commands: [SignedCommand] }`. A reply with no commands is
`{}` or `{"commands":[]}`; an older stick ignores the field. Commands are pulled at the heartbeat
interval (15 s by default), so a command reaches the stick within that time.

The stick answers with an event of kind `command_ack` (payload: `CommandAck`), sent through the
normal event queue, so the Hub sees the outcome and stops re-sending that command.

The reply may also carry `hub_time`: the Hub's clock when it answered (RFC 3339, UTC). It is not
signed, so the stick uses it only for what it displays (the countdown) and to report its clock
difference as the heartbeat's `clock_offset_ms`. Nothing that decides what the stick does (the
contest window, a command's lifetime) is taken from it. An older stick ignores the field.

## Capabilities

An agent that cannot parse an action drops the **whole** reply it is in, so no other command in that
reply runs either. Every action added from now on is therefore behind a capability: a name the stick
lists in the heartbeat's `capabilities` (module `capability`). The Hub sends such an action only to a
stick that lists its name. Unknown names are ignored. A list of more than 32 names, or a name that is
not 1 to 32 characters of `a-z`, `0-9` and `_`, fails `Heartbeat::reports_within_limits`; the Hub
then treats the stick as having no capability.

| Name | The stick takes |
|---|---|
| `resend` | `resend` |
| `self_test` | `self_test` |
| `pause` | `pause`, `resume` |
| `countdown` | `set_contest_window`; it shows the countdown from `hub_time` and the window |
| `evidence` | `note`; it keeps the evidence log |
| `vjudge_contests` | `set_vjudge_contests`; the Windows and Mac apps only |
| `session` | no action: it rotates its secret through `/api/v1/stick/session` |
| `fallback` | no action: it can open the network fallback and reports it |
| `devices` | no action: it reports its device inventory and its SHA-256. Update the Hub before the sticks: the `boot` and `internal` fields are part of the digest, and an older Hub drops them and computes a different one |

The actions that came before (`screenshot`, `start_recording`, `set_allowed_sites`, …) keep their
own heartbeat fields (`screenshot`, `recording_control`, `allowed_sites_sha256`, `firewall`,
`identity_required`); they do not move to this list.

**Contest window.** The heartbeat's `contest_window_sha256` is `contest_window_sha256(start, end)`:
the SHA-256, 64 lowercase hex digits, of `"<start>\n<end>"`, both in UTC as `Timestamp` writes them
(`Z`, 0, 3, 6 or 9 fraction digits), no trailing newline. It is the window in force on the stick:
the one from the last `set_contest_window`, or else the settings' one. The Hub sends
`set_contest_window` while the hash differs from its own window's.

## The command

```
Command { id, stick_id, issued_at, expires_at, action }
action = message { text } | lock_screen | unlock_screen | shutdown | screenshot
       | start_recording | stop_recording | set_allowed_sites { sites }
       | replace_allowed_sites { sites } | reset_allowed_sites
       | set_identity_required { mode: none | name | team }
       | resend { boot_id, from_seq, to_seq } | self_test
       | pause { minutes, reason? } | resume
       | set_contest_window { start, end } | note { text }
       | set_vjudge_contests { ids }
SignedCommand { command, signature }
```

The last seven need a capability (see Capabilities above; `Action::capability` gives the name).

- `id`: 1 to 64 letters, digits or `-`, unique per command (the Hub uses a UUID).
- `stick_id`: the one stick it is for. A command for another stick is refused.
- `issued_at`, `expires_at`: UTC, RFC 3339. The window is at most 1 hour (`MAX_LIFETIME_S`).
- `message.text`: 1 to 500 characters, shown as a desktop notification.
- `signature`: HMAC-SHA256 of `Command::canonical_bytes()` (the compact JSON of `command`) with the
  stick's token, the same secret that signs events. Hex, lowercase.
- `tagged_signature` (optional): the same HMAC over `"ck-command-v1\n"` followed by those bytes. The
  Hub sends both; a stick that knows the tag checks it alone, an older one checks `signature`. The tag
  keeps a signature made for a command from being taken for a signature of another message that uses
  the same key (heartbeat, event, upload start), and the other way round. Until every Hub sends the
  tag a command without it is still accepted (`verify_command`); `verify_command_tagged` refuses it
  and is for the day the plain signature is dropped. A Hub that drops it leaves `signature` out of
  the JSON (it reads as empty); a stick that knows the tag parses and checks it; a stick built before the tag
  requires `signature` while reading, so it drops the whole reply (as for an unknown action). Leave `signature`
  out only after every stick has the tag. Other messages are separated only by their
  shape for now, see `docs/signatures.md`.

## What the agent checks, in order

1. The signature is valid (`ck_crypto::verify_command`).
2. `Command::check(stick_id, now)`: the command is for this stick, not expired (`now < expires_at`),
   not from the future (`issued_at <= now + 5 minutes`, for clock skew), valid for at most an hour,
   and the id and text are well formed.
3. Replay: the `id` is not in the agent's list of executed ids. The agent keeps ids until their
   `expires_at` has passed (an expired command is refused anyway), so the list stays small. It is
   kept on disk so a reboot does not forget it.

Any failure sends an ack with result `refused` and a reason (`bad_signature`, `wrong_stick`,
`expired`, `not_yet_valid`, `bad_lifetime`, `replayed`, `malformed`) and runs nothing. Running and
failing sends `failed`; success sends `ok`. The ack never contains the message text.

## Allowed sites from the Hub (`set_allowed_sites`)

```
action = set_allowed_sites { sites: [string] }
{"type":"set_allowed_sites","sites":["example.org","*.judge.example.org"]}
```

An organiser can allow extra websites for a whole contest while it runs. The list is an **overlay**:
the complete organiser list, a full replace (the same list twice changes nothing, `[]` clears it). The
stick adds it to the list from `config.json` / the image and never removes an entry of that list. The
Hub sends one command per stick.

- **Entries** (`validate_allowed_site`): a lowercase host name (`example.org`) or one leading
  wildcard (`*.example.org`: the name and everything below it; the proxy form is `.example.org`, see
  `to_proxy_domain`). Refused: IP addresses (v4, v6, numeric forms), `localhost`, a name without a
  dot, a bare top-level domain, a wildcard over a public suffix (`*.com`, `*.co.uk`, `*.github.io`;
  checked against the Public Suffix List through the `psl` crate, private hosting suffixes included), private
  names (`.local`, `.localhost`, `.internal`, `.lan`, `.home`, `.corp`, `.intranet`, `.private`,
  `.invalid`, `.test`, `.arpa`, `.onion`), upper case, whitespace, ports, paths, schemes, `@`, `xn--`
  (punycode) labels, non-ASCII, empty labels (`a..b`, trailing dot), a last label that is not letters only (this also refuses numeric and hex IP forms like `127.0.0.0x1`), labels over 63 characters or
  starting or ending with `-`.
- **Limits**: `MAX_ALLOWED_SITE_LENGTH` = 255 characters per entry (the host part at most 253),
  `MAX_ALLOWED_SITES` = 200 entries, no duplicate entries (`validate_allowed_sites`).
- `Command::check` returns `malformed` when the list does not pass, so a stick that follows the check
  order never touches the proxy with a bad list. The Hub validates before it signs.
- **Lifetime.** The command keeps the normal window (at most one hour). It only has to be accepted
  within it: the agent stores the resulting list on the stick, applies it at boot and keeps it until the
  next `set_allowed_sites`. A stick that was off during the window never sees the command; the Hub
  notices by the hash below and sends the list again in a new command.
- **Drift.** The heartbeat has `allowed_sites_sha256` (optional): the SHA-256, 64 lowercase hex digits,
  of the list the stick applied: entries sorted by byte order, joined with `\n`, no trailing newline
  (`allowed_sites_sha256()`; the empty list is the hash of the empty text,
  `e3b0c442…b855`). A stick that supports the command always sends it, so the field also says
  "send me this command". The Hub sends it only to sticks that report it and re-sends when the hash
  differs from its own.
- **Old sticks.** An agent that predates the action cannot parse it and drops the heartbeat reply it is
  in, so no other command in that reply runs either. That is why the Hub must not send it to a stick
  without `allowed_sites_sha256`.

## Replacing the whole list (`replace_allowed_sites`, `reset_allowed_sites`)

```
{"type":"replace_allowed_sites","sites":["example.org","*.judge.example.org"]}
{"type":"reset_allowed_sites"}
```

- `replace_allowed_sites` is **everything** the proxy allows, in place of the settings' / image's list
  and the `set_allowed_sites` overlay. Same entry rules and limits. `[]` blocks every site.
- The stick keeps it across boots until the next replace or `reset_allowed_sites`. A saved list it
  cannot read blocks every site; it never falls back to the longer built-in list. A command that fails
  leaves the previous list in force.
- **Capability and drift.** Heartbeat `firewall`: `allowed` (everything the proxy allows now, so the
  Hub can show a stick's real list; left out when unknown or too long) and `replaced_sha256`
  (`allowed_sites_sha256()` of the replacement in force; left out while there is none, 64 zeros while a
  saved one is not applied). Send either command only to a stick that reports `firewall`.
- **Limit.** The settings file takes some names `validate_allowed_site` refuses (a public suffix, an
  IP address, a private name). `allowed` reports them, but no replacement can carry them: whoever edits
  the list must be shown which line cannot be kept before saving, and saving drops it. Reset keeps it.
- The stick's own traffic (Hub, uploads, clock, connectivity) does not go through the proxy, so a
  replacement cannot cut the stick off from the Hub.

## Asking for lost events again (`resend`)

```
{"type":"resend","boot_id":"7f1d2c3e-0b4a-4c55-9a64-1d2e3f405162","from_seq":40,"to_seq":57}
```

Capability `resend`. The Hub sees a hole in a boot's event chain (a gap in `seq`, or an `event_head`
past the last event it holds) and asks for the events `from_seq` to `to_seq`, inclusive, of that
boot. The stick sends them again through its normal queue, with their original bytes. An event it no
longer has becomes a `queue_gap` event with cause `resend_missing` and the asked `boot_id`, so the
Hub stops asking. `Command::check` refuses (`malformed`): `from_seq` 0, `to_seq` before `from_seq`,
more than 20 000 events (`to_seq - from_seq` must be below `MAX_RESEND_SPAN`; the Hub splits a longer
hole), and a `boot_id` that is not 1 to 64 letters, digits or `-`.

## Self-test on demand (`self_test`)

```
{"type":"self_test"}
```

Capability `self_test`. The stick runs its self-test and sends a `self_test` event with trigger
`command`. The Hub sends it at most once per 5 minutes per stick.

## Approved pause (`pause`, `resume`)

```
{"type":"pause","minutes":10,"reason":"Power cut in room 2"}
{"type":"resume"}
```

Capability `pause`. `minutes` is 1 to 120 (`MAX_PAUSE_MINUTES`). `reason` is optional and shown to
the contestant: the message text rules, at most 200 characters (`MAX_PAUSE_REASON_LENGTH`). The stick
sends a `pause` event with state `started` and the command id, and `ended` when `resume` arrives
(with its id) or the time runs out (without one). `Command::check` refuses 0 minutes, more than 120
and a reason that breaks the rules.

## Contest window (`set_contest_window`)

```
{"type":"set_contest_window","start":"2026-12-10T08:00:00Z","end":"2026-12-10T13:00:00Z"}
```

Capability `countdown`. The window drives what the stick does (when the recorder starts, the
self-test before the contest, when the network fallback closes), so it comes signed, as a command,
and never from the unsigned `hub_time`. It wins over the settings' window until newer settings arrive,
and the agent keeps it across boots. The Hub sends it while the heartbeat's `contest_window_sha256`
differs from the hash of its own window. `Command::check` refuses a window that ends at or before its
start, or that is longer than 14 days (`MAX_CONTEST_WINDOW_S`).

## vJudge contests (`set_vjudge_contests`)

```
{"type":"set_vjudge_contests","ids":[871412,871500]}
```

Capability `vjudge_contests`. A full replace: on vjudge.net the app opens only the pages of these
contests and what those pages need. An empty list removes the limit. The app keeps the list across
restarts. The ids are JSON numbers in ascending order, each once, at most 20 (`MAX_VJUDGE_CONTESTS`);
`Command::check` refuses any other list.

The heartbeat's `vjudge_contests_sha256` is the SHA-256, 64 lowercase hex digits, of the ids in
decimal, joined by `\n`, no trailing newline. The app leaves it out until it has a list, and the Hub
reads that as an empty one. The Hub sends the command while the hash differs from its own list's.

## Organiser notes (`note`)

```
{"type":"note","text":"Seen with a phone at 10:42"}
```

Capability `evidence`. The stick appends the note to its evidence log and does **not** show it to the
contestant. The text follows the message rules (1 to 500 characters, no control or direction
characters besides line breaks).

## Keys

There are no per-contest keys. Commands are signed with the stick token, or, for a stick that lists the
`session` capability, with the boot key of its latest heartbeat (`ck_crypto::sign_command_with_boot_key`,
tagged signature only, checked with `verify_command_with_boot_key`; see `docs/signatures.md`).
