# SoulGuard

Region protection for [Soulshale](https://soulshale.org) servers, as a native plugin written in Rust. It is meant to replace WorldGuard with the commands, flags and settings its users know; it is not connected to WorldGuard or EngineHub.

**State:** at the beginning. Regions protect against players **breaking and placing blocks, and against nothing else yet**: chests, doors, pistons, explosions and all the rest go on as without SoulGuard.

## Install

SoulGuard needs Soulshale 0.1.0-beta.37 or newer. Install **one** of the two builds and restart the server:

| File | Copy it into | Runs on |
|---|---|---|
| `soulguard.soul` (native, the fast one) | `plugins/` | the system it was built on |
| `soulguard.wasm` (WebAssembly, in a sandbox) | `plugins/wasm/` | every system |

| Command | Permission | Default | What it does |
|---|---|---|---|
| `/soulguard version` (`/worldguard`, `/wg`) | `soulguard.version` or any other of SoulGuard | operators | shows version, build and server |
| `/rg load [-w <world>] [-f]` (`/region`, `reload`) | `soulguard.region.load` | operators | reads the regions from the file again; `-f` also if changes are not saved yet |
| `/rg save [-w <world>]` (`write`) | `soulguard.region.save` | operators | writes the regions to the file now |

Settings are in `plugins/soulguard/config.toml`, each with its default and what it does; `plugins/soulguard/worlds/<world>/config.toml` holds only what differs in one world. To change a text or add a language, put it into `plugins/soulguard/lang/<language>.json`.

The regions of a world are in `plugins/soulguard/worlds/<world>/regions.yml`, in the format WorldGuard's users know. Edit the file and enter `/rg load`. A file that cannot be read is never written over: its world is closed until the file is repaired and loaded. The last five versions are in `backups` beside it.

## Build

You need [Rust](https://rustup.rs) (the toolchain of `rust-toolchain.toml` installs itself), git, bash and Python 3.11 or newer.

```sh
scripts/package.sh            # dist/soulguard.soul and dist/soulguard.wasm
scripts/server.py run         # a test server with the plugin; add --wasm for the other build
```

## Develop

```sh
scripts/quick-check.sh        # before every push; needs cargo-deny (cargo install --locked cargo-deny)
scripts/check.sh              # everything, with both packages
scripts/server.py test        # both builds on a real server
```

- [Conventions](docs/CONVENTIONS.md): the rules for code, texts and changes
- [Architecture](docs/architecture.md): crates, how a decision is made, how something new is added
- [Specification](docs/specification.md): what every command, flag and setting does

| Crate | Holds |
|---|---|
| `soulguard-core` | regions, rules, settings, files; knows no server |
| `soulguard-commands` | the commands; knows no server |
| `soulguard` | the plugin |
| `soulkit-protect`, `soulkit-protect-server` | what every plugin that protects places needs; will move to [SoulKit](https://github.com/hthoene/SoulKit) |

A new command is one file in `crates/soulguard-commands/src/<area>/`, its name in the `area!` list of that folder, and its texts in `lang/<area>/en_us.json`. Registration, permission, help and packaging follow from that.

## Licence

[Apache License 2.0](LICENSE). SoulGuard is not affiliated with Mojang, Microsoft, EngineHub or any other protection plugin.
