# SoulGuard for other plugins

What a plugin on a Soulshale server can use of SoulGuard. Everything here goes through the server, so it needs no dependency, works with the native and the WASM build of either plugin, and does nothing if SoulGuard is not there. The names are those of the Rust SDK `soulshale-plugin`.

- [What regions protect by themselves](#what-regions-protect-by-themselves)
- [Asking whether something may be](#asking-whether-something-may-be)
- [Placeholders](#placeholders)
- [Events](#events)
- [The WASM build](#the-wasm-build)

## What regions protect by themselves

SoulGuard hears what the server tells about players, beings and machines. So it matters how a plugin changes the world:

| What the plugin does | Regions |
|---|---|
| lets a player break a block (`Action::break_block` on the player) | refuse it as if the player had done it |
| makes an explosion (`WorldMut::explode`) with a being as its source | ask for whoever is behind this being, such as the player who lit the TNT |
| makes an explosion without a source | spare every block in a region strangers may not build in |
| **changes blocks directly** (setting, destroying, filling) | **do not see it and cannot stop it** |

The last row is what tree cutters, drills, vein miners, enchantments, spells and explosions of a plugin's own usually do. The server tells nobody about such a change, so no protection plugin can stop it. **A plugin that changes blocks directly for a player has to ask before each block,** as the next section shows, and leave out what is refused. If a plugin on your server does not, only its author can help.

SoulEdit asks for each block of every edit, brushes, undo and redo included.

## Asking whether something may be

```rust
use soulshale_plugin::services::{self, Action};

if services::may(Some(player), Action::Break, world, pos)? {
    // Break it.
}
```

This works from any thread. It asks whichever protection plugins there are, and without any the answer is yes. SoulGuard answers in well under a microsecond.

| Question | Answer |
|---|---|
| `Break`, `Place` | as if the player broke or placed a block there: the flags `block-break`, `block-place`, `build` and `passthrough`, members, priority |
| `Interact` | as if the player used a door or a button there: `interact` and `use`. The question does not name the block, so the answer does not cover what is in a chest (`chest-access`) |
| `Damage` | as if the player hit this being at this place: `pvp` for a player who is online, `damage-animals` for everything else, because the question does not name its kind. The place of the attacker is not part of the question; ask for it as well if `pvp` is to count there |
| `Enter` | the flag `entry`, and who may enter by permission, placeholder and number of players ([extra flags](extra-flags.md#29-who-may-enter)). A level of experience is not part of it, because the server tells it only where the player ticks; the step itself asks for it. The question does not say where the player comes from, so `exit` is not part of it |

**For many blocks at once** ask `services::may_area` with a box and `AreaAction::Edit`, also when an edit is small. It is much faster, and only there SoulGuard applies what holds for editing tools and not for hands: the setting `regions.edits-only-inside-regions` and the flag `worldedit`. `may` knows neither.

- **Without a player** (`None`) the question is about nobody known, who is a stranger in every region.
- **With the bypass** of a player (`soulguard.region.bypass.<world>`) everything is allowed, except fighting where `pvp` is deny.
- **Yes and no opinion.** In a region that permits it SoulGuard answers `Allow`, and the server asks nobody else. Where no region decides, it answers `Abstain`, and the next protection plugin is asked. SoulGuard has the priority `High`: a plugin that only ever refuses can stand above it with `Highest`.
- **In a world whose regions cannot be read** everything is refused.
- **Without any region** SoulGuard is not registered at all, so nobody has to ask, unless `regions.edits-only-inside-regions` is set.

## Placeholders

`services::resolve_placeholders` replaces them in a text, `services::placeholder("soulguard", "region", Some(player))` reads one. Each is about the player it is asked for, at the place where they are:

| Placeholder | Value |
|---|---|
| `%soulguard_region%` | the region with the highest priority here |
| `%soulguard_regions%` | all regions here, that one first, with `, ` between them |
| `%soulguard_owners%`, `%soulguard_members%` | the people of the first region: names, UUIDs where the name is not known, `g:<permission group>` |
| `%soulguard_can_build%` | `true` or `false`, the bypass included |
| `%soulguard_flag_<flag>%` | what the flag comes to for the player here, its default included: `%soulguard_flag_pvp%`, `%soulguard_flag_greeting%`. `_` and `-` are the same in its name |
| `%soulguard_edit_region%` | the first region here that the player belongs to, as a selection: `cuboid <world> x,y,z x,y,z` or `poly2d <world> min-y max-y x,z x,z …`. With `edits-only-inside-regions = "owner"` they have to own it. SoulEdit's `//wer` asks every protection plugin for `<plugin>_edit_region` |
| `%soulguard_region_count%` | how many regions of this world the player owns |
| `%soulguard_players_in_region_<region>%` | how many players are in the region with this name at this moment, in all worlds together; 0 if there is none. The same for every player |

They are empty where there is nothing to say: no region here, a player who is offline, no player at all. The text of an unknown placeholder stays as it is.

## Events

Events of a plugin have a name and some bytes. SoulGuard's bytes are UTF-8, a line `key=value` for each value. In a value `\n` stands for the end of a line and `\\` for `\`. Skip keys you do not know, since later versions can add some.

```rust
load.on_custom("soulguard:crossed")?.handle(|_, _, event| {
    let text = String::from_utf8_lossy(event.data());
    let entered = text.lines().find_map(|line| line.strip_prefix("entered="));
    // …
    Ok(())
})?;
```

| Event | When | Cancelling it |
|---|---|---|
| `soulguard:region` | regions of a world have changed | changes nothing |
| `soulguard:cross` | a player is about to come into a region or out of one, and regions permit it | keeps the player where they are, without a message |
| `soulguard:crossed` | a player has come into a region or out of one | changes nothing |
| `soulguard:pvp` | a region refuses that a player hurts another one | **permits** it |

**`soulguard:cross` and `soulguard:crossed` exist only with `regions.region-events = true`** in `plugins/soulguard/config.toml`, or in that of one world. SoulGuard cannot find out whether anybody listens, and following every player for nobody would cost time. Tell the users of your plugin to switch it on.

### `soulguard:region`

It comes a moment after the change, on the server's global thread.

| Key | Value |
|---|---|
| `change` | `made`, `changed`, `removed`, or `all` |
| `world` | id of the world, such as `minecraft:overworld` |
| `region` | name of the region |
| `shape` | `cuboid <world> x,y,z x,y,z` or `poly2d <world> min-y max-y x,z x,z …`; empty for the global region and templates |
| `priority` | a whole number |
| `parent` | name of the parent, or empty |
| `owners`, `members` | UUIDs, `n:<name>`, `g:<permission group>`, with commas between them |
| `flag.<flag>` | value of a flag, for each one that is set |
| `group.<flag>` | whom this flag is for, if that is not the default |

For `removed` the values are the last ones. With `all` there is only `world`: regions were read from the file, or more than a hundred have changed at once.

### `soulguard:cross` and `soulguard:crossed`

One event per step, whatever number of regions it leads into and out of.

| Key | Value |
|---|---|
| `player` | UUID |
| `way` | `walk`, `ride`, `teleport` or `respawn` |
| `from-world`, `from` | world and block `x,y,z` the player comes from; missing if that is not known |
| `world`, `to` | where they go |
| `left`, `entered` | names of the regions, with spaces between them, each possibly empty |

- `soulguard:cross` comes only if `entry` and `exit` permit the step; nobody hears of what regions refuse. A respawn cannot be refused, so it only has `soulguard:crossed`.
- Joining and leaving the server is no crossing. Read `%soulguard_regions%` for a player who joins.

### `soulguard:pvp`

| Key | Value |
|---|---|
| `attacker`, `victim` | UUIDs |
| `world`, `at` | the place that refuses: that of the victim or, where nobody may hit from, that of the attacker |
| `region` | the region that decides, or empty |

A hit is refused at two places, so permitting it can take two events. A world whose regions cannot be read asks nobody.

## The WASM build

SoulGuard's WASM build answers `services::may` and placeholders only with the grant `services.provide` in `plugins/wasm/permissions.toml`:

```toml
[grants]
soulguard = ["services.provide", "commands.watch"]
```

Without it SoulGuard protects as before, but nobody who asks gets its answer, SoulEdit included, and the console says so. Placeholders without a player are not answered by this build.
