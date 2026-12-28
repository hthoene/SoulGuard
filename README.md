<p align="center">
  <img src="docs/assets/logo.svg" width="112" alt="SoulGuard logo">
</p>

<h1 align="center">SoulGuard</h1>

<p align="center">
  <b>Region protection for Soulshale servers.</b><br>
  The regions, flags and commands server owners know, in a native plugin written in Rust. Takes over existing regions.
</p>

<p align="center">
  <a href="https://github.com/hthoene/SoulGuard/releases"><img src="https://img.shields.io/github/v/release/hthoene/SoulGuard?sort=semver&label=release&color=e2ac3f" alt="Latest release"></a>
  <a href="https://github.com/hthoene/soulshale/releases"><img src="https://img.shields.io/badge/Soulshale-newer%20than%200.1.0--beta.41-e2ac3f" alt="Needs a Soulshale newer than 0.1.0-beta.41"></a>
  <img src="https://img.shields.io/badge/Minecraft-26.4.1-62b47a" alt="Minecraft 26.4.1">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License: Apache 2.0"></a>
</p>

<p align="center">
  <a href="https://soulshale.org"><img src="https://img.shields.io/badge/website-soulshale.org-e2ac3f" alt="Website of Soulshale"></a>
  <a href="docs/reference.md"><img src="https://img.shields.io/badge/docs-in%20this%20repository-e2ac3f" alt="Documentation"></a>
  <a href="https://discord.soulshale.org"><img src="https://img.shields.io/badge/Discord-join-5865f2?logo=discord&logoColor=white" alt="Discord"></a>
</p>

<p align="center">
  <a href="#what-it-does">What it does</a> ·
  <a href="#install">Install</a> ·
  <a href="#first-steps">First steps</a> ·
  <a href="#speed">Speed</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="#help">Help</a>
</p>

