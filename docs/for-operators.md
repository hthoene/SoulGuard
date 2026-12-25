# For server operators

- [Settings and files](#settings-and-files)
- [The WASM build](#the-wasm-build)
- [What it costs](#what-it-costs)

What the original leaves open and how to close it is on a page of its own: [stricter protection](stricter.md).

## Settings and files

| File in `plugins/soulguard` | Holds |
|---|---|
| `config.toml` | the settings, each with its default and what it does |
| `worlds/<world>/config.toml` | only what differs in one world |
| `worlds/<world>/regions.yml` | the regions of a world, in the format WorldGuard's users know |
| `worlds/<world>/backups` | the last five versions of `regions.yml` |
| `lang/<language>.json` | texts you have changed, and languages you have added |

`/soulguard reload` reads settings and texts again. After you have edited regions by hand, type `/rg load`.

**A damaged file of regions is never written over.** Everything regions could forbid is refused in its world until the file is repaired and loaded.

## The WASM build

**Take the native build** unless you want the plugin in a sandbox. Both decide the same, but the WASM build

- is slower,
- needs WebAssembly layer 0.1.4, which Soulshale 0.1.0-beta.39 brings along; layer 0.1.3 does not load it,
- is gone for at least 10 seconds after a crash. Breaking, placing, clicking and fighting stay refused until it runs again; everything else is not protected meanwhile.

Some of it works only with a grant, given with `/wasm grant soulguard <grant>`. The console names each one that is needed:

| Grant | Without it |
|---|---|
| `services.provide` | other plugins, such as SoulEdit, do not hear what is protected, and there are no placeholders |
| `commands.watch` | the flags `blocked-cmds` and `allowed-cmds` and the setting `security.block-in-game-op-command` do nothing |
| `commands.run`, `commands.console` | the flags `command-on-…` and `console-command-…` run nothing |
| `server.access` | the setting `security.deop-everyone-on-join` and the action `ban` of blacklists do nothing |
| `players.kick` | the actions `kick` and `ban` of blacklists send nobody away |

## What it costs

Handlers of events nobody needs are at rest, so without regions and with the default settings SoulGuard costs next to nothing.

On a whole server with 50,000 regions, four of them on top of each other at the machines, Soulshale's part included:

| What | Native | WASM |
|---|---:|---:|
| One hopper event | 3.5 µs | 7.1 µs |
| One piston event | 1.5 µs | 4.8 µs |
| 500 walking players, per tick | about 0.1 ms | not measured |

<sub>Processor time on a busy machine with 32 cores, so take it as rough. Walking: Soulshale 0.1.0-beta.38, 200 scripted players, reckoned up to 500. The rest: 0.1.0-beta.39. [How it was measured](architecture.md#93-targets).</sub>
