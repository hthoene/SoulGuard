# SoulGuard: architecture plan

Basis: the [behaviour specification](specification.md) ("the specification") with the proposals of its section 24, and SoulEdit's architecture plan, conventions and code. The plan is approved except for the parts marked as proposals. State: 2026-12-23; Soulshale `dev` at `628c2a696`, its WASM layer at `ed7e217`, SoulEdit `main` at `25ac208`. Everything about Soulshale was read, nothing was built, run or measured.

**Marks**

| Mark | Meaning |
|---|---|
| **[A]** | Assumption or calculated figure, not measured. Section 12 lists those that matter with the package that confirms them. |
| ***Proposal*** | Not decided yet; the text says what changes if the answer is another one. |
| **[O1]** … **[O13]** | Depends on this open point of the specification's section 21, tried in T1. |
| **G1** …, **K1** …, **L1** … | Work packages: SoulGuard, shared library, later; **E1** in SoulEdit, **T1** trying the original. Section 10. |

## Contents

0. The plan in ten sentences
1. Crates and modules
2. The shared library
3. How a decision is made
4. Events: handlers that rest
5. Movement and what is kept per player
6. Storage, crash safety, import
7. Seams: Soulshale, SoulEdit, other plugins, WASM
8. Growing: how something new is added
9. Tests, benchmarks, targets
10. Order of the work
11. Blacklist and build permissions
12. Open assumptions
13. Risks

---

## 0. The plan in ten sentences

1. Three crates as in SoulEdit: a core with regions, rules and files, the commands, and a thin plugin crate that alone knows Soulshale.
2. What both plugins need moves into a library (*proposal:* in a repository of its own); SoulGuard starts on a copy, SoulEdit follows when it suits.
3. All regions and settings form one unchangeable state. A question reads it without a lock; a change makes a new state that shares nearly everything with the old one.
4. Regions are found through a grid with several cell sizes, so a question touches a handful of memory places, however many regions there are.
5. There is one function that decides. Single blocks, explosions, whole areas and `/soulguard why` all go through it.
6. No answers are cached. Changes therefore count from the next action on.
7. Each handler says what wakes it: any region, a flag, a setting. Without regions and settings every handler rests, and SoulGuard does not even register as a protection plugin.
8. Region files keep the original's format, are written in the background into a new file and swapped, and are never written over when damaged.
9. A new flag, setting, command or event is one entry in one list plus its logic in one file.
10. After four starting packages four developers work side by side, each in folders of their own.

---

## 1. Crates and modules

```mermaid
flowchart TD
    plugin["soulguard (cdylib)<br/>handlers, players, files' timing, contracts"]
    commands["soulguard-commands (rlib)<br/>commands, texts"]
    core["soulguard-core (rlib)<br/>regions, flags, decision, rules, settings, storage"]
    kitserver["soulkit-server (rlib)<br/>executor, texts, sender"]
    kit["soulkit (rlib)<br/>positions, command frame, configuration, messages"]
    sdk["soulshale-plugin (SDK)"]
    plugin --> commands --> core --> kit
    plugin --> kitserver --> kit
    kitserver --> sdk
    plugin --> sdk
```

| Crate | Responsibility | Must not |
|---|---|---|
| `soulguard-core` | Everything that can be decided without a server: regions, index, flags, decision, what counts as which action, settings, file formats, import | know Soulshale, clocks or threads; `unsafe` (`forbid`) |
| `soulguard-commands` | The commands of the specification's sections 9 to 11, who may use them on which region, suggestions, answers | know Soulshale; `unsafe` (`forbid`) |
| `soulguard` | Subscribes to events and translates them, keeps players, loads and saves at the right time, answers contracts, runs the commands' results | hold a rule that could be tested without a server |

The conventions of SoulEdit (`docs/CONVENTIONS.md`, part 1) hold unchanged.

### Modules

| `soulguard-core` | Holds |
|---|---|
| `region` | `Region`, its shape, owners and members, ids |
| `flag` | the list of flags, their values, region groups, compact sets of flags |
| `set` | `RegionSet`: all regions of a world, the grid, the table of names, changes |
| `view` | `View`: the state of all worlds with regions and settings; `Needs`: what they require from events |
| `decide` | who acts, which regions count, the decision for a block and for a box, the explanation |
| `rule` | one file per topic: `blocks`, `using`, `pistons`, `fluids`, `hoppers`, `dispensers`, `falling`, `fire`, `explosions`, `growth`, `fighting`, `spawning`, `vehicles`, `movement`, `chat`, `world` |
| `catalog` | which blocks, items and beings belong to which class: door, container, table, plant, peaceful being … |
| `settings` | the list of all settings and their values per world |
| `store` | reading and writing `regions.yml`, backups, conflicts |
| `import` | data of the original |

| `soulguard-commands` | Holds |
|---|---|
| `region` | one file per subcommand of `/rg` |
| `player` | `/god`, `/heal`, `/slay`, `/stack` |
| `admin` | `/soulguard …`, `/stopfire`, `/allowfire` |
| `access` | permission for a command on one region (`.own.`, `.member.`) |

| `soulguard` | Holds |
|---|---|
| `handler` | one file per topic, as in `core::rule`: event in, question to the core, answer out |
| `wake` | which handlers rest |
| `players` | what is kept per player online |
| `worlds` | names of worlds, reading and saving their files |
| `effects` | what a region does to a player: messages, game mode, time, healing |
| `contract` | protection, placeholders, our own events |
| `selection` | asking SoulEdit |
| `input` | commands, suggestions, wand |

**Settings live in the core,** unlike in SoulEdit, because the rules read them.

**Decision: rules in the core, translation in the plugin.** A handler could also decide by itself; that would be shorter. But then what counts as which action, the largest part of SoulGuard, could be tested only on a running server.

---

## 2. The shared library

SoulGuard is the second plugin, so the rule "a shared library once a second plugin really needs it" now applies. SoulEdit's code was checked file by file.

### 2.1 What SoulGuard needs

