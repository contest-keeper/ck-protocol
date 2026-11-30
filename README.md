<p align="center">
  <img src="docs/brand/logo.svg" width="96" height="96" alt="Contest Keeper logo">
</p>

<h1 align="center">ck-protocol</h1>

<p align="center">The shared Rust code of Contest Keeper: settings, events and signing.<br>
Used by <a href="https://github.com/contest-keeper/ck-os">ck-os</a>, <a href="https://github.com/contest-keeper/ck-forge">ck-forge</a> and <a href="https://github.com/contest-keeper/ck-hub">ck-hub</a>.</p>

Three crates:

- `ck-protocol`: the data types. The stick's settings (`config.json`), heartbeats, events, Hub commands, and the
  Hub's API types. Data and pure functions only: no files, network or clock.
- `ck-crypto`: stick secrets, the signatures that prove a report came from a stick, signed commands and the
  signature of the settings file.
- `ck-image`: reading and writing the start of a stick image (GPT and EFI partitions).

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
