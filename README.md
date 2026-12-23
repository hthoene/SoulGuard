# SoulGuard

Region protection for [Soulshale](https://soulshale.org) servers, as a native plugin written in Rust. It is meant to replace WorldGuard with the commands, flags and settings its users know; it is not connected to WorldGuard or EngineHub.

**State:** at the beginning. Regions can be made, changed and saved. They protect against players **breaking and placing blocks, and against nothing else yet**: chests, doors, pistons, explosions and all the rest go on as without SoulGuard.

## Install

SoulGuard needs Soulshale 0.1.0-beta.37 or newer. Install **one** of the two builds and restart the server:

| File | Copy it into | Runs on |
|---|---|---|
| `soulguard.soul` (native, the fast one) | `plugins/` | the system it was built on |
| `soulguard.wasm` (WebAssembly, in a sandbox) | `plugins/wasm/` | every system |

**Take the native build if you can.** Both decide the same, but the WASM build is slower, and after a crash it protects nothing until `/wasm reload soulguard`. Some of it also works only with a grant, given with `/wasm grant soulguard <grant>`; the console names each one that is needed:

| Grant | Without it |
|---|---|
| `services.provide` | other plugins, such as SoulEdit, do not hear what is protected, and there are no placeholders |
| `commands.watch` | the flags `blocked-cmds` and `allowed-cmds` and the setting `security.block-in-game-op-command` do nothing |
| `server.access` | the setting `security.deop-everyone-on-join` does nothing |

| Command | Permission | Default | What it does |
|---|---|---|---|
| `/soulguard version` (`/worldguard`, `/wg`) | `soulguard.version` or any other of SoulGuard | operators | shows version, build and server |
| `/rg define <id> [owners…] [-g] [-n] [-b <corners>]` (`create`, `def`, `d`) | `soulguard.region.define` | operators | makes a region from the selection in SoulEdit or, with `-b x1,y1,z1,x2,y2,z2`, from two corners; `-g`: without a place, as a template |
| `/rg redefine <id> [-g] [-b <corners>]` (`update`, `move`) | `soulguard.region.redefine.<region>` | operators | gives a region another place |
| `/rg remove <id> [-f \| -u]` (`rem`, `delete`, `del`) | `soulguard.region.remove.<region>` | operators | removes a region, `-f` with its children, `-u` without them |
| `/rg addowner`, `addmember`, `removeowner`, `removemember <id> <who…> [-n] [-a]` (`ao`, `am`, `ro`, `rm`) | `soulguard.region.addowner.<region>` and so on | operators | changes who belongs to a region: names, UUIDs or `g:<permission group>`; `-n` stores the name itself, `-a` removes all |
| `/rg flag <id> <flag> [value] [-g <group>] [-e]` (`f`) | `soulguard.region.flag.<region>` | operators | sets a flag, or removes it without a value |
| `/rg flags [id] [-p <page>]` | `soulguard.region.info.<region>` | operators | lists all flags with their values |
| `/rg info [id] [-u] [-s]` (`i`) | `soulguard.region.info.<region>` | operators | shows everything about a region; `-s` selects it as well |
| `/rg list [page] [-p <player>] [-i <text>] [-s]` | `soulguard.region.list`, `soulguard.region.list.own` | operators | lists the regions of a world |
| `/rg setpriority <id> <number>` (`priority`, `pri`) | `soulguard.region.setpriority.<region>` | operators | where regions overlap, the highest number decides |
| `/rg setparent <id> [parent]` (`parent`, `par`) | `soulguard.region.setparent.<region>` | operators | takes over people and flags from another region |
| `/rg load [-w <world>] [-f]` (`/region`, `reload`) | `soulguard.region.load` | operators | reads the regions from the file again; `-f` also if changes are not saved yet |
| `/rg save [-w <world>]` (`write`) | `soulguard.region.save` | operators | writes the regions to the file now |

All `/rg` commands take `-w <world>` for another world than one's own. A permission for one region also exists as `.own.<region>` for its owners and `.member.<region>` for its members.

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
- [For other plugins](docs/for-developers.md): asking regions, placeholders, events, and which edits of plugins regions cannot stop
- [Known tricks](docs/known-tricks.md): how players got around protection, and what SoulGuard does about it

| Crate | Holds |
|---|---|
| `soulguard-core` | regions, rules, settings, files; knows no server |
| `soulguard-commands` | the commands; knows no server |
| `soulguard` | the plugin |
| `soulkit-protect`, `soulkit-protect-server` | what every plugin that protects places needs; will move to [SoulKit](https://github.com/hthoene/SoulKit) |

A new command is one file in `crates/soulguard-commands/src/<area>/`, its name in the `area!` list of that folder, and its texts in `lang/<area>/en_us.json`. Registration, permission, help and packaging follow from that.

## Licence

[Apache License 2.0](LICENSE). SoulGuard is not affiliated with Mojang, Microsoft, EngineHub or any other protection plugin.