| Part of SoulEdit today | Lines | SoulGuard | Goes into |
|---|---|---|---|
| Command frame: `spec`, `args`, `kind`, `line`, `suggest`, `fault`, `page`, `direction` | about 2,400 | yes | `soulkit` |
| Configuration: `config` | 260 | yes, plus lists, decimal numbers and maps | `soulkit` |
| Texts: `message`, `overrides`, `core::common::shared::Text` | 350 | yes | `soulkit` |
| Positions and boxes: `core::common::pos` | 350 | yes | `soulkit` |
| Ground plan of a polygon: the edges and rows of `shape::polygon` | about 150 of 300 | yes: a region must cover exactly the blocks that were selected | `soulkit`; the part that fills `BlockSet`s stays |
| Writing a file and swapping it (inside `session::store`) | 15 | yes, with flushing | `soulkit`, new as `files` |
| Random numbers for tests | 60 | yes | `soulkit`, feature `testing` |
| Executor `common::exec`, texts of the server, sender and command blocks, names of worlds | about 400 | yes | `soulkit-server` |
| Lints, `clippy.toml`, `deny.toml`, scripts | | yes | copied; they read the plugin's id from the manifest already |
| Sessions | 700 | **no**: bound to history and selections; SoulGuard keeps little per player and nothing of that on disk but the earlier game mode | stays |
| Limits | 150 | **no**: SoulEdit asks permissions, SoulGuard permission groups | stays |
| Permissions | | nothing to share: one call | |
| Sections, block tables, masks, patterns, NBT, history | | **no** | stays |

### 2.2 One knot to untie

The command frame is free of SoulEdit except for one place: `caller::Caller::context()` hands blocks, biomes and the selection to the argument types for patterns and masks. In the library `Caller` keeps position, view and worlds, and gets one function `own() -> &dyn Any`, through which a plugin's own argument types reach what they need: the context in SoulEdit, regions and flags in SoulGuard. It is called once per argument of a command, never on a hot path. *Alternative: a type parameter on `Kind`, `Shape`, `Param` and `CommandSpec`.* Cleaner for the compiler, but it runs through every command of SoulEdit.

Two additions SoulGuard needs, both useful for SoulEdit: a sender kind "player, or the console with a world", and a command whose permission is checked by the command itself (because it depends on the region).

### 2.3 Where it lives

***Proposal, not decided yet:* a repository of its own,** working name `SoulKit`, with the crates `soulkit` and `soulkit-server`. Plugins name a commit of it, as they do with Soulshale. If it is decided differently, the crates get another home or name; what they contain (2.1) and how they are split off (2.4) stays.

- *Inside SoulEdit's repository:* no new repository, but every build of SoulGuard fetches SoulEdit, and a change for SoulGuard has to pass SoulEdit's checks and queue.
- *A copy in each repository:* what we do in step 1 below, on purpose only for a while; three copies drift apart.

`soulkit-server` and the plugin must name the same commit of Soulshale's SDK, otherwise there are two SDKs in one build. `scripts/lint.py` already refuses that. A plugin that needs a newer SDK takes a newer commit of the library.

### 2.4 Splitting without holding up SoulEdit

| Step | What | Effect on SoulEdit |
|---|---|---|
| **K1** | Copy the parts of 2.1 from `main` into the new repository, untie the knot, take the names of the crates out. SoulGuard builds on it. | none; no file changes there |
| meanwhile | A bug found in one of the copied files is fixed in both. Package K2 keeps the list. No new features in SoulEdit's copy. | next to none |
| **K2** | SoulEdit replaces its files by the library. The old modules stay as one line each (`pub use soulkit::args;`), so that no other file changes its imports and open branches merge cleanly. | one change that touches about 20 files below `common`, at a moment without an open branch there |

K2 comes at SoulEdit's milestone M2 or, at the latest, before the first release of either plugin. Four branches of SoulEdit are open today, so not now.

---

## 3. How a decision is made

### 3.1 One unchangeable state

```mermaid
flowchart LR
    h["Handler, any thread"] -- "read, no lock" --> v
    subgraph v["View"]
        w1["world: regions, settings, needs"]
        w2["nether: …"]
        s["settings of the server"]
    end
    c["Command, loading, reload"] -- "new parts, rest shared" --> n["new View"]
    n -- "swap" --> v
```

- A `View` holds for each world its regions, its settings, what they need, and whether the world is open. A handler takes it once per event and sees one consistent state to the end.
- **Reading takes no lock** and does not write to memory that other threads read: the pointer is swapped with the crate `arc-swap` (MIT or Apache-2.0, used very widely). Worlds tick in parallel, and a normal read lock would make them fight for one cache line. *Alternative: our own unsafe code for the same.* No reason to.
- **Worlds are found by the number of their handle,** an index into a short list, checked against the handle's generation.
- **Changing:** one change after the other per world, under a lock that only writers take: read the state, build the new one, swap. Two claims at the same moment are thus one after the other, and the second sees the first.
- Old states disappear by themselves when the last reader is done.

### 3.2 Finding regions

A **grid with several cell sizes**: 16, 64, 256, 1024 … blocks. A region is entered at the smallest size whose cell is at least as wide as the region, so it touches at most 4 cells. A question looks into one cell per size in use, usually two or three.

- A cell holds, for each region in it, the number of the region **and its box**. The exact test thus needs no jump to the region itself; only a hit does. Polygons test the box first, then the outline.
- Height is not part of the grid: regions above each other are rare enough for a plain test of boxes. **[A]**
- `at(block)` and `near(box)` are the two ways in. `near` collects all regions of a box once; each block of an explosion or piston is then tested only against these. A list of up to 16 regions lies on the stack, only more need memory from the heap.

*Alternatives:* a tree of boxes (R-tree) adapts better to odd shapes, but every step is a jump through memory and changing it without copying is more code. Lists per chunk are the fastest to read, but one region of 10,000 × 10,000 blocks would stand in 390,000 of them.

**Changing one region among 50,000** must not copy everything. Regions lie in blocks of 64, cells and names in 1,024 parts by their hash. A change copies the blocks and parts it touches and the two short lists that point to them: some 10 to 50 µs **[A]**. A changed flag does not touch the grid at all.

### 3.3 Deciding

The function follows section 4 of the specification literally:

1. World closed: refused. No region here and nothing set on the global region: permitted.
2. Order the regions found by priority, insertion sort on the stack.
3. For each flag of the action: find its value level by level.
4. No flag decided: the `build` answer.
5. Refused, and the subject is a player: only now ask for bypass and, for `pvp`, other plugins.

What makes it quick:

