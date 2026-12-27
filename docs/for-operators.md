# For server operators

- [Settings and files](#settings-and-files)
- [A new world under an old name](#a-new-world-under-an-old-name)
- [AI agents](#ai-agents)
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
| `worlds/<world>/identity.txt` | which world these regions belong to |
| `worlds/<world>/other-worlds/` | [regions of other worlds that had this name](#a-new-world-under-an-old-name), with their backups |
| `lang/<language>.json` | texts you have changed, and languages you have added |

**In a `deny-message` of your own `%what%` is what was refused,** such as "break blocks", in the language of the player who reads it. The rest stays as you have written it, so a sentence works best that suits every language: `&cNot here: %what%!`. You can change these words in `lang/<language>.json`: their keys begin with `soulguard.refused.what.` and end in `.alone`.

`/soulguard reload` reads settings and texts again. After you have edited regions by hand, type `/rg load`.

**A damaged file of regions is never written over.** Everything regions could forbid is refused in its world until the file is repaired and loaded.

## A new world under an old name

Regions go by the name of their world. If you delete a world and make another one with the same name, it has the regions of the old one. The same holds for a world you have moved, and for a map that is copied afresh from a template: they stay protected.

Each world also has an identity, a UUID in its folder that the server makes. SoulGuard notes it, and says on the console when another world has come under a known name and keeps the regions: once for each name, not again for each copy.

**To let new worlds begin empty,** set `new-world-starts-empty = true` in `[regions]`, in `config.toml` for all worlds or in `worlds/<world>/config.toml` for one. If another world is loaded under a known name then, SoulGuard puts the regions of the old one with their backups into a folder in `worlds/<world>/other-worlds/`, named after the time and the old identity, and begins without regions. Once the old world is there again, such as from a backup, it gets its regions back by itself. Nothing is deleted. `config.toml` and `blacklist.txt` of the world stay with the name.

- **When the identity changes although it is the same world:** some ways of copying a world leave its identity out (`data/paper/metadata.dat`, in older worlds `uid.dat`). With the setting on the regions are put aside then, too, and **the world is not protected until you bring them back**. The console says so and names the command: `/rg takeback -w <world>`. After moving worlds by hand, look at the console at the first start.
- **`/rg takeback [folder] [-w <world>]`** takes the regions that were put aside last, or those in the folder you name. What the world has now is put aside in exchange, so you can go back. It works whatever the setting says, and needs the permission `soulguard.region.takeback`.
- **Switching the setting on or off** moves nothing by itself: it counts from the next other world on. What was put aside stays there until you bring it back.
- **If `identity.txt` is damaged** the regions count for the world that is there, and the console says so.
- **With [SoulWorlds](https://github.com/hthoene/SoulWorlds) nobody has to guess,** so this holds whatever the setting says: `/worlds delete` puts the regions aside with the world and `/worlds restore` brings both back, also under another name. A clone gets copies of the regions, unless it has some already. If a restored world takes the place of another one, each has its own regions; new ground for a world, and an earlier state of the same world, leave its regions as they are. The settings of a world and its blacklist stay with the name.
- **A renamed world** begins without regions: SoulGuard looks for them only under the name. Rename the folder in `worlds/` along with it.

## In a browser

**This is a draft** and can still change. With [SoulPanel](https://github.com/hthoene/SoulPanel) SoulGuard has three pages there. Without it nothing runs.

| Page | What it does |
|---|---|
| Regions | all regions of all worlds, with search by name, owner and member and filters by world, people and flags; makes, changes and removes them |
| Settings | everything in `config.toml` |
| Settings of worlds | what differs in single worlds, `worlds/<world>/config.toml`. Everything else is shown as it comes from the server |

- **Who may change regions:** whoever may do it with commands. A player needs the same permissions as for `/rg define`, `/rg flag` and the others, and has to be in the game, since the server knows their permissions only then. The console may do everything. For AI agents the plugin that lets them in decides.
- **Who may change settings:** SoulPanel decides that by how much power a setting gives. No command changes settings, so there is no permission of SoulGuard for it. Whoever may change settings can switch regions off.
- **A change of a setting counts at once,** as after `/soulguard reload`. Only `op-permissions` waits for the next start, and the page says so.
- **Files edited by hand are not written over.** What you have written into `config.toml` or the file of a world stays there, and the page shows it next to what is in force until `/soulguard reload`. A `regions.yml` that was edited is left alone, and the page says that a change is not saved.
- **Only in the file:** `api.commands-from-sandbox`, since a plugin in the sandbox could otherwise allow itself to run commands. The addresses in `host-keys` can be exchanged, but are never shown.
- **Removing a region that others have as their parent** asks first. They stay, without a parent.
- **Removing the settings of a world** keeps its file as `config.toml.removed`.
- **Not there:** `blacklist.txt`, the texts, worlds that are not loaded, regions that were put aside, and the backups.
- **To switch it off:** `denied-plugins = ["soulpanel"]` in the section `[api]` of `config.toml`.

## AI agents

A plugin that lets AI agents onto the server, such as [SoulMCP](https://github.com/hthoene/SoulMCP), finds functions of SoulGuard with which they look things up: which regions are at a place and whose they are, which flag counts there and why, whether a player may do something, and what flags mean. They change nothing. Without such a plugin nothing runs.

- **Who may:** that plugin decides which agents may ask.
- **For a player** an agent learns only what the player could: whether they themselves may do something, and regions they may look at with `/rg info`.
- **To switch it off:** `denied-plugins = ["soulmcp"]` in the section `[api]` of `config.toml`. The other functions of SoulGuard are closed to that plugin then as well.

## The WASM build

**Take the native build** unless you want the plugin in a sandbox. Both decide the same, but the WASM build

- is slower,
- needs a WebAssembly layer newer than 0.1.5, which a Soulshale newer than 0.1.0-beta.40 brings along; layer 0.1.5 does not load it,
- leaves `/locate` to the game; SoulGuard's is `/soulguard locate` there,
- is gone for at least 10 seconds after a crash. Breaking, placing, clicking and fighting stay refused until it runs again; everything else is not protected meanwhile.

Some of it works only with a grant, given with `/wasm grant soulguard <grant>`. `/wasm info soulguard` lists them, and the console names each one that something needs:

| Grant | Without it |
|---|---|
| `services.provide` | other plugins, such as SoulEdit, do not hear what is protected |
| `commands.watch` | the flags `blocked-cmds` and `allowed-cmds` and the setting `security.block-in-game-op-command` do nothing |
| `commands.run`, `commands.console` | the flags `command-on-…` and `console-command-…` run nothing |
| `server.access` | the setting `security.deop-everyone-on-join` and the action `ban` of blacklists do nothing |
| `players.kick` | the actions `kick` and `ban` of blacklists send nobody away |
| `files.read.WorldGuard` | `/soulguard import` cannot read `plugins/WorldGuard`, and says so. It only reads there. Take the grant back afterwards |

The pages of SoulPanel need none of them.

## What it costs

Handlers of events nobody needs are at rest, so without regions and with the default settings SoulGuard costs next to nothing.

On a whole server with 50,000 regions, four of them on top of each other at the machines, Soulshale's part included:

| What | Native | WASM |
|---|---:|---:|
| One hopper event | 3.5 µs | 7.1 µs |
| One piston event | 1.5 µs | 4.8 µs |
| 500 walking players, per tick | about 0.1 ms | not measured |

<sub>Processor time on a busy machine with 32 cores, so take it as rough. Walking: Soulshale 0.1.0-beta.38, 200 scripted players, reckoned up to 500. The rest: 0.1.0-beta.39. [How it was measured](architecture.md#93-targets).</sub>
