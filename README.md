# SoulGuard

Region protection for [Soulshale](https://soulshale.org) servers, as a native plugin written in Rust. It replaces WorldGuard with the commands, flags and settings its users know, and takes over existing regions. It is not connected to WorldGuard or EngineHub.

> [!WARNING]
> **SoulGuard is still very untested.** It is actively developed to give Soulshale servers a full replacement for WorldGuard. If something does not work as you expect, please [open an issue](https://github.com/hthoene/SoulGuard/issues).

- **Regions protect** against breaking and placing blocks, clicks on doors, chests and everything else, fighting, explosions, mobs, pistons, hoppers and dispensers, falling blocks, and other players' edits with SoulEdit.
- **Flags** change that for each region and say more: who comes in and out, greetings, game mode, time and weather, healing, blocked commands, chat, fire, fluids, growth and more.
- **Players can claim** regions of their own.
- **A blacklist** for each world refuses, notes or punishes the use of single blocks and items: [blacklist.txt](docs/blacklist.md).
- **Build permissions,** if switched on, for each kind of block, being and item: [which there are](docs/reference.md#build-permissions).
- **Without a region and with the default settings** nothing is forbidden, and SoulGuard costs next to nothing.

**Not there yet:** `/locate`. Some things wait for Soulshale, above all `entry` and `exit` for riders of horses and other living mounts: [known gaps](docs/stricter.md#known-gaps).

**Java plugins that need WorldGuard,** such as ProtectionStones or AreaShop, do not find it with SoulGuard. More in [changing over from WorldGuard](docs/from-worldguard.md).

## Install

This state of SoulGuard needs a build of [Soulshale's `dev` branch](https://github.com/hthoene/soulshale/tree/dev) from commit `7a8447e8f` (2026-12-24) on, until the next beta is out. **It does not start on 0.1.0-beta.38;** SoulGuard 0.1.0 does. Of the [dev builds](https://github.com/hthoene/soulshale/releases) take one that is newer than `dev-20261224-0000`.

Install **one** of the two builds and restart the server:

| File | Copy it into | Runs on |
|---|---|---|
| `soulguard.soul` (native, the fast one) | `plugins/` | Linux and macOS on x86_64 and ARM64, Windows on x86_64 |
| `soulguard.wasm` (WebAssembly, in a sandbox) | `plugins/wasm/` | the same systems |

Soulshale's builds for 32-bit systems cannot run it.

> **Take the native build.** Both decide the same, but the WASM build is slower and needs WebAssembly layer 0.1.4, **which is not released yet**; layer 0.1.3 does not load it. After a crash it is gone for at least 10 seconds: breaking, placing, clicking and fighting stay refused until it runs again, everything else is not protected meanwhile.

Some of the WASM build works only with a grant, given with `/wasm grant soulguard <grant>`. The console names each one that is needed:

| Grant | Without it |
|---|---|
| `services.provide` | other plugins, such as SoulEdit, do not hear what is protected, and there are no placeholders |
| `commands.watch` | the flags `blocked-cmds` and `allowed-cmds` and the setting `security.block-in-game-op-command` do nothing |
| `commands.run`, `commands.console` | the flags `command-on-…` and `console-command-…` run nothing |
| `server.access` | the setting `security.deop-everyone-on-join` and the action `ban` of blacklists do nothing |
| `players.kick` | the actions `kick` and `ban` of blacklists send nobody away |

## First steps

1. **Mark a box** with [SoulEdit](https://github.com/hthoene/SoulEdit): `//wand`, then a left click on one corner and a right click on the other. Without SoulEdit, give both corners with `-b` in the next step.
2. **Make a region:** `/rg define shop Anna`, or `/rg define shop Anna -b 10,60,10,40,90,40`. Anna owns it now; `/rg addmember shop Ben` lets Ben build there, too. Everybody else can only look.
3. **Feel it yourself:** regions do not hold up operators. `/rg bypass` switches that off and on for you.
4. **Allow or forbid something:** `/rg flag shop use allow` opens doors and buttons to everybody, `/rg flag shop greeting Welcome!` greets, `/rg flag shop pvp` without a value takes a flag away. `/rg flags shop` lists all of them to click on.
5. **Look:** a right click with leather on a block tells which regions are there. `/rg info shop` shows everything about one, `/rg list` all of them.
6. **Ask why:** `/soulguard why` explains for the block or being in the crosshairs what you may do and which region, flag and priority decide it; `/soulguard why Ben` does it for Ben.

Water and lava flow into regions from outside unless you change two settings, as in WorldGuard. That and more is in [stricter protection](docs/stricter.md).

## Commands, permissions, flags, settings

The [reference](docs/reference.md) lists all of them. In short: `/rg` for regions, `/soulguard` (`/worldguard`, `/wg`) for the plugin, `/god`, `/heal`, `/slay` and `/stack` for players, `/stopfire` when it burns. Only operators may use them until a permission says otherwise.

- **Settings** are in `plugins/soulguard/config.toml`, each with its default and what it does; `plugins/soulguard/worlds/<world>/config.toml` holds only what differs in one world. `/soulguard reload` reads them again.
- **Texts** are changed, and languages added, in `plugins/soulguard/lang/<language>.json`.
- **Regions** of a world are in `plugins/soulguard/worlds/<world>/regions.yml`, in the format WorldGuard's users know. Edit the file and type `/rg load`. A file that cannot be read is never written over: everything regions could forbid is refused in its world until the file is repaired and loaded. The last five versions are in `backups` beside it.

## Speed

One question among 50,000 regions takes 0.06 µs where there is no region and about 0.3 µs where up to four overlap. The regions need 16 to 28 MB of memory. Handlers of events nobody needs are at rest. How this was measured, and what single events cost on a server: [architecture, section 9.3](docs/architecture.md#93-targets).

On a whole server with 50,000 regions, four of them on top of each other at the machines, one hopper event costs 3.7 µs of processor time (WASM 6.1 µs) and one piston 1.8 µs (WASM 4.1 µs), Soulshale's part included. 500 walking players cost about 0.1 ms per tick. These were measured with Soulshale 0.1.0-beta.38 on a busy machine with 32 cores, so take them as rough.

## Build

You need [Rust](https://rustup.rs) (the toolchain of `rust-toolchain.toml` installs itself), git, bash and Python 3.11 or newer.

```sh
scripts/package.sh            # dist/soulguard.soul for this system and dist/soulguard.wasm
scripts/release.sh            # dist/release/: both for all systems, licences, checksums, notes (Linux)
scripts/server.py run         # a test server with the plugin; add --wasm for the other build
```

## Develop

```sh
scripts/quick-check.sh        # before every push; needs cargo-deny (cargo install --locked cargo-deny)
scripts/check.sh              # everything, with both packages
scripts/server.py test        # both builds on a real server
scripts/interface.py          # both builds with a plugin that uses the functions
```

- [Conventions](docs/CONVENTIONS.md): the rules for code, texts and changes
- [Architecture](docs/architecture.md): crates, how a decision is made, how something new is added
- [Specification](docs/specification.md): what every command, flag and setting does
- [For other plugins](docs/for-developers.md): asking regions, changing them, flags of their own, placeholders, events, and which edits of plugins regions cannot stop; [every function](docs/api.md)
- [Known tricks](docs/known-tricks.md): how players got around protection, and what SoulGuard does about it

| Crate | Holds |
|---|---|
| `soulguard-core` | regions, rules, settings, files; knows no server |
| `soulguard-commands` | the commands; knows no server |
| `soulguard` | the plugin |
| `soulguard-api` | what other plugins use: the functions and events as types |
| `examples/rent` | a plugin that does so |

A new command is one file in `crates/soulguard-commands/src/<area>/`, its name in the `area!` list of that folder, and its texts in `lang/<area>/en_us.json`. Registration, permission, help and packaging follow from that. A new flag is one line in `crates/soulguard-core/src/flag/`, a new setting an entry in `crates/soulguard-core/src/settings/`. `UPDATE_REFERENCE=1 cargo test --package=soulguard-commands reference` writes `docs/reference.md` again, with `--package=soulguard-api` `docs/api.md`; the check fails while one is out of date.

## Licence

[Apache License 2.0](LICENSE). SoulGuard is not affiliated with Mojang, Microsoft, EngineHub or any other protection plugin.