- **Flags as bits.** Each region has one set of flags: bits for "is set" and "is deny" (256 places, about 100 used today), and a short sorted list for region groups other than the default and for values that are no state. Whether a region says anything about `chest-access` is one bit test. Equal sets are stored once.
- **What nobody uses is not asked.** A world counts for each flag how many regions set it. If it is none, step 3 skips the flag; in most worlds only `build` remains.
- **Parents are walked, not copied into the child.** A thousand plots often share one template; if each held the inherited flags, one change of the template would rebuild all of them. A step to a parent costs a few ns **[A]**, and chains are short.
- **Membership:** UUIDs in a sorted list, a single owner stored in the region itself. Names and permission groups are looked up only if a region at this place has any.
- **Permissions are asked last.** `soulguard.region.bypass.<world>` is only asked when the answer would be "no". Whoever may build costs no permission question, and no permission is cached, so a change by a permission plugin counts at once.

**A place as subject** (piston, fluid, hopper): its regions come from the same search. For the usual case, source and target in the same regions, the answer is "permitted" as soon as both lists are equal and no flag of the action is used.

**Nature** (leaves, snow, spreading): only the flags are asked, never `build`.

**[O5], [O6]** (a flag with a group on parent and child; groups on events of nature) change one condition each in step 3.

### 3.4 Many blocks at once

Subject and action are the same for all blocks of an explosion or an area. So the answer depends only on **which** of the nearby regions contain the block. `near(box)` numbers its regions; a block becomes a set of bits; for each set that occurs the decision runs once.

| | How |
|---|---|
| **Piston** | `near` around the piston and all moved blocks, then old and new place of each |
| **Explosion** | `near` around all blocks, then a bit set per block and a look into the answers so far |
| **`may_area`** | The box is cut at the lower and upper ends of the regions along y and z; within such a slice every row looks the same, so the runs along x are found once and filled into all rows as whole words. Polygons add their edges row by row. |
| `may_area` without bits | No region touches the box: "abstain" at once. One set of regions covers all of it: one decision. Otherwise "mixed", unless all answers are equal |

More than 64 regions in one box: the box is halved. `may_area` asks for breaking and placing apart, as agreed; these are two calls and two decisions per set of regions.

**Decision: one deciding function for all.** Working with whole bit sets per region would be a little faster for areas, but would be a second version of the rules that has to agree with the first in every special case.

**No cache.** The original keeps answers for one or two seconds. Our question costs less than keeping and checking a stored answer would, and nothing has to be thrown away when something changes. If a benchmark shows otherwise, the place for one is `decide::at`, and only there.

### 3.5 Threads

- The plugin is `concurrent`: worlds call it at the same time, protection questions come from any thread.
- Handlers of blocks, machines and nature read the `View` and nothing else.
- What is written on hot paths belongs to one player and is only touched by the world the player is in (5).
- No lock of ours is held during a call into the server.

### 3.6 Memory

Speed goes first: the boxes in the cells cost 60 bytes per region and save a jump through memory per test.

| Per region with one owner and three flags | Bytes **[A]** |
|---|---|
| Region: id, box, priority, parent, owner, pointers | 180 |
| Entries in cells (2.25 on average) with their boxes, and the cells | 110 |
| Table of names | 12 |
| Flags | 0 to 100, stored once per different set |
| **Sum** | **about 300 to 400; 50,000 regions: 15 to 20 MB** |

| Bound | Value |
|---|---|
| Regions per world, people per region, entries per list, length of an id | 100,000; 1,024; 4,096; 255 (specification, section 20) |
| Points of a polygon | as many as SoulEdit allows for a selection |
| Old states | only as long as somebody reads them; a change costs up to 100 KB for a moment |
| Players online | below 1 KB each; offline: nothing |
| Unknown flags and keys of a file | kept as text, only for regions that have them |

---

## 4. Events: handlers that rest

SoulGuard needs about 60 kinds of events, many of them very frequent. Soulshale does not even build an event while all its handlers rest (`events.set_armed`), so resting costs nothing at all.

- **Each handler names what wakes it:** any protecting region, one of some flags, a setting. Example: the handler for leaves wakes for the flag `leaf-decay` or the setting `dynamics.disable-leaf-decay` and for nothing else. The handler for fluids needs `high-frequency-flags` **and** a flag for fluids or `protect-against-liquid-flow`.
- **`Needs`** of a world is counted along with every change. `wake` compares the needs of all worlds with what is awake and calls `set_armed` for the difference.
- **Order:** wake first, then swap in the new state; for resting the other way round. So no action slips through between the two. One thread at a time does the switching; if another one has a new wish meanwhile, the first repeats until wish and state agree. No lock is held during the calls.
- **The protection contract rests, too.** SoulEdit asks per block as soon as any protection plugin is registered. SoulGuard therefore registers with the first protecting region and leaves with the last.
- A handler can still be called for a world without regions, because Soulshale rests kinds of events and not worlds. It then ends after looking at the world's entry, some 10 ns **[A]** plus the call itself.
- **Failing safely:** a handler that panics counts as refused in Soulshale. On top of that the documentation advises to name SoulGuard under `plugins.required`, so that nobody but operators joins while it does not run.

### 4.1 Which handlers

