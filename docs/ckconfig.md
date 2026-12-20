# The CKCONFIG partition

**In short:** every Keeper OS image is the same for every stick. What makes a stick *yours* (its identity,
the organizer's settings, the wallpaper, files for the contestant) lives on one small partition called
`CKCONFIG`. Keeper Forge writes only that partition, so it never has to change the rest of the image.

The constants are in `ck-protocol`: `CONFIG_PARTITION_LABEL`, `CONFIG_MOUNT_POINT` and `CONFIG_FILE`.

## Where it sits on the stick

`ck-os/tools/build-image` makes the partitions in this order:

| # | Size | What it is | Holds |
|---|---|---|---|
| 1 | 1 MiB | BIOS boot | GRUB, for computers that boot the old way |
| 2 | 128 MiB | EFI system partition, FAT32, label `EFI` | the boot loader only, never settings |
| 3 | 16 MiB or 576 MiB | `CKCONFIG`, FAT, GPT name and label `CKCONFIG` | the stick's settings and files |
| 4 | the rest, or fixed | `CKROOT`, Linux | the system |
| 5, 6 | optional | `CKVERITY`, `CKSTATE` | only on the protected, read-only image ([ck-os](https://github.com/contest-keeper/ck-os/blob/develop/docs/protected-image.md)) |

`CKCONFIG` is 576 MiB (FAT32) when the image carries the settings keys and an agent that can unpack
documentation archives. Otherwise it is 16 MiB (FAT16).

On the stick it is mounted **read-only** at `/ck-config`, readable by root only (`uid=0,gid=0,umask=0077`;
a FAT partition has no owners of its own).

## What is on it

- `config.json` at the top: the signed `StickConfig` document (schema 2).
- The wallpaper, a file beside it, named by `settings.branding.wallpaper`. A plain file name, at most 4 MiB.
- Files for the contestant's Desktop or Documents, listed in `settings.files`. Each entry gives the name the
  contestant sees, the folder, the size, the SHA-256 and the name it is stored under (`file-1`, `file-2`,
  ...). The list is part of the signed settings, so the agent copies a file only if its size and hash match.
  At most 20 files and 12 MiB in all.
- Documentation archives (`.tar.zst`, at most 512 MiB each): files with target `docs`. They count toward the
  20 files but not the 12 MiB. `settings.docs` (at most 16) names each one: `name` (its folder under
  `/opt/ck-docs`: lowercase letters, digits, `.`, `_`, `-`), `file` (the `name` of its `files` entry), `sha256`
  and `size`. Each `docs` file is named by exactly one package. Before unpacking, the agent refuses an archive with links, `..`, absolute paths, devices or
  setuid bits. An older agent cannot read a settings file that lists one, so Forge writes them only to an
  image that supports them.

A brand-new image has an empty `CKCONFIG`: no `config.json`. The agent then keeps the image's defaults.

## Optional settings

Each one is left out of `config.json` while it is unset, so an older file is written back byte for byte and
keeps its signature. `Settings::validate` checks a field only when it is set.

| Field | Rule |
|---|---|
| `contest_window` `{start, end}` | UTC. Ends after it starts, at most 14 days long. Times shown to people stay in `contest`. |
| `data_recipient` | An `age` X25519 recipient: `age1` and 58 Bech32 characters. Never a private key. |
| `hub_pins` | At most 4, no repeats. Each is the base64 SHA-256 of a `SubjectPublicKeyInfo` (44 characters). Empty means no pinning. |
| `fallback` `{enabled, after_s, resolvers}` | `after_s` from 60 to 600. At most 4 resolvers, public addresses only. Absent means off. |
| `privacy_notice` | 1 to 2 000 characters. Line breaks are allowed; other control or direction characters are not. |
| `notice_language` | 2 or 3 lowercase ASCII letters (`en`, `ro`): the language the stick shows the notice and how-to in first. Absent means English. |
| `language` | 2 or 3 lowercase ASCII letters: the contest's programming language (`cpp`). Absent means none. |
| `branding.bookmarks[].url` | An `http(s)://` address, or `file:///opt/ck-docs/<path>` (letters, digits, `.`, `_`, `-`, `/`; no `..`, `%`, `?`, `#`; at most 512 bytes). |
| `retention_days` | 30 to 365. Absent means the stick's own rule. Unlike `recording.retention_days`, it also covers evidence. |
| `docs` | See above. |

## How the agent reads it

`ck-config` reads `/ck-config/config.json` (schema 1 or 2), then keeps a copy and its hash under `/etc/ck/`.
Settings that very old sticks kept on the EFI partition are **not** read any more.

## How Forge writes it

The file system already exists on the image, so Forge formats nothing. After writing the image it puts
`config.json`, the wallpaper and the files into partition 3 with `ck-image`, then reads them back to check.
The stick's secret is only in that file: never in a manifest, the history or a log.

An old ICPC-based image has no `CKCONFIG`; for one of those, Forge writes the settings to the EFI partition.

## Thin images

A thin image is the start of a base image plus a manifest that names the base (`ck_writer::thin`). The start
runs to the end of `CKCONFIG`, so it holds everything Forge changes. The manifest stores its length
(`head_len`), so thin images made earlier, which end at the EFI partition, still open.

- `CKCONFIG` must follow the EFI partition directly, with nothing between them. The build checks this, and
  Forge refuses a base where it is not so.
- Forge finds `CKCONFIG` by its GPT name, then by its label.