> [!WARNING]
> **SoulGuard is still very untested.** It is actively developed to give Soulshale servers a full replacement for WorldGuard. If something does not work as you expect, please [open an issue](https://github.com/hthoene/SoulGuard/issues).

> **Built with AI.** SoulGuard is developed with AI. A person decides what is built and what is released, and every change has to pass the automatic checks first.

## What it does

You mark a place and say who may build there; everybody else can only look. SoulGuard replaces WorldGuard, but is not connected to it or to EngineHub. After `/rg define shop Anna`, this is what others read when they break a block in the shop:

```text
SoulGuard » You are not allowed to break blocks here.
```

- **Regions protect** against breaking and placing blocks, clicks on doors, chests and everything else, fighting, explosions, mobs, pistons, hoppers and dispensers, falling blocks, and other players' edits with SoulEdit.
- **Flags** change that for each region and say more: who comes in and out, greetings, game mode, time and weather, healing, blocked commands, chat, fire, fluids, growth and more.
- **`/soulguard why`** explains what you may do with a block, and which region and flag decide it.
- **Players can claim** regions of their own.
- **A blacklist** for each world refuses, notes or punishes the use of single blocks and items: [blacklist.txt](docs/blacklist.md).
- **Build permissions,** if switched on, for each kind of block, being and item: [which there are](docs/reference.md#build-permissions).

Without a region and with the default settings nothing is forbidden, and SoulGuard costs next to nothing.

### Good to know

| What | How it is |
|---|---|
| **Water and lava** | flow into regions from outside unless you change two settings, as in WorldGuard: [stricter protection](docs/stricter.md#water-and-lava-from-outside) |
| **Not there yet** | some flags of the add-on Extra Flags, and a few smaller things that wait for Soulshale: [the whole list](docs/from-worldguard.md#not-there-yet) |
| **Java plugins that need WorldGuard** | such as ProtectionStones or AreaShop, do not find it with SoulGuard: [changing over](docs/from-worldguard.md) |

## Install

1. Check that the server is a [Soulshale](https://github.com/hthoene/soulshale/releases) newer than 0.1.0-beta.41. On 0.1.0-beta.41 SoulGuard 0.5.0 starts, on 0.1.0-beta.40 0.4.0, on 0.1.0-beta.39 only 0.2.0 and 0.3.0.
2. Download **one** of the two files from the [releases](https://github.com/hthoene/SoulGuard/releases), copy it into its folder and restart the server.

| File | Folder | Good to know |
|---|---|---|
| `soulguard.soul` | `plugins/` | **Take this one.** Native, the fast one |
| `soulguard.wasm` | `plugins/wasm/` | WebAssembly, in a sandbox. Slower, protects less for at least 10 seconds after a crash, and needs [grants](docs/for-operators.md#the-wasm-build) |

Both run on Linux and macOS (x86_64 and ARM64) and on Windows (x86_64), not on Soulshale's builds for 32-bit systems.

## First steps

1. **Mark a box** with [SoulEdit](https://github.com/hthoene/SoulEdit): `//wand`, then a left click on one corner and a right click on the other. Without SoulEdit, give both corners with `-b` in the next step.
2. **Make a region:** `/rg define shop Anna`, or `/rg define shop Anna -b 10,60,10,40,90,40`. Anna owns it now; `/rg addmember shop Ben` lets Ben build there, too. Everybody else can only look.
3. **Feel it yourself:** regions do not hold up operators. `/rg bypass` switches that off and on for you.
4. **Allow or forbid something:** `/rg flag shop use allow` opens doors and buttons to everybody, `/rg flag shop greeting Welcome!` greets, `/rg flag shop pvp` without a value takes a flag away. `/rg flags shop` lists all of them to click on.
5. **Look:** a right click with leather on a block tells which regions are there. `/rg info shop` shows everything about one, `/rg list` all of them.
6. **Ask why:** `/soulguard why` explains for the block or being in the crosshairs what you may do and which region, flag and priority decide it; `/soulguard why Ben` does it for Ben.

Besides `/rg` for regions there are `/soulguard` for the plugin, `/god`, `/heal`, `/slay` and `/stack` for players, and `/stopfire` when it burns. Only operators may use them until a permission says otherwise.

**Settings** are in `plugins/soulguard/config.toml`, each with its default and what it does; `/soulguard reload` reads them again. [Single worlds, texts, languages and the files of the regions](docs/for-operators.md#settings-and-files).

## Speed

| With 50,000 regions | Measured |
|---|---:|
| One question where there is no region | **0.06 µs** |
| One question where up to four regions overlap | about 0.3 µs |
| Memory for the regions | 16 to 28 MB |

<sub>Benchmarks of the core on a machine with 32 cores. [What events cost on a whole server](docs/for-operators.md#what-it-costs) and [how it was measured](docs/architecture.md#93-targets).</sub>

## Documentation

| Page | What is in it |
|---|---|
| [Reference](docs/reference.md) | All commands, permissions, flags and settings |
| [Changing over from WorldGuard](docs/from-worldguard.md) | Step by step, permissions, settings, what is different and what is missing |
| [For server operators](docs/for-operators.md) | Settings and files, damaged files, the WASM build, what it costs |
| [Stricter protection](docs/stricter.md) | Gaps the original leaves open and how to close them, and what is still open here |
| [Blacklist](docs/blacklist.md) | Refusing, noting and punishing the use of single blocks and items |
| [Known tricks](docs/known-tricks.md) | How players got around protection, and what SoulGuard does about it |
| [For other plugins](docs/for-developers.md) | Asking regions, changing them, flags of their own, placeholders, events; [every function](docs/api.md) |
| [Changelog](CHANGELOG.md) | What each version has brought |

These pages describe `main`.

## More for your server

| | Plugin | What it brings |
|---|---|---|
| <img src="https://raw.githubusercontent.com/hthoene/SoulEdit/main/docs/assets/logo.svg" width="32" alt=""> | [SoulEdit](https://github.com/hthoene/SoulEdit) | World editing: selections, brushes, schematics and undo |
| <img src="https://raw.githubusercontent.com/hthoene/SoulPlots/main/docs/assets/logo.svg" width="32" alt=""> | [SoulPlots](https://github.com/hthoene/SoulPlots) | Plots: worlds in which every player gets a place of their own |
| <img src="https://raw.githubusercontent.com/hthoene/SoulWorlds/main/docs/assets/logo.svg" width="32" alt=""> | [SoulWorlds](https://github.com/hthoene/SoulWorlds) | Many worlds on one server, with portals and separate inventories |
| <img src="https://raw.githubusercontent.com/hthoene/SoulMCP/main/docs/assets/logo.svg" width="32" alt=""> | [SoulMCP](https://github.com/hthoene/SoulMCP) | AI agents such as Claude Code and Codex look after your server, on your terms |
| <img src="https://raw.githubusercontent.com/hthoene/SoulPanel/main/docs/assets/logo.svg" width="32" alt=""> | [SoulPanel](https://github.com/hthoene/SoulPanel) | Set up your plugins in the browser: type a command, open the link |

All of them work alone and know each other. More plugins: [soulshale.org/plugins](https://soulshale.org/plugins).

## Help

- [Report a problem](https://github.com/hthoene/SoulGuard/issues) or tell us what is missing
- [Discord](https://discord.soulshale.org): questions and news about Soulshale and its plugins

## For developers

[Building and changing SoulGuard](docs/building.md) has the commands, the crates, and how a command, a flag or a setting is added. The [specification](docs/specification.md) says what every command, flag and setting does, the [architecture](docs/architecture.md) how a decision is made, and the [conventions](docs/CONVENTIONS.md) hold the rules for code, texts and changes.

Shared building blocks for plugins are in [SoulKit](https://github.com/hthoene/SoulKit).

## Licence

[Apache License 2.0](LICENSE). SoulGuard is not affiliated with Mojang, Microsoft, EngineHub or any other protection plugin.