| Topic | Events | Awake with | Package | Open |
|---|---|---|---|---|
| Blocks by players | BLOCK_BREAK, BLOCK_PLACE, BLOCK_DAMAGE, PLAYER_BUCKET, SIGN_CHANGE, PLAYER_HARVEST_BLOCK, PLAYER_SHEAR_BLOCK, CAULDRON_LEVEL_CHANGE, BLOCK_FERTILIZE | a protecting region | G7 | names only one block |
| Using | PLAYER_INTERACT, PLAYER_INTERACT_ENTITY, INVENTORY_OPEN, LECTERN_TAKE, LECTERN_INSERT, PLAYER_BED_ENTER, PLAYER_SPAWN_CHANGE, PLAYER_ITEM_FRAME_CHANGE, actions for hanging things, armour stands, placed entities | a protecting region | G7 | **[O4]**; refuses block and item together |
| Pistons | BLOCK_PISTON | a protecting region, `pistons` | G8 | |
| Hoppers | INVENTORY_MOVE_ITEM, INVENTORY_PICKUP_ITEM | a protecting region, not with `ignore-hopper-item-move-events` | G8 | **[O11]** |
| Dispensers, crafters, falling blocks | BLOCK_DISPENSE, BLOCK_DISPENSE_ARMOR, BLOCK_SHEAR_ENTITY, CRAFTER_CRAFT, ENTITY_CHANGE_BLOCK | a protecting region | G8 | |
| Fluids | BLOCK_FLUID_FLOW | `high-frequency-flags` with a flag or `protect-against-liquid-flow`; `disable-water-damage-blocks`, `lava-spread-blocks` | G8 | |
| Fire | BLOCK_IGNITE, BLOCK_SPREAD, BLOCK_BURN | a protecting region for players' lighters; otherwise as fluids | G8 | |
| Growth and weathering | BLOCK_GROW, BLOCK_SPREAD, BLOCK_FORM, BLOCK_FADE, LEAVES_DECAY, MOISTURE_CHANGE, SCULK_BLOOM, ENTITY_BLOCK_FORM | its flag or its setting in `dynamics` | G8 | **[O6]** |
| Trees | STRUCTURE_GROW | a protecting region | G8 | names only the sapling |
| Explosions | ENTITY_EXPLODE, EXPLOSION_PRIME, TNT_PRIME | a protecting region, an explosion flag or setting | G9 | **[O2]**; no event for the dragon |
| Fighting | ENTITY_DAMAGE, PLAYER_ATTACK_ENTITY, KNOCKBACK, PLAYER_FISH, ENTITY_COMBUST, POTION_SPLASH, AREA_EFFECT_CLOUD_APPLY, PLAYER_LAUNCH_PROJECTILE | a protecting region, `invincible`, a setting of `player-damage`, somebody with `/god` | G9 | **[O1]**, **[O2]**, **[O12]** |
| Appearing and mobs | PRE_CREATURE_SPAWN, ENTITY_SPAWN, ENTITY_CHANGE_BLOCK, LIGHTNING_STRIKE, ENTITY_TRANSFORM | its flag or setting | G9 | |
| Vehicles | VEHICLE_CREATE, VEHICLE_ENTER, VEHICLE_DAMAGE, VEHICLE_DESTROY | a protecting region | G9 | |
| Portals | PORTAL_CREATE | a protecting region with `nether-portal-protection` | G9 | no event for the End's exit portal |
| Movement | PLAYERS_MOVED | any flag of the specification's sections 7.5 and 7.6 that acts on entering | G10 | no riders of living mounts |
| Refusing a step | PLAYER_MOVE, PLAYER_TELEPORT, VEHICLE_MOVE | `entry`, `exit`; teleports also `enderpearl`, `chorus-fruit-teleport` | G10 | **[O3]**, **[O7]** |
| Items, experience, health | ENTITY_PICKUP_ITEM, PLAYER_PICKUP_ARROW, PLAYER_DROP_ITEM, ENTITY_DROPS, FURNACE_EXTRACT, ENTITY_REGAIN_HEALTH, ENTITY_EXHAUSTION | its flag or setting | G10 | |
| Commands and chat | PLAYER_COMMAND, PLAYER_CHAT | its flag; PLAYER_COMMAND also with `block-in-game-op-command` | G10 | **[O9]** |
| Settings of a world | ITEM_DAMAGE, ENTITY_AIR_CHANGE, ENTITY_POTION_EFFECT, PLAYER_ITEM_CONSUME, WEATHER_CHANGE, CREEPER_POWER, PLAYER_DEATH | its setting | G11 | |
| Always awake | PLAYER_JOIN, PLAYER_LEAVE, PLAYER_LOGIN (only with host keys), WORLD_INIT, WORLD_LOAD, WORLD_UNLOAD | rare events | G6 | |

**A server with one region** wakes about 35 handlers, among them pistons, hoppers and damage. That is the usual state, so the cost per question matters more than the resting.

**Priority:** all protecting handlers decide early (`Priority::LOW`) and skip events that are already cancelled; so later plugins, such as loggers, see the outcome **[A]**. Handlers that only react (messages, drops of a broken hopper) run late.

### 4.2 The catalog

Which block is a door, a container or a crafting table is data, not code: `core::catalog` names classes with their blocks, preferably by Minecraft's tags. At the start and after a reload of data packs the plugin turns them into one byte per block state (32 KB) and a small table for items and beings. A handler then finds the class with one look. **[O4]** changes only lines in this file.

### 4.3 Refusing and telling

A rule answers `Allow`, or `Deny` with the region, the flag and whether the player is told. One place in the plugin crate turns that into cancelling, message and particles, at most one message every 2 seconds per player. The text of a refusal is only put together when it is sent.

---

## 5. Movement and what is kept per player

### 5.1 Per player online

Kept in a table that is replaced when somebody joins or leaves, so looking somebody up takes no lock either.

| Kept | For |
|---|---|
| Block and regions of the last step, number of the state it was taken from | 5.2 |
| Name, permission groups | members by name or group; groups are read again when the group service reports a change |
| Bypass on or off, `/god`, time of the last refusal message | commands, messages |
| Effects in force: earlier game mode, time, weather | taking them back |

### 5.2 A step

1. Same block as before: done. That is most packets, some ns each.
2. Search the regions at the new block. The same as before and the same state: done.
3. **May the player do this?** Only while `entry` or `exit` is used in any region; `PLAYER_MOVE` asks before the step and sets the player back.
4. **What changes?** `PLAYERS_MOVED` brings all moved players of a world once per tick; for each player with new regions the effects compare old and new value of their flag.

An **effect** is one file with "value changed from … to …": greeting and farewell, titles, notices, game mode, time, weather. Healing and feeding run from one task per second that exists only while somebody stands in such a region.

When a region or flag with an effect changes, the players in this world are looked at once, also those who stand still. `/soulguard flushstates` does the same on demand.

**[O3], [O7]:** who may stay when `entry` becomes deny, and which effects hold with bypass, are one condition each in `rule::movement`.

**Riders of living mounts** are not covered until Soulshale reports their movement (7.1). No replacement of our own.

### 5.3 Game mode

The earlier game mode is written to disk **before** the new one is set: the background writes `players/<uuid>.toml`, then a task on the player's world sets the mode. When the player leaves the region, first the mode goes back, then the file. After a crash the file is found when the player joins, and the mode goes back if the player is no longer in such a region.

---

## 6. Storage, crash safety, import

### 6.1 Files

