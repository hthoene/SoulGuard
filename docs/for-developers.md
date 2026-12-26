# SoulGuard for other plugins

What a plugin on a Soulshale server can use of SoulGuard. Everything here goes through the server, so it works with the native and the WASM build of either plugin and does nothing if SoulGuard is not there. No dependency is needed; for the functions there is a small crate that saves work in Rust. The names are those of the Rust SDK `soulshale-plugin`.

- [What regions protect by themselves](#what-regions-protect-by-themselves)
- [Asking whether something may be](#asking-whether-something-may-be)
- [Regions and flags: the functions](#regions-and-flags-the-functions)
- [Flags of your own](#flags-of-your-own)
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

**Name what it is about,** or nobody can tell a chest from a door, or a monster from a cow:

```rust
use soulshale_plugin::services::Subject;

let chest = Subject::new().state(state);
services::may_subject(Some(player), Action::Interact, chest, world, pos)?;
let cow = Subject::new().entity_type(Key::of("cow")?);
services::may_subject(Some(player), Action::Damage(uuid), cow, world, pos)?;
```

SoulGuard believes what is named and does not read the world for it. So it does not know whether an animal is tame or has a saddle on: it counts as wild, and as one to ride.

This works from any thread. It asks whichever protection plugins there are, and without any the answer is yes. With 50,000 regions, four of them at the block, SoulGuard's answer takes about 5,000 instructions, about a microsecond, whatever is named (`scripts/server.py costs questions chests beds cows`).

| Question | Answer |
|---|---|
| `Break`, `Place` | as if the player broke or placed a block there: the flags `block-break`, `block-place`, `build` and `passthrough`, members, priority. With the block named also `allow-block-place`, `deny-block-place` and the like, and `strict.double-chests` |
| `Interact` | with a block named, as if the player used it with an empty hand: `chest-access` for a chest, `use` for a door or a lever, `sleep` for a bed; of doors and beds both halves count. With a being named, as if the player used that: `ride` for a horse or a boat, building for a frame or a minecart with a chest. Without either as for a door |
| `Damage` | as if the player hit this being at this place: `pvp` for a player who is online; with the kind named `damage-animals` for animals and villagers, nothing for monsters, `vehicle-destroy` for boats and minecarts, building for frames, paintings and armour stands. Everything else counts as an animal. The place of the attacker is not part of the question; ask for it as well if `pvp` is to count there |
| `Enter` | the flag `entry`, and who may enter by permission, placeholder and number of players ([extra flags](extra-flags.md#29-who-may-enter)). A level of experience is not part of it, because the server tells it only where the player ticks; the step itself asks for it. The question does not say where the player comes from, so `exit` is not part of it |

**For many blocks at once** ask `services::may_area` with a box and `AreaAction::Edit`, also when an edit is small. It is much faster, and only there SoulGuard applies what holds for editing tools and not for hands: the setting `regions.edits-only-inside-regions` and the flag `worldedit`. `may` knows neither.

- **Without a player** (`None`) the question is about nobody known, who is a stranger in every region.
- **With the bypass** of a player (`soulguard.region.bypass.<world>`) everything is allowed, except fighting where `pvp` is deny.
- **Yes and no opinion.** In a region that permits it SoulGuard answers `Allow`, and the server asks nobody else. Where no region decides, it answers `Abstain`, and the next protection plugin is asked. SoulGuard has the priority `High`: a plugin that only ever refuses can stand above it with `Highest`.
- **In a world whose regions cannot be read** everything is refused.
- **Without any region** SoulGuard is not registered at all, so nobody has to ask, unless `regions.edits-only-inside-regions` is set.

## Regions and flags: the functions

SoulGuard offers the interface `soulguard` with eight functions. [Its reference](api.md) lists every field.

| Function | For | Consent of the operator, for a WASM plugin |
|---|---|---|
| `regions.at` | which regions are at a block, or at each of up to 1,000 | not needed |
| `flags.at` | what flags come to there, for a player or a stranger, defaults included | not needed |
| `flags.test` | whether flags let somebody do something there: a player, a stranger, a member, an owner, or a block that acts | not needed |
| `player.bypass` | whether regions hold a player up | needed |
| `region.get`, `regions.list` | regions with everything they have; all of a world, those of a player, those in an area | needed |
| `regions.change` | make, change and remove regions, up to 1,000 changes that all count or none | needed |
| `regions.saved` | whether changes are on the disk | needed |

**In Rust** take the crate `soulguard-api`, which has them as types:

```toml
soulguard-api = { git = "https://github.com/hthoene/SoulGuard" }
```

```rust
use soulguard_api::{Change, change, flag_at};

// The room belongs to somebody: one call, whatever else happens to the region meanwhile.
let room = Change::set("room-12").add_member(player).flag("chest-access", "allow");
change(ctx, "minecraft:overworld", vec![room])?;

let fights = flag_at(ctx, "pvp", "minecraft:overworld", at, Some(player))?;
```

`examples/rent` in this repository is a whole plugin that lets the rooms of a hotel. **In Java** use the library [Open Bukkit Plugin APIs](https://central.sonatype.com/artifact/org.openbukkit/openbukkit-plugin-apis), with the fields of the reference. `examples/rent/java` is a whole plugin.

```java
PluginApi soulGuard = PluginApis.of(this).find("soulguard", 1, 1);

// May members open chests here?
boolean may = soulGuard.call("flags.test", new Data()
        .with("flags", List.of("chest-access"))
        .with("world", "minecraft:overworld")
        .with("at", List.of(x, y, z))
        .with("standing", "member")).bool("allowed");
```

**In another language** call the functions as [Soulshale's guide](https://github.com/hthoene/soulshale/blob/dev/docs/plugins.md) says.

- **Whether a player may build, use, hit or enter** is no question for `flags.at`: `services::may` above knows members, bypass, blacklist and build permissions as well, and asks the other protection plugins too.
- **`flags.at` or `flags.test`?** The first gives the value of a flag. The second decides with one or several flags, as SoulGuard does for its own protection: one that denies refuses, otherwise one that allows permits, and where none says anything counts whether they may build there, or what `otherwise` says. The flag `build` in the list stands for the right to build. Bypass, blacklist and the settings of SoulGuard are not part of it.
- **Ask when it matters, not in each tick.** `flags.at` takes about 3 µs between native plugins and 4 to 7 µs with a WASM build. Whoever wants to know for each step listens to `soulguard:crossed` and keeps the answer. Many places go into one call with `places`.
- **Change only what you mean.** `set` with `add-members` leaves everything else as it is, also what an admin has changed a moment ago. Reading a region and writing all of it back does not.
- **If somebody decides by what they see,** such as an admin in a menu, say what they have seen: read with `versions`, and change with `expects`. If somebody else was faster, the call is refused with `conflict`, which names the value there is now and who has changed it. [The reference](api.md#changing-only-what-you-have-seen) has the steps.
- **The rules are those of the commands,** except for those about the player who types: how many regions somebody may own, how large a claim may be and `location-flags-only-inside-regions` are up to your plugin.
- **Saving happens by itself** some seconds later, once for many changes. If nothing is different after a call, nothing is saved and no event comes. Whoever has to know it listens to `soulguard:saved` and asks `regions.saved`.

```rust
use soulguard_api::{CHANGE, Change, Changes, GET, SOULGUARD, Which};

let inn = SOULGUARD.call(ctx, &GET, Which::of(world, "inn").with_versions())?;
// … somebody looks at it and decides …
let change = Change::set("inn").flag("pvp", "deny").expect("flags.pvp", inn.version("flags.pvp"));
match SOULGUARD.call(ctx, &CHANGE, Changes::of(world, vec![change]).with_versions()) {
    // `regions` has the new versions, for the next change and for `regions.saved`.
    Ok(changed) => keep(changed.regions),
    Err(fault) => {
        for conflict in fault.refused().map(|no| no.conflicts()).unwrap_or_default() {
            tell(conflict.field, conflict.value, conflict.by);
        }
    }
}
```

**When a call has no answer**

| What comes | Why | What to do |
|---|---|---|
| a refusal: the fields `refused`, `text` and more | the matter does not allow it; [the words](api.md) | nothing has changed; tell whoever asked |
| `NotFound`, `Disabled` | SoulGuard is not there | go on without it |
| `InvalidArgument` | a mistake in the request; the text names the field | correct the plugin |
| `Denied` | the operator has not consented | `/wasm grant <plugin> plugins.call.soulguard` |
| `WrongPhase` | the plugin has called in its own `load`, or with a WebAssembly layer up to 0.1.4 in its `enable` | call from `enable` on |
| `Busy` | SoulGuard's WASM build is in a call already, for example while it tells your plugin of `soulguard:cross`: a sandbox lets nobody in twice | call a tick later. The native build answers |

**Changing regions in a handler of SoulGuard's own events** answers `Busy` with every build, because SoulGuard is still telling you. Use `call_later`, with which it happens a moment later: `SOULGUARD.call_later(Owner::Global, &CHANGE, Changes { world, changes }, |_, done| …)`. Questions are answered there at once by the native build.

**What the operator says** stands in the section `[api]` of `config.toml`: `enabled = false` switches the functions off, `denied-plugins` shuts plugins out (both answer `off`), `log-changes` writes each change into the log. A WASM plugin gives regions no flags that run commands, unless `commands-from-sandbox = true`: it could type anything on the console that way.

## Flags of your own

A plugin can add flags: no pay here, a price for each room, double experience. Admins set them like all others, with `/rg flag`, suggestions, groups and parents, and see them in `/rg info` and `/rg flags`, with the name of your plugin and your help. SoulGuard only keeps and decides them. What they do is up to your plugin, which asks when it matters.

```rust
use soulguard_api::{Flag, State, add_flags};

const PAY: Flag<State> = Flag::new("jobs-pay", "Whether work is paid here.").default("allow");
const BONUS: Flag<f64> = Flag::new("jobs-bonus", "How many times the usual pay there is here.");

// In `load`; works without SoulGuard as well.
add_flags(load, "jobs", [PAY.describe(), BONUS.describe()])?;

// Later, for a player at a block:
let is_paid = PAY.at(ctx, "minecraft:overworld", at, Some(player))? != Some(State::Deny);
```

**In another language** offer the interface `<your id>:soulguard`, version 1.0, with the open function `describe`, whose answer [the reference](api.md#flags-of-your-own) describes, and ask with `flags.at`.

- **Kinds of values:** `state` (allow, deny), `switch` (true, false), `whole`, `decimal`, `text`, `list` and `place`. In Rust the type says which: `State`, `bool`, `i32`, `f64`, `String`, `Vec<String>`, `Place`.
- **Begin the name with that of your plugin.** Two plugins with the same name and kind share a flag, with the default and help of whoever came first. Another kind, or a name of SoulGuard's own, is refused with a line on the console.
- **It does not matter which plugin starts first,** and either can be loaded anew at any time. Values that were in `regions.yml` before count as soon as your plugin is there.
- **Without your plugin** its flags are texts nobody understands after the next start: the console names them, and they stay in the file for the day it comes back.
- **All plugins together can add about 110 flags.** One of the kind `text` or `list` can hold what would otherwise be many.
- **The operator** shuts a plugin out with `denied-plugins` in the section `[api]`; flags it has added already stay until the next start.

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

Each event has two names. `soulguard:crossed` has lines of text, and `soulguard:crossed-fields` says the same with fields, as functions answer. **Listen to one of the two,** or you hear everything twice.

| You write in | Listen to |
|---|---|
| Rust | the crate's `REGION`, `CROSS`, `CROSSED` and `PVP`, which read either one: `CROSSED.listen(load, …)` |
| Java | the names with `-fields`. The library passes on no others |
| another language | either one; [the reference](api.md#events) lists the fields |

```java
PluginApis.of(this).on("soulguard:cross-fields", event -> {
    if (event.data().list("entered").contains("vault")) {
        event.setCancelled(true);
    }
});
```

Only SoulGuard can publish these names. If somebody cancels `soulguard:cross` or `soulguard:pvp`, that is decided, and the listeners of `-fields`, who come second, are not told.

The bytes of the names without `-fields` are UTF-8, a line `key=value` for each value. In a value `\n` stands for the end of a line and `\\` for `\`. Skip keys you do not know, since later versions can add some.

```rust
load.on_custom("soulguard:crossed")?.handle(|_, _, event| {
    // The server says who fired it.
    if event.source() != "soulguard" {
        return Ok(());
    }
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

**SoulGuard follows players for `soulguard:cross` and `soulguard:crossed` only while a plugin listens to one of them, with fields or without.** There is nothing to switch on.

The tables below are about the lines. The fields have the same names and hold numbers, lists and records instead of text.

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
| `by` | id of the plugin that has changed it with `regions.change`; missing for commands and files |

For `removed` the values are the last ones. With `all` there are only `world` and `by`: regions were read from the file, more than a hundred have changed at once, or one has more text than an event can hold (1 MiB).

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

Without it SoulGuard protects as before, but nobody who asks gets its answer, SoulEdit included, and the console says so.
