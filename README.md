<p align="center">
  <img src="docs/brand/logo.svg" width="96" height="96" alt="Contest Keeper logo">
</p>

<h1 align="center">ck-protocol</h1>

<p align="center">The shared Rust code of Contest Keeper: settings, events and signing.<br>
Used by <a href="https://github.com/contest-keeper/ck-os">ck-os</a>, <a href="https://github.com/contest-keeper/ck-forge">ck-forge</a> and <a href="https://github.com/contest-keeper/ck-hub">ck-hub</a>.</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-b7410e?style=flat-square&logo=rust">
  <img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-3a3a3a?style=flat-square">
  <img alt="Status: work in progress" src="https://img.shields.io/badge/status-work%20in%20progress-d69e2e?style=flat-square">
  <a href="https://github.com/contest-keeper/ck-protocol/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/contest-keeper/ck-protocol?style=flat-square"></a>
  <img alt="Reviewed by CodeRabbit" src="https://img.shields.io/coderabbit/prs/github/contest-keeper/ck-protocol?style=flat-square&label=Reviewed%20by%20CodeRabbit&logo=coderabbit">
<a href="https://sonarcloud.io/project/overview?id=contest-keeper_ck-protocol"><img alt="Quality gate" src="https://img.shields.io/sonar/quality_gate/contest-keeper_ck-protocol?server=https%3A%2F%2Fsonarcloud.io&style=flat-square&logo=sonarcloud"></a>
</p>

<p align="center">
  <a href="#build-and-test">Build and test</a> ·
  <a href="https://github.com/contest-keeper/ck-os">ck-os</a> ·
  <a href="https://github.com/contest-keeper/ck-forge">ck-forge</a> ·
  <a href="https://github.com/contest-keeper/ck-hub">ck-hub</a> ·
  <a href="https://github.com/contest-keeper">Contest Keeper</a>
</p>

Three crates:

- `ck-protocol`: the data types. The stick's settings (`config.json`, including Wi-Fi, branding, recording and
  files for the contestant's Desktop or Documents), heartbeats, events (logins, submissions, network activity,
  messages, team names), Hub commands and the rules for sites an organizer allows. Data and pure functions only:
  no files, network or clock.
- `ck-crypto`: stick secrets, the signatures that prove a report came from a stick, signed commands and the
  signature of the settings file.
- `ck-image`: works on stick image files without Linux tools: reads the partition table (GPT), reads and writes
  files on the EFI and `CKCONFIG` partitions, and copies and verifies images.

Format notes: [`docs/ckconfig.md`](docs/ckconfig.md) (the stick's config partition) and
[`docs/commands.md`](docs/commands.md) (Hub commands to a stick).

## Build and test

```sh
cargo test --locked --workspace
```

## Links

[Contribution guide](https://github.com/contest-keeper/.github/blob/main/CONTRIBUTING.md) ·
[Conventions](https://github.com/contest-keeper/.github/tree/main/conventions) ·
[Security policy](https://github.com/contest-keeper/.github/blob/main/SECURITY.md) ·
[Apache License 2.0](LICENSE)