```
plugins/soulguard/
  config.toml                     settings
  lang/<locale>.json              changed texts
  worlds/<world>/
    config.toml                   what differs in this world
    regions.yml                   the format of the original
    backups/regions-<time>.yml    the last five
    regions.conflict.yml          only after a conflict
  players/<uuid>.toml             only while a region has changed the game mode
```

**Names of worlds:** Soulshale gives the default world's three dimensions the same folder name. SoulGuard calls them as servers know them: `world`, `world_nether`, `world_the_end`; others by their folder. The same names are used for `-w`, permissions and the import. Two worlds that would get the same name: the second uses its dimension key and the console says so. **[A]**

### 6.2 Reading

- **When:** in `load`, before any world ticks. So there is no moment in which the server runs without protection, and none in which a closed world stops machines. The start waits for it: 50,000 regions, a file of about 17 MB, in below 1 second **[A]**.
- **Worlds opened later:** read in the background from `WORLD_INIT` on. Until then the world is closed; hoppers are refused but **not broken** while a world is closed, or a slow disk would cost the players their machines. The same holds for a world whose file is damaged.
- **How:** `saphyr-parser` (MIT or Apache-2.0, maintained, pure Rust), which hands over one element after another with its line. No tree of the whole file is built. *Alternatives:* `serde_yaml` is no longer maintained; a reader of our own would have to know all of YAML, because people edit these files by hand.
- Whole regions are kept or refused, never half: one region with a wrong value keeps the value as text and does not apply it; a file that is no YAML closes the world.
- **[O13]:** the key for the parent and the form of places are two lines in `store`; both ways of writing are read.

### 6.3 Writing

1. A change marks the world. One second after the last change, at the latest after 10, the background takes the present state. That is one pointer; nothing is copied and no change has to wait.
2. It writes region after region into `regions.yml.part` through a small buffer, flushes to the medium and swaps the files.
3. Before the swap it compares size, time and checksum of `regions.yml` with what SoulGuard last read or wrote. If somebody edited the file, it goes to `regions.conflict.yml` and the console says so.
4. At most once per hour the old file goes to `backups/` before the swap; the oldest beyond five is deleted.

| Case | Result |
|---|---|
| Crash or power failure | the old or the new file, whole; at most the changes of the last seconds are missing |
| Disk full | the old file stays, the console says so, the next try follows after 10 seconds |
| Server stops | `disable` writes what is open and waits for it |
| Damaged file | never touched; `/rg load` after the repair opens the world |

*Alternative: a journal of every change.* It would save the last seconds after a crash, at the price of a second format. The original has nothing like it; not now.

### 6.4 Settings

`config.toml` of the server is read first, the file of the world over it. A setting that exists only for the whole server is an error in a world's file. `/soulguard reload` reads everything in the background, and swaps it in only if all files are right.

### 6.5 Import

A reader for the old folder that produces the same types as `store` and `settings`: regions use the same reader; each setting knows its old name, which is the same in nearly all cases; settings without a counterpart are a list with reasons. The command shows the plan first (`-n`) and changes nothing in the old folder. It runs in the background and ends with one new state per world.

---

## 7. Seams

### 7.1 Soulshale

| Need | State |
|---|---|
| Resting handlers, contracts, groups, placeholders, own events, origin of beings | there |
| `may_area` with `protection_area_register` | agreed with Soulshale; we write it. The answer exists from G9 on, because explosions need `near`; G12 connects it. |
| All blocks of a growing tree and of bone meal, to take single ones out | missing; STRUCTURE_GROW and BLOCK_FERTILIZE name one block (L4) |
| Movement of players riding living mounts | missing (L5) |
| Blocks the ender dragon breaks; the End's exit portal | no event (L6) |
| `may` telling containers, doors, animals, monsters and players apart | missing; it carries a position or a UUID. Our own handlers are not affected |
| A copper golem moving items between chests; refusing a click on a block but not the item in the hand; the compass of one player; playing out an event | missing; small or rare |
| A typed form of `set_armed` in the SDK | missing; the raw call and the public handle of a subscription are enough |

What waits is handled as the specification says: a tree that could cross a border does not grow; flags without an event can be set and the answer says that they do nothing yet.

**Three more things are missing.** None blocks the first version.

| | Today | Use case | Proposal |
|---|---|---|---|
| **N1** Does anybody listen? | A plugin can fire its own events, but not find out whether a handler exists. `fired_kinds` names only the server's kinds. | "Player enters a region" needs work for every moved player. Without a listener SoulGuard should not follow anybody. | `events.has_handlers(kind) -> Bool`, and an own event kind `HANDLERS_CHANGED` or a callback when that changes. Until then `regions.region-events` (off by default) switches our movement events on. |
| **N2** Changed permissions of a provider | `PERMISSIONS_CHANGED` fires for `commands.grant` and `revoke`, not when a permission plugin changes its own data. | Whoever keeps answers (build permissions, asked on every block) does not learn that they are old. | `commands.permissions_changed(player)`, called by providers, fires the event. Needed for L2, not before. |
| **N3** Address of a login on WASM | `handshake_host` is empty for WASM plugins. | Host keys compare exactly this address. | a function that gives the host name of a login; until then the WASM build has no host keys. |

**Perhaps later:** resting per world and not only per kind. Whether it is worth it, G2 and G16 measure first.

### 7.2 SoulEdit

**Asking for the selection (E1).** Instead of a table of C functions there is something simpler for this small part. It also works for WASM, needs no `unsafe` on either side and no common version of a structure:

| Need | How | |
|---|---|---|
| Read the selection | placeholder `souledit_selection`, asked with `services::placeholder` for the player | text: `cuboid <world> x,y,z x,y,z`, `poly2d <world> min-y max-y x,z x,z …`, `other <kind>`, or empty |
| World of `//world` | placeholder `souledit_world` | id of the world or empty |
| Set the selection | our own event `souledit:select` with the player and the same text; SoulEdit's handler sets it and marks the event as cancelled, which here means "done" | runs at once, on the same thread |

Making and reading a text costs some µs, once per typed command. If nobody answers, SoulEdit is missing and the command names `-b`. A table of functions stays the plan for patterns, masks and brushes after SoulEdit 1.0, where speed matters.

`soft-depends = ["souledit"]` loads SoulEdit first; nothing else ties the two together.

