# Building and changing SoulGuard

You need [Rust](https://rustup.rs) (the toolchain of `rust-toolchain.toml` installs itself), git, bash and Python 3.11 or newer.

## Build

```sh
scripts/package.sh            # dist/soulguard.soul for this system and dist/soulguard.wasm
scripts/release.sh            # dist/release/: both for all systems, licences, checksums, notes (Linux)
scripts/server.py run         # a test server with the plugin; add --wasm for the other build
```

## Check

```sh
scripts/quick-check.sh        # before every push; needs cargo-deny (cargo install --locked cargo-deny)
scripts/check.sh              # everything, with both packages
scripts/server.py test        # both builds on a real server
scripts/interface.py          # both builds with a plugin that uses the functions
```

## The crates

| Crate | Holds |
|---|---|
| `soulguard-core` | regions, rules, settings, files; knows no server |
| `soulguard-commands` | the commands; knows no server |
| `soulguard` | the plugin |
| `soulguard-api` | what other plugins use: the functions and events as types |
| `examples/rent` | a plugin that does so |

## Add something

- **A command** is one file in `crates/soulguard-commands/src/<area>/`, its name in the `area!` list of that folder, and its texts in `lang/<area>/en_us.json`. Registration, permission, help and packaging follow from that.
- **A flag** is one line in `crates/soulguard-core/src/flag/`.
- **A setting** is an entry in `crates/soulguard-core/src/settings/`.

`UPDATE_REFERENCE=1 cargo test --package=soulguard-commands reference` writes [reference.md](reference.md) again, with `--package=soulguard-api` [api.md](api.md); the check fails while one is out of date.

## Read on

- [Conventions](CONVENTIONS.md): the rules for code, texts and changes
- [Architecture](architecture.md): crates, how a decision is made, how something new is added
- [Specification](specification.md): what every command, flag and setting does