**Edits.** SoulEdit asks the protection contract. Until `may_area` exists it asks twice per changed block in the background: with our 0.1 to 0.3 µs about 2 to 6 seconds of computing for 10 million blocks **[A]**, spread over its workers, never on a tick. With `may_area` it is next to nothing.

**`//wea` and `//wer`** are commands of SoulEdit (L3):

- `//wer` switches a mark in SoulEdit's session; it has an effect only with the bypass permission.
- `//wea` shows where one may edit. SoulEdit asks for the list with a placeholder `soulguard_edit_areas` (boxes and outlines around the player, at most 100) and draws them with its outline.
- `regions.edits-only-inside-regions` is one more condition where SoulGuard answers `may_area` and `may` for bulk edits.

### 7.3 Other plugins

- **Contract:** `contract::protection` translates `may` and `may_area` into questions to `decide`. It abstains where no region decides. New actions, once `may` can tell containers from doors, are one line each.
- **Placeholders:** a list like the flags; answers come from the `View` and the player table, from any thread, without waiting.
- **Events:** region made, changed, removed; entering and leaving; PvP refused, which a listener may permit. Data as short text in lines `key=value`, described in the documentation.
- **Table of functions for native plugins** (L7) comes later. Prepared for it: flags have numbers only in memory and names in files, and there are 256 places, about 150 of them free for flags of others.

### 7.4 Native and WASM

Both from the same code; the only difference is the library's executor. What Soulshale's WASM layer offers:

| | WASM layer 0.1.2 (`ed7e217`) |
|---|---|
| **Events** | **All event kinds and actions of section 4.1 are there** (compared one by one). The changeable fields we use exist as well (blocks an explosion keeps, target of a move, receivers of a chat message) |
| Resting handlers | **there** (`events.set_armed`, granted without asking the admin) |
| Cost per event | a few hundred ns, more with lists; native a call |
| Several worlds | one call at a time for all worlds. The alternative, one instance per world, would need the regions several times and players between instances; no |
| Protection contract | needs the grant `services.provide` |
| `blocked-cmds`, `allowed-cmds`, `block-in-game-op-command`, suggestions off the tick | need the grant `commands.watch`; without it the handlers are never called, and SoulGuard says so when such a flag is set |
| Taking operator rights | needs the grant `server.access` |
| Host keys | **not possible**, the address is empty (N3) |
| Tables of functions | not there; that is why 7.2 avoids them |
| Reading 50,000 regions | `load` may take 10 seconds, warned after 1; memory 128 MiB requested |
| **A crash** | the plugin stops and starts again after 10 seconds, after the fourth crash not at all. Meanwhile only events named in `cancel-on-crash` stay refused |

- `package/wasm-plugin.toml` names under `cancel-on-crash` the events of players and machines that change something: breaking, placing, buckets, interacting, containers, pistons, explosions, damage by players. Generated from the handlers' list, so that no new one is forgotten.
- **The native build pays nothing:** no check at run time and no smaller limit; the handlers are the same functions.
- **Advice in the documentation:** native for protection. A native handler that fails refuses one action; a WASM plugin that fails is gone for 10 seconds.

---

## 8. Growing: how something new is added

| New | Place | What it takes |
|---|---|---|
| **Flag** | one line in `core/flag/<section>.rs`: name, kind of value, default, group | its use in one rule or effect; its text in `lang/flags/` |
| **Setting** | one line in `core/settings/<section>.rs`: key, kind, default, whether it holds for the whole server | its use in one rule |
| **Command** | one file in `commands/<area>/`, one word in the list there | as in SoulEdit |
| **Event** | one entry in `handler/<topic>.rs`: kind, what wakes it, function | a function in `core/rule/<topic>.rs` |
| **Effect on a player** | one file in `effects/`, one word in the list | the change from old to new value |
| **Kind of block or being** | one line in `core/catalog` | nothing |
| **Placeholder** | one line in `contract/placeholders.rs` | nothing |

**What comes for free**

- From a flag's line: reading and writing, `/rg flag` with checks and suggestions, `/rg flags`, permission nodes, placeholder, `Needs`, the reference in the documentation, the import.
- From a setting's line: the typed field, reading with key and line of a mistake, the world's file over the server's, the shipped `config.toml` with its comment, `Needs`, the import.
- From an event's entry: resting and waking, the line under `cancel-on-crash`, the count in `/soulguard report`.
- From tests over all lists: names are unique, every text exists, every flag and setting is used by at least one rule, every handler has something that wakes it, no handler wakes for a flag it does not read.

**What it costs on hot paths:** nothing for a new flag that no region uses. The lists are constants; numbers of flags are set by the compiler.

*Decision: a small macro each for the lists of flags and settings.* There are about 100 of each. Written by hand, a setting would stand in five places: field, default, reader, shipped file and import.

---

## 9. Tests, benchmarks, targets

### 9.1 What is tested where

| Level | What | How |
|---|---|---|
| Decision | sections 4 and 6 of the specification | the table of examples (4.7) line by line; random regions, parents, priorities and groups against a slow version that goes through all regions and follows the text word for word |
| Many blocks | `near`, `may_area` | against single questions for every block of random boxes |
| Grid and changes | `RegionSet` | random changes against a plain list; an old state stays as it was |
| Rules | pistons, hoppers, explosions, movement … | tables "situation, expected answer", without a server |
| Files | `regions.yml`, settings, import | read what was written; random and damaged files: no panic, bounded memory, world closed; writing cut off after every step leaves a whole file |
| Commands | each command | line, expected change and answer, as in SoulEdit |
| Memory | | counting allocator: a question requests none; 50,000 regions stay below the target |
| On a real server | that events arrive and refusing works, both builds | `scripts/server.py test` with bots: break, place, open, hit, walk, restart, stop in the middle |

### 9.2 The early trial (G2)

Everything about events is read, not seen. A throwaway plugin that writes down every event answers, before the handlers are written:

| Question | Why |
|---|---|
| **Hopper minecarts:** which event, from where to where, when emptying and when filling | the subject is the minecart's place **[O11]** |
| **Dispensers** with each kind of item: which event comes before the effect, is refusing without loss of the item | each kind may take another path |
| **Connected chests, copper chests:** which position does opening and moving items name | both halves have to be asked |
| **Copper:** weathering, waxing, scraping: BLOCK_FORM or BLOCK_FADE | `copper-fade` |
| **Wind charges** of players, dispensers and breezes: explosion, use of doors, push | three flags |
| Steps, teleports, vehicles, mounts, portals: which of PLAYER_MOVE, PLAYERS_MOVED, PLAYER_TELEPORT comes when, and with which positions | section 5.2 |
| Doors, beds, tall plants: one event or two | both halves |
| Refused hopper: may the handler remove the hopper block in the same call | "the hopper breaks" |
| Cost of an event with an empty handler, of a resting one, of `has_permission`, of waking 40 handlers | the targets below |

The result goes into this plan as a table; what differs from section 4.1 is corrected here and, where it is a gap or a mistake, reported to Soulshale.

### 9.3 Targets

From section 19 of the specification, for the reference machine. All are goals **[A]** until G16 has measured them.

| | Target | Measured by |
|---|---|---|
| S1 no regions, default settings | 0 handlers awake except joining, leaving and worlds; no task; not registered as protection plugin; tick time with and without SoulGuard equal within the noise | count of awake handlers in a test; server |
| S2 one question, 50,000 regions, no region here | 0.1 µs | benchmark, places at random so that the caches are cold |
| S3 the same with up to four regions | 0.3 µs | the same |
| S4 5,000 questions per tick from pistons, fluids, hoppers | 1.5 ms over all threads, the calls by Soulshale included | server with machines at a border |
| S5 explosion of 1,000 blocks | 0.1 ms more | benchmark, server |
| S6 500 players walking, `entry` in use | 0.1 ms per tick | benchmark of the rule; server with bots |
| S7 `may_area`, 131,072 blocks, ten regions | 0.2 ms; no region: 1 µs | benchmark |
| S8 changing a region or flag among 50,000 | 1 ms on the calling thread; counts for the next question | benchmark |
| S9 reading 50,000 regions | 1 s | benchmark |
| S10 memory for them | 20 MB | counting allocator |
| S11 saving them | nothing on a tick; below 1 MB of additional memory | counting allocator, server |
| S12 memory requested by a question | none with up to 16 regions at a place | test |
| S13 WASM | at most five times the time per event, no call above 25 ms | server |

`near`, `decide`, `set`, `rule::pistons`, `rule::fluids`, `rule::hoppers` and `rule::movement` are the marked hot paths: a change states before and after.

---

## 10. Order of the work

Code starts after SoulEdit's first trial version.

### 10.1 First packages

| Package | Goal | Needs |
|---|---|---|
| **K1** Shared library (*proposal,* 2.3) | Section 2: repository with `soulkit` and `soulkit-server`, copied from SoulEdit, knot untied, lists, decimals and maps in the configuration, `files`, checks | the repository |
| **G1** Foundation | SoulGuard's repository like SoulEdit's: crates, conventions, scripts, packages of both kinds; the plugin loads and answers `/soulguard version`. Specification and plan go in with it. | scripts at once, the frame from K1 |
| **G2** Trial of events | 9.2, as a throwaway plugin | nothing |
| **E1** Selection for other plugins, in SoulEdit | 7.2 | nothing |
| **T1** The original on a test server (*proposal*) | the 13 open points | its approval; without it the assumptions of the specification stay |

### 10.2 The core and the first protected region

| Package | Goal | Needs | Open points |
|---|---|---|---|
| **G3** Regions and decision | `region`, `flag`, `set`, `view`, `decide` with explanation, all flags in the list. The types of `region` and `flag` land first and on their own; G4 and G5 build on them. | G1 | O5, O6 |
| **G4** Storage | `store`, saving in the background, backups, conflicts, names of worlds, reading in `load`; the settings' list with server and world files | types of G3 | O13 |
| **G5** Region commands 1 | `access`; `define`, `redefine`, `remove`, owners and members, `flag`, `flags`, `info`, `list`, `setpriority`, `setparent`, `load`, `save`; `-b` and the selection; names to UUIDs | types of G3, K1; selection from E1 | O8 |
| **G6** Handlers and players | `wake`, table of players, refusing and telling, catalog; BLOCK_BREAK and BLOCK_PLACE as proof | G3, G2 helps | |

**M1:** `/rg define -b`, a stranger cannot break or place, a member can, a restart keeps everything. S1 to S3 and S8 measured.

### 10.3 The protection

| Package | Goal | Needs | Open points |
|---|---|---|---|
| **G7** Blocks and using | rows "Blocks by players" and "Using" of 4.1, both halves of doors and chests, `interaction-whitelist`, wand | M1, G2 | O4 |
| **G8** Machines and nature | pistons, hoppers, dispensers, falling blocks, fluids, fire, growth, trees as a whole, with the settings `fire`, `ignition`, `physics`, `dynamics` | M1, G2 | O6, O11 |
| **G9** Fighting, explosions, mobs, vehicles | the rows of 4.1, chain back to the first cause, `near` for many blocks, with the settings `mobs`, `player-damage` | M1, G2 | O1, O2, O12 |
| **G10** Movement, effects, chat | sections 5 and 8 of plan and specification | M1, G2 | O3, O7, O8, O9 |

**M2:** the first version to try on a real server. S4 to S6 measured.

### 10.4 Completing the first version

| Package | Goal | Needs |
|---|---|---|
| **G11** Remaining settings | `gameplay`, `weather`, crops and eggs, item durability, host keys, operator security | G6 |
| **G12** Other plugins | protection contract, `may_area` as soon as it exists, placeholders, events | G3, G9 for `near` |
| **G13** Region commands 2 | `claim`, `select`, `teleport`, `bypass`, `migrateheights`, `migrateuuid` | G5 |
| **G14** Players' and admins' commands | `/god`, `/heal`, `/slay`, `/stack`, `/stopfire`, `reload`, `flushstates`, `running`, `report`, `why` | G6, G9 for `/god`; O10 |
| **G15** Import | 6.5 | G4 |
| **G16** Measurements and server tests | S1 to S13, a prepared world with 50,000 regions and machines, tests with bots | M1; grows with each package |
| **G17** WASM build | grants, `cancel-on-crash`, comparison run, S13 | M2 |
| **K2** SoulEdit uses the library | 2.4 | SoulEdit's M2 |
| **G18** Documentation and release | README, generated reference for commands, permissions, flags and settings, table for changing over, release for all platforms | all |

**M3:** first release.

### 10.5 Later

| Package | Waits for |
|---|---|
| **L1** Blacklist, **L2** build permissions | section 11; right after M3 |
| **L3** `//wea`, `//wer`, `edits-only-inside-regions` | `may_area` in Soulshale |
| **L4** Trees and bone meal block by block | the list of blocks in Soulshale |
| **L5** Riders of living mounts | movement events in Soulshale |
| **L6** Dragon and exit portal | events in Soulshale |
| **L7** Table of functions and flags of other plugins | SoulPlots or the first plugin that asks |
| **L8** Popular extra flags | a specification of its own |
| **L9** `/stoplag`, `/locate`, `vine-like-rope-ladders`, `allow-portal-anywhere` | a call for the compass of one player, for `/locate` |

### 10.6 Dependencies

```mermaid
flowchart LR
    K1["K1 Library"] --> G1["G1 Foundation"]
    G1 --> G3["G3 Regions, decision"]
    G3 --> G4["G4 Storage"]
    G3 --> G5["G5 Commands 1"]
    G3 --> G6["G6 Handlers"]
    E1["E1 Selection"] --> G5
    G2["G2 Trial"] --> G7
    G4 --> M1(("M1"))
    G5 --> M1
    G6 --> M1
    M1 --> G7["G7 Using"] --> M2(("M2"))
    M1 --> G8["G8 Machines"] --> M2
    M1 --> G9["G9 Fighting"] --> M2
    M1 --> G10["G10 Movement"] --> M2
    M2 --> M3(("M3<br/>release"))
```

### 10.7 Four developers at once

| Step | Dev A | Dev B | Dev C | Dev D |
|---|---|---|---|---|
| 1 | K1 | G1 | G2 | E1 |
| 2 | G3 | G4 | G5 | G6 |
| **M1** | | | | |
| 3 | G9 | G8 | G7 | G10 |
| **M2** | | | | |
| 4 | G12, G14 | G15, G16 | G13 | G11, G17 |
| 5 | L1, L2 | help with G16 | K2 | G18 |
| **M3** after K2 and G18 | | | | |

With fewer developers the order within a step is A, B, C, D from left to right; K1 to G6 can also be done by one or two.

**Without collisions:** a package owns its files in `core::rule`, `handler` and `lang/`. Shared are the lists (one line per addition) and the types of G3, whose changes land on their own.

**What the open points hold up:** none of them stops G1 to G6. They settle single conditions or lines of the catalog, so G7 to G10 can start without them; the affected rows are finished when T1 has its results. O1 (PvP between strangers) should be known before G9 is released, because so much depends on it.

---

## 11. Blacklist and build permissions

*Proposal, not decided yet:* both are built right after the first version. If they move into it, nothing here has to be rebuilt:

| | Fits in | What it adds |
|---|---|---|
| **What an action is about** | already part of every question to a rule: block state, item or kind of being, because `interaction-whitelist` and the messages need it | nothing |
| **Order** | after the regions' answer, in the same function that refuses and tells: one refusal is enough | one step that is skipped when both are switched off |
| **Waking** | "blacklist not empty" and "build permissions on" are two more reasons to wake | one line per handler concerned |
| **Blacklist** | `core::kinds::blacklist`: reads the format, builds a table from block, item and event to the entries. An item without an entry costs one look into a table | INVENTORY_CLICK, EQUIPMENT_CHANGE, BLOCK_DISPENSE; the log written in the background |
| **Build permissions** | `core::kinds::nodes`: names of nodes, made once per kind and action; answers kept per player and number | needs to know when permissions change (N2) |

**Work packages they would add:**

| Package | Goal | Needs | Can run beside |
|---|---|---|---|
| **L1a** Blacklist: format and decision | reader, table, whitelist mode, tests, import | G3, G4 | G7 to G10 |
| **L1b** Blacklist: actions | `notify`, `tell`, `kick`, `ban`, log files, taking up and equipping | L1a, G7 | G11 to G15 |
| **L2** Build permissions | nodes, keeping answers, message | G7, G9; N2, otherwise answers are kept only a few seconds | G11 to G15 |

L1a joins step 3 as a fifth package or follows G8, L1b and L2 join step 4. M3 then waits for these three packages; M1 and M2 stay as they are.

---

## 12. Open assumptions

| Assumption | Matters for | Confirmed by |
|---|---|---|
| An event with a handler costs well below 1 µs on native, a resting one nothing | S1, S4 | G2 |
| The grid stays within S2 and S3 with crowded cells (many small plots, regions above each other) | 3.2 | G3; otherwise finer cells or height as part of the grid |
| Copying parts of the state stays below 1 ms with 50,000 regions | S8 | G3 |
| `saphyr-parser` reads at least 20 MB per second | S9 | G4; otherwise a quick path for the form SoulGuard writes itself |
| 300 to 400 bytes per region | S10 | G3 |
| Refusing in the events behaves as the documentation says, without loss of items | all handlers | G2 |
| `arc-swap` and `saphyr-parser` build for `wasm32-wasip2` | WASM | G1 |
| `Priority::LOW` fits together with other plugins | 4.1 | G2, users |
| Names `world_nether` and `world_the_end` for the default world | import, permissions | G4 |
| Reading in `load` is allowed to take a second | 6.2 | G4 |

None of them changes the structure.

---

## 13. Risks

| Risk | Effect | What we do |
|---|---|---|
| An event is missing or comes too late in a case nobody thought of | something gets through | G2 before the handlers; rows of section 6 of the specification as server tests; `/soulguard why` for reports |
| Handlers of a server with one region are too expensive in Soulshale itself | S4 missed although our part is quick | measured apart from ours in G2; then a wish with numbers |
| A mistake in a handler refuses everything | nobody can build | the answer "refused" always names region and flag, or "SoulGuard failed", on the console at most once a minute |
| Two copies of the shared parts drift apart | double work, different behaviour | no new features in SoulEdit's copy, K2 with a fixed latest moment |
| Four developers wait for the types of G3 | idle time | types land first and alone |
| The open points turn out differently than assumed | rows are done twice | they are single conditions; O1 first |
| Similarity to the original | legal trouble | only public documentation and observed behaviour; own texts; `scripts/lint.py` looks for traces |
| Admins trust the WASM build like the native one | 10 seconds without protection after a crash | `cancel-on-crash`, a clear sentence in the documentation, `plugins.required` |
