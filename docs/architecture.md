# SoulGuard: architecture plan

Basis: the [behaviour specification](specification.md) ("the specification") with the scope decided in its section 24, and SoulEdit's architecture plan, conventions and code. The plan is approved; the original was tried on a test server (T1), results in section 21 of the specification. State: 2026-12-23; Soulshale `dev` at `628c2a696`, its WASM layer at `ed7e217`, SoulEdit `main` at `25ac208`. Everything about Soulshale was read, nothing was built, run or measured, except for what the trial of its events showed (4.4, 9.2). Sections 2.4 to 2.8, the protection shared with SoulPlots, were added on the same day against Soulshale `dev` at `3ddc39295` and SoulPlots' [specification](https://github.com/hthoene/SoulPlots/blob/main/docs/specification.md).

**Marks**

| Mark | Meaning |
|---|---|
| **[A]** | Assumption or calculated figure, not measured. Section 12 lists those that matter with the package that confirms them. |
| ***Proposal*** | Not decided yet; the text says what changes if the answer is another one. |
| **[O1]** … **[O15]** | Follows from this point of the specification's section 21, seen on the original in T1. |
| **G1** …, **K1** …, **L1** … | Work packages: SoulGuard, shared library, later; **E1** in SoulEdit, **T1** trying the original, **P1** moving the shared protection. Section 10. |

## Contents

0. The plan in eleven sentences
1. Crates and modules
2. The shared parts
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
14. The interface for other plugins (L7)

---

## 0. The plan in eleven sentences

1. Three crates as in SoulEdit: a core with regions, rules and files, the commands, and a thin plugin crate that alone knows Soulshale.
2. What every plugin needs comes from the library SoulKit, a repository of its own.
3. What protects regions and plots alike, from the event to the question and from the answer to the refusal, is written once, in two crates that know no regions; they grew in this repository and are in SoulKit now.
4. All regions and settings form one unchangeable state. A question reads it without a lock; a change makes a new state that shares nearly everything with the old one.
5. Regions are found through a grid with several cell sizes, so a question touches a handful of memory places, however many regions there are.
6. There is one function that decides. Single blocks, explosions, whole areas and `/soulguard why` all go through it.
7. No answers are cached. Changes therefore count from the next action on.
8. Each handler says what wakes it: any region, a flag, a setting. Without regions and settings every handler rests, and SoulGuard does not even register as a protection plugin.
9. Region files keep the original's format, are written in the background into a new file and swapped, and are never written over when damaged.
10. A new flag, setting, command or event is one entry in one list plus its logic in one file.
11. After four starting packages four developers work side by side, each in folders of their own.

---

## 1. Crates and modules

```mermaid
flowchart TD
    plugin["soulguard (cdylib)<br/>handlers, players, files' timing, contracts"]
    commands["soulguard-commands (rlib)<br/>commands, texts"]
    core["soulguard-core (rlib)<br/>regions, flags, decision, rules, settings, storage"]
    psrv["soulkit-protect-server (rlib)<br/>handlers, waking, players, refusing"]
    prot["soulkit-protect (rlib)<br/>actions, catalog, who acts, the interface"]
    kitserver["soulkit-server (rlib)<br/>registration, texts, background work, SDK"]
    kit["soulkit (rlib)<br/>positions, command frame, configuration, messages"]
    sdk["soulshale-plugin (SDK)"]
    api["soulguard-api (rlib)<br/>functions and events for other plugins"]
    plugin --> api
    plugin --> commands --> core --> prot --> kit
    plugin --> psrv --> prot
    psrv --> kitserver --> kit
    plugin --> kitserver
    kitserver --> sdk
```

| Crate | Responsibility | Must not |
|---|---|---|
| `soulguard-core` | Everything about regions that can be decided without a server: regions, index, flags, decision, which flags permit which action, settings, file formats, import | know Soulshale, clocks or threads; `unsafe` (`forbid`) |
| `soulguard-commands` | The commands of the specification's sections 9 to 11, who may use them on which region, suggestions, answers | know Soulshale; `unsafe` (`forbid`) |
| `soulguard` | Ties the shared protection to the regions, handles the events only SoulGuard needs, loads and saves at the right time, runs the commands' results | hold a rule that could be tested without a server |
| `soulguard-api` | The functions and events for other plugins as types, with a version of its own (section 14). Other plugins depend on it | depend on another crate of SoulGuard, or hold logic; `unsafe` (`forbid`) |
| `soulkit-protect` | What counts as which action, who is behind it, the interface to a plugin's rules (2.4 to 2.6); in SoulKit | know Soulshale, regions, flags or plots; `unsafe` (`forbid`) |
| `soulkit-protect-server` | Subscribes to the events both plugins need, turns them into questions and the answers into refusals, keeps players; in SoulKit | know regions, flags or plots; depend on a crate of SoulGuard; `unsafe` (`forbid`) |

The conventions shared by all plugins (`docs/CONVENTIONS.md`, part 1, kept in SoulKit) hold.

### Modules

| `soulguard-core` | Holds |
|---|---|
| `region` | `Region`, its shape, owners and members, ids |
| `flag` | the list of flags, their values, region groups, compact sets of flags |
| `set` | `RegionSet`: all regions of a world, the grid, the table of names, changes |
| `view` | `View`: the state of all worlds with regions and settings; `asks`: whether anything in it has a say in an action; `Needs`: what they require from the other events |
| `decide` | which regions count, the decision for a block and for a box, the explanation; the interface of 2.6 for regions |
| `rule` | one file per topic: which flags each shared action asks and what regions do differently there (`blocks`, `using`, `machines`, `nature`, `explosions`, `fighting`, `spawning`, `vehicles`, `items`, `movement`); the topics only SoulGuard has (`chat`, `world`, `passing`, `entering`) |
| `blacklist` | `blacklist.txt`: reading and mending it, the table from block, item and event to the sections, how often something is noted, names of log files |
| `types` | which blocks and beings the names in lists mean: one bit per type, worked out once per list when regions are read or a flag is set, and for lists with tags again in the background after `/reload`; tags, categories of beings, old names |
| `permits` | build permissions: which one an action needs, its name, the answers kept per player |
| `kept` | which chunks stay loaded because of the flag `chunk-unload`, and which regions are too much |
| `settings` | the list of all settings and their values per world |
| `outside` | what other plugins read: the placeholders and the data of our own events, as texts |
| `store` | reading and writing `regions.yml`, backups, conflicts; `belongs`: whose the regions are |
| `import` | data of the original |

| `soulguard-commands` | Holds |
|---|---|
| `region` | one file per subcommand of `/rg` |
| `player` | `/god`, `/heal`, `/slay`, `/stack`; `whom`: which players a command is about; `Deed`: what is done to them and how it is told |
| `admin` | `/soulguard …`, `/stopfire`, `/allowfire`; `why`: the explanation as text; `running` (beside it): what works in the background |
| `access` | which world and region a command is about, and permission for it (`.own.`, `.member.`) |
| `seen` | what commands know of the server: the trait `Server`, which the plugin fills in and tests replace; the one way to change regions |
| `look` | how the parts of an answer look; `value`: flags as they are typed and shown; `similar`: names that were perhaps meant |

| `soulguard` | Holds |
|---|---|
| `protects` | the shared protection's trait for SoulGuard: the present state, bypass, what a refusal does besides, what a region wants of a player |
| `handler` | the events only SoulGuard needs, one file per topic: event in, question to the core, answer out; `Topic`: what wakes each of them |
| `needs` | wakes and rests all handlers; follows every change of the state |
| `identity` | names and permission groups of players, as regions name members |
| `bypass` | whom regions do not hold up: the permission and `/rg bypass` |
| `worlds` | names of worlds, reading and saving their files |
| `messages` | the texts of refusals, and the placeholders in texts of admins |
| `movement` | regions as the ones who are asked for steps (`Follows`, 5.2): `entry` and `exit`, greetings, farewells, titles, notices |
| `entering` | who may enter by level, permission and number of players, and where players are as far as a limit needs it |
| `contract` | SoulGuard as the one who answers other plugins (`Answers`); `placeholders` and `events` hand what `outside` of the core makes to the server |
| `deeds` | what commands do to players, each where the player is |
| `permits` | build permissions: the second rules the shared handlers ask, and the use of items |
| `kept` | sets the tickets for the chunks that stay loaded, after every change of the state that concerns them |
| `journal` | what blacklists note, worked off in the background: console, files, staff, kicking and banning |
| `source` | names, tags and numbers of the server, for blacklists and the lists of flags |
| `why` | `/soulguard why`: what is in the crosshairs, the questions about it, the answers of the core |
| `around` | the server as commands see it: players, groups, the spawn, asking SoulEdit |
| `names` | names to UUIDs and back, also of players who are offline |
| `wand` | the region wand |

What `soulkit-protect` and `soulkit-protect-server` hold is in [SoulKit's design](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#12-protecting-places), 12.2.

**Settings live in the core,** unlike in SoulEdit, because the rules read them.

**Decision: rules without a server, translation with one.** A handler could also decide by itself; that would be shorter. But then what counts as which action, the largest part of SoulGuard, could be tested only on a running server.

---

## 2. The shared parts

Two things are shared: what every plugin needs comes from SoulKit (2.1 to 2.3), what every *protecting* plugin needs from two more crates there (2.4 to 2.8).

What SoulGuard has in common with SoulEdit and later plugins comes from **SoulKit**, a repository of its own. Its [design](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md) decides on everything in it; this section only says what SoulGuard uses and what stays here.

### 2.1 What SoulGuard uses

| Part of SoulKit | In SoulGuard |
|---|---|
| `soulkit::pos`, `polygon` | `core::region`: boxes and outlines. A region covers exactly the blocks that were selected, because SoulEdit uses the same code. |
| `soulkit::config` with `settings!` | `core::settings`: field, default, reading and shipped file from one entry. A world's file is read over the server's. |
| `soulkit::files` | `core::store`: a file is written beside the old one, flushed and swapped |
| `soulkit::command`, `message` | `soulguard-commands`: descriptions, reading, suggestions, help, answers |
| `soulkit_server::Kit`, `Texts` | registration, language files, changed texts, markup and placeholders in greetings and refusals |
| `soulkit_server::Soon` | saving the regions (6.3) |
| `soulkit_server::sdk` | Soulshale's SDK and the WASM guest. SoulGuard does not name them itself. |
| `soulkit::testing` | the checks over all commands, texts and settings |

`soulguard-core` uses the library without its feature `commands`.

**What SoulGuard adds**

- `App::Own` is the present `View` and the way to change it, made once per command. So a command and its argument types see one state of all regions, and the compiler checks the type.
- `App::Effect` is an enum of what only the server can do: teleport, set a selection. The plugin crate carries it out.
- Commands whose permission depends on the region are declared with `asks_itself()` and ask in `access`. The world of `-w`, or the sender's, comes from `Call::world`. Regions are looked up in the body of the command, because an argument type does not see `-w`.
- What only SoulGuard knows about a setting stands next to `settings!`: a short list of those that exist only for the whole server or have another name in the original. A test checks that every name in it is a setting.

### 2.2 What stays in the plugins

Sessions and limits of SoulEdit (bound to history, selections and permissions; SoulGuard decides limits by permission groups), sections, masks, patterns, NBT. SoulGuard keeps little per player and only the earlier game mode on disk (5.3), so it does not need a store for players' data either.

### 2.3 Versions and order

SoulGuard names one version of SoulKit, which brings its SDK along. If SoulGuard needs a newer SDK, SoulKit gets a new version first.

**K1** builds the library and comes before G1. **K2** moves SoulEdit over, directly after K1 and before SoulEdit's next wave of commands, at the latest before the first release of either plugin. How that goes without disturbing open branches is part of the library's design. Until K2 a bug found in a copied file is fixed in both places.

### 2.4 Protection: what SoulPlots shares

SoulGuard and SoulPlots differ in one thing: **who may do what where.** Everything before that question and after its answer is the same work, from the event to the question and from the answer to the refusal, the resting of handlers, movement, effects on players, the contract. [SoulKit's design](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#12-protecting-places) says what exactly is shared (12.1).

**Not shared, although both have it,** because the rules differ and the common rest is a few lines: greetings and titles (SoulGuard compares texts, SoulPlots tells every change of plot), `blocked-cmds` (whether an alias counts), flags with their kinds and storage, bypass permissions, commands. **Only one has it:** flight, music, caps of beings, redstone, beacons, dropped blocks (SoulPlots); chat, experience, hunger, lightning, host keys, the settings of a world (SoulGuard). If the second plugin gets one of these later, it moves then.

### 2.5 Where it lives

In SoulKit's repository, as two crates of their own: `soulkit-protect` (without a server) and `soulkit-protect-server`. They have SoulKit's version and tag. Until SoulKit 0.1.17 they lay in this repository, under `crates/`, and moved with their history.

| Alternative | Why not |
|---|---|
| In SoulKit from the start | While G6 to G10 were written, nearly every change touched both sides. Two repositories would have meant a tag of SoulKit for each step and changes that cannot land together. |
| Modules inside `soulkit` and `soulkit-server` | Most plugins protect nothing; they would compile it and get its version changes. |
| A repository of its own | A third version to keep in step with SDK, SoulKit and plugin, and nothing gained over a crate in SoulKit's. |
| A plugin that both ask at run time | A second file to install, a call between plugins per event, and no generics across that border. |
| SoulPlots depends on SoulGuard's repository | One plugin's changes would hold up the other. |

### 2.6 The interface

The traits `Ground`, `Spot`, `Protects`, `Follows` and `Answers` with the rules for them are in [SoulKit's design](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#12-protecting-places), 12.3.

**How the two fill it**

| | SoulGuard | SoulPlots |
|---|---|---|
| `spot` | the regions of the box from the grid (3.2), up to 16 on the stack | the grid's arithmetic and one look per plot touched |
| `None` | no region, nothing set on the global region, no setting of the world for this action | outside every plot area |
| `may` | the flags of the action, then `build` (3.3) | road, tier of the player, then the flag of the action |
| `may` for a piston, hopper, fluid | is the place a member of the target | is it the same plot |
| `sift` | bits per set of regions (3.4); an error for the explosion's flag at its centre and for the strict creepers | flag `explosion`, then the plot it started in |
| `Why` | number of the region and of the flag | which right is missing |
| `answer` | no opinion where no region decides | the default |
| `overrule` | `soulguard.region.bypass.<world>` | `soulplots.admin.…` for this kind of action and place |
| `refused` | a hopper breaks | nothing |
| `tells`, `tell` | after `refusals.repeat-after-ms`; message and smoke | the same text after 5 seconds, another one at once; message |
| `is_same` | the same regions at both blocks | the same plot, or none |
| `place_of` | with `use-entity-origin` where the mob was created | the default |

**What SoulPlots needs besides.** Its [plan](https://github.com/hthoene/SoulPlots/blob/main/docs/architecture.md#4-the-shared-protection-is-the-interface-enough) checked the interface and asked for six points before the move, because afterwards each would be a breaking change. All are built in:

| | Requirement | Where |
|---|---|---|
| **R1** | Actions as fine as plots need them; a being with class, kind and handle | `Action`, `Being`. `Fish` and `LeaveCobwebs` came with the move |
| **R2** | How often a refusal is told is the plugin's choice | `Protects::tells`, `Follows::tells` with `Told` |
| **R3** | Whether a player is online, without a lock and from any thread | `Players::is_online` |
| **R4** | Two plugins hand effects over to each other (5.3); a world's normal game mode as the base | `effect::Word`, `movement::set_normal_mode` |
| **R5** | Movement says how; `wants` gets the player, too | `Way`, `Cause`, `Follows::wants` |
| **R6** | The contract takes from the plugin its priority and what "yes" means. SoulGuard answers "allowed" and therefore stays below the highest priority, which belongs to plugins that only ever refuse | `Contract::new`, `Yes` |

### 2.7 What it costs

**On hot paths nothing worth measuring:** the handlers are generic over the plugin and compiled into it, one search per event, the expensive questions last ([SoulKit's design](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#12-protecting-places), 12.5).

| One check, 50,000 regions, up to four here | Time **[A]** |
|---|---|
| present state, world, catalog | 0.03 µs |
| `spot` | 0.1 µs |
| `may` | 0.2 µs |
| **from the handler's first line to its answer** | **about 0.35 µs; the target is below 1 µs (S14)** |

Not contained: the call by Soulshale and, for arrows, potions and mobs, its answers to who is behind them. Measured in G2 (9.2): 0.07 µs for the call, about 1.3 µs for an event that carries an item, 0.06 to 0.09 µs for each question about a being.

*Alternative: decide by event in each plugin and share only the catalog.* That saves the interface, but leaves the larger half, some 50 events with their special cases, to be written and corrected twice.

### 2.8 How it stays general

- Each topic has one table of situations, which runs with the squares of `soulkit_protect::testing` there and with regions in `soulguard-core`, each with its own expected answers. If a package needs something the squares cannot answer sensibly, it belongs into SoulGuard.
- A wish that only one plugin has becomes a default in the trait (as `place_of`) or stays outside, never a switch in the shared code.

---

## 3. How a decision is made

This section is SoulGuard's side of the interface in 2.6: `view` and `set` are behind `Ground`, `near` behind `spot`, the deciding function behind `may`, the bits of 3.4 behind `sift`.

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
- **`State` of `soulkit-protect`** holds the pointer, the lock for writers and the order with waking handlers (4); what a `View` contains is SoulGuard's. `State::change` takes a `Follow`, whose `before` runs ahead of the swap and whose `after` runs behind it, both without a lock. A change that comes while another thread is in there is taken along by that thread; only then does it count a moment after `change` has returned.
- **Changing:** one change after the other per world, under a lock that only writers take: read the state, build the new one, swap. Two claims at the same moment are thus one after the other, and the second sees the first.
- Old states disappear by themselves when the last reader is done.

### 3.2 Finding regions

A **grid with several cell sizes**: 16, 64, 256, 1024 … blocks. A region is entered at the smallest size whose cell is at least as wide as the region, so it touches at most 4 cells. A question looks into one cell per size in use, usually two or three.

- A cell holds, for each region in it, the number of the region, its priority **and its box**. The exact test thus needs no jump to the region itself; only a hit does. Polygons test the box first, then the outline.
- Height is not part of the grid: regions above each other are rare enough for a plain test of boxes. **[A]**
- `at(block)` and `near(box)` are the two ways in. `near` collects all regions of a box once; each block of an explosion or piston is then tested only against these. A list of up to 16 regions lies on the stack, only more need memory from the heap.

*Alternatives:* a tree of boxes (R-tree) adapts better to odd shapes, but every step is a jump through memory and changing it without copying is more code. Lists per chunk are the fastest to read, but one region of 10,000 × 10,000 blocks would stand in 390,000 of them.

**Changing one region among 50,000** must not copy everything. Regions lie in blocks of 64, cells and names in 1,024 parts by their hash. A change copies the blocks and parts it touches and the short lists that point to them: 9 µs for a flag, 30 µs for a new region. A changed flag does not touch the grid at all.

### 3.3 Deciding

The function follows section 4 of the specification literally:

1. World closed: refused. No region here and nothing set on the global region: permitted.
2. Add the parents, also those that do not lie here (below), and order all by priority, insertion sort on the stack.
3. For each flag of the action: find its value level by level.
4. No flag decided: the `build` answer.
5. Refused, and the subject is a player: only now ask for bypass and, for `pvp`, other plugins.

What makes it quick:

- **Flags as bits.** Each region has one set of flags: bits for "is set" and "is deny" (256 places, about 100 used today), and a short sorted list for region groups other than the default and for values that are no state. Whether a region says anything about `chest-access` is one bit test. Equal sets are stored once.
- **What nobody uses is not asked.** A world counts for each flag how many regions set it. If it is none, step 3 skips the flag; in most worlds only `build` remains.
- **Parents are walked, not copied into the child.** A thousand plots often share one template; if each held the inherited flags, one change of the template would rebuild all of them. A step to a parent costs a few ns **[A]**, and chains are short.
- **Membership:** UUIDs in a sorted list, a single owner stored in the region itself. Names and permission groups are looked up only if a region at this place has any; for them the plugin crate gives the core an `Identity`.
- **The explanation** is the same function with something that writes down its steps; everybody else passes nothing, which the compiler removes.
- **Permissions are asked last.** `soulguard.region.bypass.<world>` is only asked when the answer would be "no". Whoever may build costs no permission question, and no permission is cached, so a change by a permission plugin counts at once.

**A place as subject** (piston, fluid, hopper): its regions come from the same search. For the usual case, source and target in the same regions, the answer is "permitted" as soon as both lists are equal, no flag of the action is used and no parent from elsewhere stands above its children: a place in the child does not belong to such a parent [O15].

**Nature** (leaves, snow, spreading): only the flags are asked, never `build`.

**Parents in step 2 [O14]:** a parent counts with its own priority, wherever it lies. The list for the decision holds number, priority and one mark for each region found and for all their parents: whether a child with the same or a higher priority covers it. Whoever is marked is passed over, because everything it says is found by the walk from the child upwards. The marks are made once, before the first flag, by one walk up from each region found. Only the `build` answer looks again at a marked parent, in worlds that use `passthrough`: a child with `passthrough allow` does not cover it. So a region without a parent costs nothing more, one with a parent a comparison of priorities per step. The list depends on nothing but the regions found; "same regions, same answer" (3.4) stays true.

**Groups in step 3 [O5], [O6], [O14]:** the group of a flag is asked of the region whose turn it is, also if the flag comes from one of its parents. There is no search for children in which the subject might be a member.

An event of nature has no subject and counts as non-member.

### 3.4 Many blocks at once

Subject and action are the same for all blocks of an explosion or an area. So the answer depends only on **which** of the nearby regions contain the block. `near(box)` numbers its regions; a block becomes a set of bits; for each set that occurs the decision runs once.

| | How |
|---|---|
| **Piston** | `near` around the piston and all moved blocks, then old and new place of each |
| **Explosion** | `near` around all blocks, then a bit set per block and a look into the answers so far |
| **`may_area`** | The box is cut at the lower and upper ends of the regions along y and z; within such a slice every row looks the same, so the runs along x are found once and filled into all rows as whole words. Polygons add their edges row by row. |
| `may_area` without bits | No region touches the box: "abstain" at once. One set of regions covers all of it: one decision. Otherwise "mixed", unless all answers are equal |

More than 64 regions in one box: each block is decided on its own, without bits. `may_area` asks for breaking and placing apart, as agreed; these are two calls and two decisions per set of regions.

**Decision: one deciding function for all.** Working with whole bit sets per region would be a little faster for areas, but would be a second version of the rules that has to agree with the first in every special case.

**No cache.** The original keeps answers for one or two seconds. Our question costs less than keeping and checking a stored answer would, and nothing has to be thrown away when something changes. If a benchmark shows otherwise, the place for one is `decide`, and only there.

### 3.5 Threads

- The plugin is `concurrent`: worlds call it at the same time, protection questions come from any thread.
- Handlers of blocks, machines and nature read the `View` and nothing else.
- What is written on hot paths belongs to one player and is only touched by the world the player is in (5).
- No lock of ours is held during a call into the server.

### 3.6 Memory

Speed goes first: the boxes in the cells cost 60 bytes per region and save a jump through memory per test.

| 50,000 regions with one owner and three flags, measured | Bytes per region |
|---|---|
| Flags in ten different sets, which are stored once each | 328, together 16 MB |
| Each region greets with a text of its own, so no set is shared | 560, together 28 MB |

Sets are shared when a file is read. A set that is changed later stands alone until the next start.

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

- **Handlers are shared or SoulGuard's own** (2.4). Both have topics of the same form; what wakes them is SoulGuard's matter in either case.
- **A handler wakes for the actions it asks for** (`Topic::actions`), as soon as `World::asks` says for one of them that something has a say in it: any protecting region if the rule asks `build`, a region with one of the rule's flags, or a setting that forbids the action (`rule::forbidden`). Rule, setting and waking thus stand in one place, and a new handler needs no line anywhere else. Example: the handler for leaves wakes for the flag `leaf-decay` or the setting `dynamics.disable-leaf-decay` and for nothing else. The handler for fluids needs `high-frequency-flags` **and** a flag for fluids or `protect-against-liquid-flow`.
- **Which flags are in use** is counted along with every change. SoulGuard's `Handlers` is the `Follow` of the state (3.1) and answers the shared `wake` for each topic. That one compares the answers with what is awake, calls `set_armed` for the difference and names it in the log at the level `debug`.
- **Order:** wake first, then swap in the new state; for resting the other way round. So no action slips through between the two. One thread at a time does the switching; if another one has a new wish meanwhile, the first repeats until wish and state agree. No lock is held during the calls.
- **The protection contract rests, too.** SoulEdit asks per block as soon as any protection plugin is registered. SoulGuard therefore registers with the first protecting region and leaves with the last.
- A handler can still be called for a world without regions, because Soulshale rests kinds of events and not worlds. It then ends after looking at the world's entry, some 10 ns **[A]** plus the call itself (70 ns, for hoppers 1.3 µs).
- **Few handlers per kind.** A resting handler is still called while another one of its kind is awake (30 ns each). So topics with a frequent kind share one handler. Separate ones are right where the kind is rare or the other topic hardly ever in use: ENTITY_CHANGE_BLOCK for burning players, falling blocks and `no-physics-…`; BLOCK_FLUID_FLOW and BLOCK_FORM a second time for the lists `lava-spread-blocks` and `snow-fall-blocks`.
- **Failing safely:** a handler that panics counts as refused in Soulshale. On top of that the documentation advises to name SoulGuard under `plugins.required`, so that nobody but operators joins while it does not run.

### 4.1 Which handlers

| Topic | Events | Awake with | Package | Open |
|---|---|---|---|---|
| Blocks by players | BLOCK_BREAK, BLOCK_PLACE, PLAYER_BUCKET, BLOCK_FERTILIZE; CAULDRON_LEVEL_CHANGE and ENTITY_CHANGE_BLOCK for a burning player | a protecting region | G7 | names only one block, the half clicked or placed |
| Using | PLAYER_INTERACT, PLAYER_INTERACT_ENTITY, INVENTORY_OPEN for riders, LECTERN_TAKE, PLAYER_ITEM_FRAME_CHANGE, GAMEPLAY_ACTION for hanging things and placed beings, ENTITY_PLACE also for cushions | a protecting region | G7 | the client uses the item in its hand on its own after a refused click |
| Spawn eggs on fluids | ENTITY_SPAWN | a protecting region with `strict.spawn-eggs-on-fluids` | G7 | names no player: the one whose click with an egg came just before on the same thread |
| Copying a block | PLAYER_PICK_BLOCK | never in SoulGuard, nobody can forbid it | G7 | |
| Pistons | BLOCK_PISTON | a protecting region, `pistons` | G8 | what a sticky piston pulls is asked like what is pushed |
| Hoppers, droppers and crafters at containers | INVENTORY_MOVE_ITEM, CRAFTER_CRAFT | a protecting region, not with `ignore-hopper-item-move-events` | G8 | a hopper minecart that pulls is an unknown subject **[O11]**; the event says whether the source pushes or the target pulls, and the one that acts is asked; refused, it comes again every 8 ticks unless the hopper breaks |
| Hoppers taking up items | INVENTORY_PICKUP_ITEM | a protecting region with `strict.hoppers-taking-items` | G8 | an item that has fallen into the hopper lies at the hopper's own place |
| Copper golems | INVENTORY_MOVE_ITEM | a protecting region with `strict.copper-golems` | G8 | the golem's `ORIGIN` is the subject; refused, it goes on to the next chest |
| Jukeboxes under a chest | INVENTORY_MOVE_ITEM | a protecting region with `strict.jukeboxes` | G8 | the jukebox is the subject, for both discs; without the setting it is told apart from a hopper only where a hopper would be refused |
| Dragon eggs that jump | BLOCK_FLUID_FLOW | a protecting region with `strict.dragon-eggs` | G8 | the place it lay at is the subject |
| Sponges | SPONGE_ABSORB | a protecting region with `strict.sponges` | G8 | |
| Dispensers, falling blocks | BLOCK_DISPENSE, BLOCK_DISPENSE_ARMOR, BLOCK_SHEAR_ENTITY, ENTITY_CHANGE_BLOCK | a protecting region; for blocks that shall not fall `no-physics-gravel`, `no-physics-sand` | G8 | what a dispenser does to the block in front of it is asked at BLOCK_DISPENSE, what it does to a being at the other two; a refused landing needs the item dropped by the handler |
| Fluids | BLOCK_FLUID_FLOW | `high-frequency-flags` with a flag or `protect-against-liquid-flow`; `disable-water-damage-blocks`, `lava-spread-blocks` | G8 | |
| Fire | BLOCK_IGNITE, BLOCK_SPREAD, BLOCK_BURN | a protecting region for players' lighters; otherwise as fluids | G8 | the source is named to the policy; one spread comes as BLOCK_IGNITE and BLOCK_SPREAD, only the first is asked |
| Growth and weathering | BLOCK_GROW, BLOCK_SPREAD, BLOCK_FORM, BLOCK_FADE, LEAVES_DECAY, MOISTURE_CHANGE; ENTITY_BLOCK_FORM for snow golems and ice underfoot | its flag or its setting in `dynamics`; `snow-fall-blocks`; ice underfoot a protecting region | G8 | BLOCK_GROW names the stem of a melon or pumpkin, the others no source; weathering copper is BLOCK_FORM, so `copper-fade` belongs there; sculk comes as BLOCK_SPREAD, SCULK_BLOOM before it is not needed |
| Trees, bone meal | GROWTH_BLOCKS | a protecting region | L4 | names all blocks before the first one changes; each is asked and left out if refused. First the box around them, so a tree far from regions costs little. A dispenser is not named, its front block counts as the subject. STRUCTURE_GROW is not needed |
| Explosions | ENTITY_EXPLODE | a protecting region, an explosion flag or setting | G9 | comes before the damage and before the blocks break, so the shared part remembers the last 64 explosions with whoever is behind them, for the damage that follows; a creeper destroys nothing if one of its blocks lies under `creeper-explosion deny`; fires of an explosion come one by one as BLOCK_IGNITE afterwards and are asked with what is remembered; the dragon comes as an explosion without a radius and is not remembered |
| Fighting | PLAYER_ATTACK_ENTITY for spears, ENTITY_DAMAGE, VEHICLE_DAMAGE, ENTITY_COMBUST, PLAYER_FISH, POTION_SPLASH, AREA_EFFECT_CLOUD_APPLY, GAMEPLAY_ACTION for frames and lingering potions | a protecting region, a flag about fighting, `disable-mob-damage` | G9 | attacker asked at the victim's place and at their own; a spear pushes and unseats also whom it does not hurt, so each of its targets is asked before the hit, and the damage that follows is not asked again |
| Pushing | KNOCKBACK of explosions and maces; ENTITY_TRANSFORM by lightning | a protecting region | G9 | asked as hurting the being, for whoever is behind it; players an explosion does not hurt are a question of their own (`PushByBlast`); what a hit pushes is asked with the hit |
| Shooting at blocks | PROJECTILE_HIT, GAMEPLAY_ACTION for arrows on plates | a protecting region | G9 | TNT is asked for here and not at TNT_PRIME, which does not name an arrow without a shooter |
| What does not hurt players **(own)** | PLAYER_ATTACK_ENTITY for spears, ENTITY_DAMAGE, ENTITY_COMBUST, PLAYER_DEATH, PLAYER_JOIN | `invincible`, `godmode`, `fall-damage`, `lightning-damage`, a setting of `player-damage`, `anti-wolf-dumbness`, `auto-invincible` | G9 | |
| Appearing and mobs | PRE_CREATURE_SPAWN, ENTITY_SPAWN, ENTITY_CHANGE_BLOCK; own: LIGHTNING_STRIKE, ENTITY_TRANSFORM, VEHICLE_ENTER of mobs | its flag or setting; ENTITY_CHANGE_BLOCK also a protecting region | G9 | NATURAL and SPAWNER are asked before the being exists, the other reasons at ENTITY_SPAWN |
| Vehicles | VEHICLE_ENTITY_COLLISION, VEHICLE_MOVE for empty ones | `strict.pushing-vehicles`; never in SoulGuard, whose minecarts may roll | G9 | placing and mounting belong to "Using", hitting to "Fighting" |
| Portals | PORTAL_CREATE; BLOCK_IGNITE right before it for one lit by hand; ENTITY_PORTAL_ENTER | a protecting region with `nether-portal-protection`, `nether-portals`; the last one only with `extra-flags.nether-portals-also-using` | G9 | PORTAL_CREATE names the traveller, but nobody for a portal lit by hand, so whoever has just lit the fire counts; the End's exit portal is one of the kind `END` with blocks `end_portal`, asked only with `block-enderdragon-portal-creation`; ENTITY_PORTAL_ENTER comes in every tick |
| Movement | PLAYERS_MOVED | any flag of the specification's sections 7.5 and 7.6 that acts on entering, and the extra flags for commands, teleports, sounds, flying, speeds, gliding, effects, `hide-players`, `disable-completely` and `chambered-enderpearl` | G10 | riders come with PLAYERS_CARRIED |
| Effects | ENTITY_POTION_EFFECT | `give-effects`, `blocked-effects` | G10 | milk that finds no effect is not told |
| Gliding **(own)** | ENTITY_TOGGLE, PLAYERS_MOVED | `glide` | G10 | with `force` one event per tick for whoever glides without elytra |
| Hiding **(own)** | PLAYER_JOIN | `hide-players` | G10 | before others hear of whoever joins; everything else comes with "Movement" |
| Appearing **(own)** | PLAYER_SPAWN_LOCATION; PLAYER_RESPAWN_LOCATION | `join-location`; `spawn`, `respawn-location` | G10 | the first comes before the player is online, so the groups come from the login |
| Refusing a step | PLAYER_MOVE, PLAYER_TELEPORT, VEHICLE_ENTER, VEHICLE_STEER, PLAYERS_CARRIED, PLAYER_BED_ENTER | `entry`, `exit`; teleports also `enderpearl`, `chorus-fruit-teleport` | G10 | every step inside, too **[O3]**; PLAYERS_CARRIED comes after the step and cannot be refused, VEHICLE_STEER before it |
| Items, experience, health | ENTITY_PICKUP_ITEM, PLAYER_PICKUP_ARROW, PLAYER_DROP_ITEM, ENTITY_DROPS, FURNACE_EXTRACT, BLOCK_EXP, ENTITY_SPAWN, ENTITY_REGAIN_HEALTH, ENTITY_EXHAUSTION | its flag or setting | G10 | BLOCK_EXP names the block for grindstones, broken furnaces and results a number key takes; experience from breeding, trading and blocks broken without a player: the orb is refused at ENTITY_SPAWN by its `XP_ORB_REASON`; without `reward_exp` of PLAYER_TRADE a villager would never reach the next level |
| Items and workstations of lists **(own)** | PLAYER_DROP_ITEM, ENTITY_PICKUP_ITEM, PLAYER_PICKUP_ARROW, PLAYER_INTERACT, PLAYER_ATTACK_ENTITY, GAMEPLAY_ACTION, PLAYER_LAUNCH_PROJECTILE, ENTITY_RESURRECT, INVENTORY_OPEN, CRAFT_ITEM, BLOCK_PLACE | its extra flag; the last one only with `extra-flags.permit-workbenches-also-placing` | G10 | CRAFT_ITEM names the menu, since beta.40; the jab of a spear is refused as a whole with GAMEPLAY_ACTION `PIERCING_ATTACK` |
| Commands and chat | PLAYER_COMMAND, PLAYER_CHAT | its flag; PLAYER_COMMAND also with `block-in-game-op-command` | G10 | |
| Settings of a world | ITEM_DAMAGE, ENTITY_AIR_CHANGE, ENTITY_POTION_EFFECT, PLAYER_ITEM_CONSUME, PLAYER_INTERACT, ENTITY_SHOOT_BOW, BLOCK_DISPENSE, ENTITY_INTERACT, WEATHER_CHANGE, LIGHTNING_STRIKE, BLOCK_IGNITE, ENTITY_TRANSFORM, CREEPER_POWER | its setting; ITEM_DAMAGE also `item-durability` | G11 | conduits are reported as beacons; trampled turtle eggs have an event since beta.39 |
| Ladders and portals **(own)** | BLOCK_DESTROY; BLOCK_BREAK for ladders | `vine-like-rope-ladders`, `allow-portal-anywhere` | L9 | not BLOCK_PHYSICS, which comes far more often. The game asks a ladder only when its wall changes, so those below a ladder that goes are looked at once afterwards, from top to bottom; one gone without either event is missed |
| `/stoplag` **(own)** | BLOCK_PHYSICS, BLOCK_FLUID_FLOW, ENTITY_SPAWN, ENTITIES_LOAD | as long as it holds | L9 | up to beta.38 BLOCK_PHYSICS says nothing of blocks that change their own shape, such as fences and torches |
| Operator security | PLAYER_JOIN, PLAYER_COMMAND | its setting | G11 | |
| Always awake | PLAYER_JOIN, PLAYER_LEAVE, PLAYER_LOGIN (only with host keys), WORLD_INIT, WORLD_LOAD, WORLD_UNLOAD | rare events | G6 | |

**A handler that rests is still called** as long as another one of the same event is awake, also one of another plugin: resting only saves the server the event. So each handler asks its flag or setting itself.

**A click is decided once, when it begins** (PLAYER_INTERACT, PLAYER_INTERACT_ENTITY). BLOCK_DAMAGE, SIGN_CHANGE, PLAYER_HARVEST_BLOCK, PLAYER_SHEAR_BLOCK, CAULDRON_LEVEL_CHANGE by hand, NOTE_PLAY, LECTERN_INSERT, PLAYER_SPAWN_CHANGE and ARMOR_STAND_MANIPULATE follow such a click, so they would only ask the same again and have no handler; PLAYER_BED_ENTER has one for `entry` alone (5.2). Asked later are only things whose place or item the click does not tell: blocks, fluids, frames, boats, bone meal. A dragon egg is decided at the left click, since it jumps before anything else is reported.

**The region wand** has a handler of its own before the protection; it looks at right clicks on blocks only and never rests, because it also answers where no region is.

**Shared** (2.4) are the rows from "Blocks by players" to "Refusing a step", except LIGHTNING_STRIKE and ENTITY_TRANSFORM, and of the items picking up and dropping. SoulGuard's own are the rest: experience and health, commands and chat, settings of a world, worlds, host keys and operator security. Joining and leaving belong to the shared table of players.

**A server with one region** wakes about 35 handlers, among them pistons, hoppers and damage. That is the usual state, so the cost per question matters more than the resting.

**Priority:** all protecting handlers decide early (`Priority::LOW`) and skip events that are already cancelled; so later plugins, such as loggers, see the outcome **[A]**. Handlers that only react (messages, drops of a broken hopper) run late.

### 4.2 The catalog

Which block is a door, a container or a crafting table is data, not code: the shared `catalog` names for each `Action` its blocks, preferably by Minecraft's tags, and with a property where only some states react, as in `campfire[lit=true]`. At the start and after a reload of data packs it becomes three bytes per block state (about 110 KB) and a few small tables:

| Table | Says | Example |
|---|---|---|
| **blocks**, by state | what a right click, a click with a certain item, a left click and a step are; which tools make another block of it; where the other half of a door, bed, tall plant or double chest is, so BLOCK_BREAK and BLOCK_PLACE, which name one half, ask for both; for chests the other half is a question of its own (`JoinChest`, `SplitChest`), because it stays | a lectern with a book is `Operate`, one without a book and a book in the hand `PutBook` |
| **nature**, by state | what it is when a block appears, vanishes or flows; whether something falls through it | ice that appears is `FreezeWater`, ice that vanishes `MeltIce` |
| **machines**, by state | dispenser, dropper, hopper, crafter, and which block is in front of it | a hopper facing east |
| **dispensed**, by item | what a dispenser does with it to the block in front of it; nothing for what it only drops or shoots | a water bucket is `Place`, an empty one `Break` |
| **hands** (`Held`), by item | what the item does to blocks and beings | flint and steel is a `Lighter`, a hoe on dirt is `Rework` |
| **beings** (`Kind`), by type | what a click on it and placing it are | a horse is `Mount`, while sneaking `OpenContainer` |

What strips, waxes and scrapes is not listed at all: Minecraft's names tell it (`oak_log` and `stripped_oak_log`), so new woods and metals need no work. A player who sneaks with something in a hand uses only the item and not the block; the server is asked about that only where it matters. Blocks, items, beings and tags the server does not know are named on the console.

**What an action asks is SoulGuard's:** `core::rule` gives for each `Action` a short list of questions, each with its flags (`+` and commas in section 5 of the specification) **[O4]**: most have one, `Rework` has three, and an empty list means "always permitted", as for crafting tables. It is a constant table made from the one `match` of 2.6.

### 4.3 Refusing and telling

A rule permits, or refuses with the region and the flag (`Why`, two numbers). The shared `refuse` turns that into cancelling, giving back and sending again, and calls SoulGuard for message and particles as often as `tells` permits (R2): by default at most once every half second per player, for silent actions never. The text of a refusal is only put together when it is sent.

SoulGuard's text comes from the first place that refuses: its `deny-message`, or our own, a bold red word and the rest grey. `refusals.show` puts it above the hotbar or switches it off, `refusals.repeat-after-ms` is the interval, `use-particle-effects` the smoke; each can differ in one world. `%what%` in a `deny-message` is in the player's language, although the text around it has only one. It has words of its own, the keys that end in `.alone`: in a language such as German those of our sentences have to contain the "not". They are only looked up when such a text is sent.

Groups are asked only where a region names one, and remembered per player until the group service reports a change. Without such a service nothing is remembered, because one that comes later need not report itself.

### 4.4 What the events say

Seen in the trial (9.2) with a plugin that wrote down every event, on Soulshale `v0.1.0-beta.37` and the build `dev-20261223-1200`, with test players on a flat world. Both builds agree unless the last column says otherwise. "Nobody" means that the event has a field for a player or being and it is empty; `→` is the order in which events arrive.

**What handlers have to know first**

1. **An event names one block.** The other half of a door, bed, tall plant or chest is never named with it; the shared part finds it. When the other half breaks along, that comes as BLOCK_DESTROY, which names nobody.
2. **A dispenser is asked once,** at BLOCK_DISPENSE with the block in front of it. It comes before every effect, and refusing it keeps the item in each case tried. Later events for the same shot are incomplete, and refusing them loses items.
3. **Right clicks on blocks are decided at PLAYER_INTERACT.** For doors, levers, pots, stripping, waxing and most others nothing follows. Using an item without a block (`USE_ITEM`) names no place: buckets, boats and lily pads are decided at PLAYER_BUCKET, ENTITY_PLACE and BLOCK_PLACE.
4. **Nature names its source.** Fluids, pistons, falling blocks, fire, grass, vines and sculk come with the place they start from; what grows by BLOCK_GROW does not, so a melon or pumpkin beside its stem has none. SoulGuard's flags need only the target, `strict.spreading` and SoulPlots the source.
5. **Shooter, attacker and igniter are fields of the event** and cost nothing, except at an explosion of TNT: there the igniter stands only in the being's NBT (3 to 7 µs), as does the owner of what was shot and of a tame animal. `behind.rs` reads it, and only where a region has a say.
6. **One handler per kind of event.** As soon as one handler of a kind is awake, Soulshale also calls the resting ones of this kind.

**Blocks and players**

| Event | What, on what | By whom | From where | At which places | Note |
|---|---|---|---|---|---|
| BLOCK_PLACE | new state; a second chest already as half of a double chest, a slab in water as waterlogged | player | block clicked (`against`) | one block: lower half, foot of a bed | Refused: the client gets block and inventory again, nothing is lost. A bucket of powder snow arrives here, not as PLAYER_BUCKET. |
| BLOCK_DAMAGE → BLOCK_BREAK | old state | player | | the half clicked | The rest of door, bed or kelp follows as BLOCK_DESTROY with nobody. Refused: the client gets the block again. A dragon egg has jumped before BLOCK_DAMAGE: refuse it at the left click. |
| PLAYER_INTERACT | block with state, item, hand; `USE_ON_BLOCK`, `LEFT_CLICK_BLOCK`, `USE_ITEM`, `PHYSICAL` (plate, trampling) | player | | the half clicked; `USE_ITEM`: none | Before everything else. The client sends the use of the item apart: whoever is refused at a chest still eats the bread in the hand. |
| PLAYER_BUCKET | fill or empty, item | player | block clicked | block of the fluid | |
| INVENTORY_OPEN | kind of menu | player | | half clicked; none for minecarts, boats and villagers | For those PLAYER_INTERACT_ENTITY comes first. |
| PLAYER_SPAWN_CHANGE → PLAYER_BED_ENTER | bed | player | | the head, also after a click on the foot | |
| BLOCK_FERTILIZE → STRUCTURE_GROW → GROWTH_BLOCKS | bone meal; the sapling; all blocks with their new states | player, or nobody for a dispenser and by itself | | the first two: one block | Refused: a player keeps the bone meal, a dispenser uses it up. With single blocks left out it is used up. |
| NOTE_PLAY, PLAYER_HARVEST_BLOCK, PLAYER_SHEAR_BLOCK, CAULDRON_LEVEL_CHANGE, LECTERN_INSERT, CAMPFIRE_START, SIGN_CHANGE | after PLAYER_INTERACT | player | | the block | CAULDRON_LEVEL_CHANGE also for rain, with nobody |
| ENTITY_PLACE → VEHICLE_CREATE → ENTITY_SPAWN | boat, minecart, armour stand, crystal | player in the first two | block clicked with its side; for a boat the block or water below it | place of the being | Item frame and lead on a fence: HANGING_PLACE. A spawn egg names no player after PLAYER_INTERACT, aimed at a fluid not even a place. Cushion: neither, only PLAYER_INTERACT and ENTITY_SPAWN. |
| ENTITY_CHANGE_BLOCK by a player | trampled farmland | player | | the block | `dev` also for waxing, scraping, stripping, tilling, paths, composter: after PLAYER_INTERACT, so a second question that can be skipped |

**Machines**

| Event | What, on what | By whom | From where | At which places | Note |
|---|---|---|---|---|---|
| BLOCK_PISTON | direction, lists of moved and broken blocks | the piston | old places | old places; new ones by the direction | Up to beta.38 the list is empty when a sticky piston pulls. Of a door only one half is among the broken ones. |
| INVENTORY_MOVE_ITEM | one item | `minecart` for a hopper minecart, otherwise not named | centre of the source, or place of the minecart or boat | centre of the target | Of a double chest always the half `type=right`, also for copper. `pushed` says whether the source acts or the target. Refused: nothing moves, and the event comes again after the hopper's cooldown of 8 ticks (up to beta.38 in every tick); the handler may destroy the hopper in the same call, its contents drop. |
| INVENTORY_PICKUP_ITEM | item lying about | as above | the item | the hopper | |
| BLOCK_PRE_DISPENSE → BLOCK_DISPENSE | item, state with direction | the dispenser | dispenser | block in front | For fluids, fire, shulker boxes, honeycomb, shears at a hive and glowstone at an anchor nothing else follows. |
| after it: TNT_PRIME, VEHICLE_CREATE, ENTITY_SPAWN, BLOCK_FERTILIZE, BLOCK_SHEAR_ENTITY, BLOCK_DISPENSE_ARMOR | TNT, boat and minecart, being, bone meal, sheep, armour | nobody; TNT_PRIME with cause and place of the dispenser | | | Refusing these keeps TNT, boats, minecarts and bone meal, but loses armour stands and arrows when ENTITY_SPAWN is refused, and throws armour out. |
| ENTITY_SPAWN → PROJECTILE_LAUNCH from a dispenser | arrow, splash and lingering potion; since beta.39 PROJECTILE_LAUNCH also for snowballs, eggs, fire charges, wind charges, fireworks and bottles of experience | nobody | place of launch | | Up to beta.38 the later ones had neither event nor `ORIGIN`. |
| CRAFTER_CRAFT | recipe, result | the crafter | crafter | | A result put into a container gives INVENTORY_MOVE_ITEM as well; refused there it would drop, so the craft itself is refused. |
| Dropper into a container | BLOCK_DISPENSE → INVENTORY_MOVE_ITEM | the dropper | dropper | container | |
| ENTITY_CHANGE_BLOCK of a falling block | start: `air`; landing: the block | falling block | its `ORIGIN` is the place it fell from | where it starts or lands | **Refusing the landing destroys the block without an item.** The handler can drop the item itself in the same call. |

**Fluids, fire, growth**

| Event | What, on what | By whom | From where | At which places | Note |
|---|---|---|---|---|---|
| BLOCK_FLUID_FLOW | old and new state, each step | the fluid | source block | target | also washing away blocks and new sources; drying up is FLUID_LEVEL_CHANGE |
| BLOCK_FORM | stone, cobblestone, obsidian, concrete, snow, ice, **copper that weathers** | nobody | not named | the block; of a copper door the lower half | waxing and scraping by a player: only PLAYER_INTERACT |
| BLOCK_IGNITE → BLOCK_PLACE | fire by flint and steel | player | | fire | one action, two events; a fire charge only the first, with cause `FIREBALL`; candle and campfire likewise |
| BLOCK_IGNITE | cause `LAVA` | nobody | the lava (since beta.39) | fire | |
| BLOCK_IGNITE → BLOCK_SPREAD | cause `SPREAD` | nobody | the burning block (since beta.39) | new fire | two events for one spread |
| BLOCK_BURN | the block burnt | nobody | the fire (since beta.39) | the block | TNT: TNT_PRIME with cause `FIRE` follows |
| BLOCK_GROW | wheat, cane, cactus, pumpkin | nobody | not named | new or changed block | |
| BLOCK_SPREAD | grass, mycelium, vines, bamboo, chorus, amethyst, sculk (SCULK_BLOOM at the catalyst first) | nobody | the block it spreads from (since beta.39) | target | |
| BLOCK_FADE, MOISTURE_CHANGE, LEAVES_DECAY | ice, snow, fire, grass, farmland, leaves | nobody | | the block | |
| ENTITY_BLOCK_FORM | snow by a snow golem | the being, readable during the event since beta.39 | | the block | |
| SPONGE_ABSORB | list of blocks | nobody | sponge | list | |

**Fighting, explosions, beings**

| Event | What, on what | By whom | From where | At which places | Note |
|---|---|---|---|---|---|
| ENTITY_SPAWN → PROJECTILE_LAUNCH → PROJECTILE_HIT | arrow, trident, snowball, egg, potion, pearl, wind charge | `shooter`: player or mob | place of the shooter or `ORIGIN` | being hit, or block with state and side | Refused hit: it flies on. A chorus flower breaks before PROJECTILE_HIT, with BLOCK_DESTROY and nobody; `dev` adds ENTITY_CHANGE_BLOCK for pots and TNT. |
| PLAYER_ATTACK_ENTITY → ENTITY_DAMAGE | being, kind and amount of damage | `attacker`: player, mob or shooter; `direct`: arrow, crystal, itself | place of the attacker | being | Arrows, potions, clouds, wind charges and explosions too: the shooter is the attacker, also for TNT a player lit. ENTITY_COMBUST names the arrow, not its shooter. |
| POTION_SPLASH, AREA_EFFECT_CLOUD_APPLY | beings reached | `shooter` | | each being | |
| PLAYER_FISH `CAUGHT_ENTITY` | hook, being | player | | being | when reeling in |
| PLAYER_ITEM_FRAME_CHANGE, HANGING_BREAK, ARMOR_STAND_MANIPULATE, LEASH_ENTITY, UNLEASH_ENTITY, SHEAR_ENTITY, BUCKET_ENTITY, NAME_ENTITY, ENTITY_TAME | after PLAYER_INTERACT_ENTITY or the hit | player | | being | Dyeing a sheep, milking and trading: only PLAYER_INTERACT_ENTITY |
| VEHICLE_DAMAGE → VEHICLE_DESTROY | boat, minecart | `attacker`: player, also for arrows | | vehicle | |
| TNT_PRIME → ENTITY_SPAWN | the TNT | `entity`: the player for flint and flaming arrows; nobody for redstone, fire and **TNT lit by TNT** | | the TNT | `parent` of the spawned TNT is the player |
| EXPLOSION_PRIME → ENTITY_EXPLODE | all blocks | the TNT, creeper, crystal, skull, fireball; not who lit it | centre | list | Bed and anchor: no being, but place and state of the block. Wind charges: list of blocks although none breaks, `flags` 0; levers, trapdoors and pushed beings have no event of their own, and refusing ENTITY_EXPLODE keeps them as they are. A creeper lit by a player: CREEPER_IGNITE without the player. |
| ENTITY_CHANGE_BLOCK of a mob | sheep, rabbit, silverfish, cow on farmland, wither (one per block), zombie at a door | the mob, with place and `ORIGIN` | | the block | door: only the upper half |
| PRE_CREATURE_SPAWN → ENTITY_SPAWN | kind, reason `NATURAL` or `SPAWNER` | the spawner's block, or nobody | spawner | place | |
| ENTITY_SPAWN, other reasons | `DISPENSER`, `SPAWN_ITEM_USE`, `BREEDING`, `TRIGGERED` (golem, slime, silverfish), `BUCKET`, `COMMAND` | `parent`: mother, or the being an egg was used on; otherwise nobody | | place | |
| PLAYER_DROP_ITEM → ENTITY_SPAWN; ENTITY_PICKUP_ITEM | item | player | | the item | |
| LIGHTNING_STRIKE; ENTITY_TRANSFORM, CREEPER_POWER | bolt; pig, creeper struck | nobody | | place or being | CREEPER_POWER comes each tick while the bolt lasts |

**Movement**

| Event | When | Positions | Note |
|---|---|---|---|
| PLAYER_MOVE | each packet on foot, also turning | last and next | refusing puts the player back |
| PLAYERS_MOVED | once per tick and world | first and last of the tick | not while riding |
| PLAYER_TELEPORT | before command, ender pearl, both portals, getting off (`DISMOUNT`) and, since beta.40, chorus fruit (`CONSUMABLE`) | both | refusing works |
| PLAYER_CHANGE_WORLD | after the teleport | new place | death: PLAYER_RESPAWN and no teleport |
| ENTITY_PORTAL_ENTER → ENTITY_PORTAL_READY → ENTITY_PORTAL → PORTAL_CREATE → PLAYER_TELEPORT | through a portal, the first each tick | portal block; the target from ENTITY_PORTAL on | PORTAL_CREATE names the traveller. A portal lit by hand: BLOCK_IGNITE and BLOCK_PLACE with the player, then PORTAL_CREATE with nobody |
| VEHICLE_ENTER, VEHICLE_EXIT | getting on, all mounts | mount | refusing to get on works |
| VEHICLE_MOVE | **after** each step of a boat or minecart, with and without riders | both | **cannot be refused.** An empty one that rolls over a border arrives here |
| Living mounts | | | no event with the rider's or the mount's old and new place; ENTITY_MOVE gives the same place twice and does not come for each step |

**Tried later** (G9, beta.38, both builds, `scripts/fights.py`):

| What | Seen |
|---|---|
| Explosion | ENTITY_EXPLODE, then ENTITY_DAMAGE and VEHICLE_DAMAGE of all beings, then the blocks break. A byte 0 in `destroy` keeps a block. The flag for fire cannot be asked block by block, so it is taken away if a block stays. |
| Enderman with a block, ravager in leaves | ENTITY_CHANGE_BLOCK for each block, refusing works |
| Trial spawner | ENTITY_SPAWN with the reason `TRIAL_SPAWNER`, no PRE_CREATURE_SPAWN |
| Wind charge at doors | the doors are in the list of ENTITY_EXPLODE and are left out one by one |
| Arrow of a dispenser or a command | `shooter` empty, `ORIGIN` is the place of launch |
| Arrow at a frame | ENTITY_DAMAGE, then HANGING_BREAK; refusing the first is enough |
| Cushion that is hit | only ENTITY_DAMAGE |
| `/ride` | VEHICLE_ENTER as well, so refusing holds for commands, too |

**Not seen,** because the setting did not bring it about: a copper golem carrying items. Its events stay as read in the documentation.

---

## 5. Movement and what is kept per player

Table, steps and game mode are shared (`players`, `movement`, `effect`); regions, messages and the decision about `entry` and `exit` are SoulGuard's.

### 5.1 Per player online

Kept in a table that is replaced when somebody joins or leaves, so looking somebody up takes no lock either.

| Kept | For | Whose |
|---|---|---|
| Block of the last step, time of the last refusal message | 5.2, 4.3 | shared |
| Effects in force: earlier game mode, time, weather | taking them back | shared |
| Name, permission groups | members by name or group; groups are read again when the group service reports a change | SoulGuard |
| Bypass on or off, `/god`. `View::has_gods` keeps the handlers awake as long as somebody has god mode | commands | SoulGuard |

### 5.2 A step

1. Same block as before: done. That is most packets, some ns each.
2. **May the player do this?** Only while `entry` or `exit` is used in any region; `PLAYER_MOVE` asks before the step and sets the player back. Every step inside is asked as well, because the original refuses those, too **[O3]**. **Riders:** what a player steers asks before its step (`VEHICLE_STEER`), once for everybody on it; if one of them may not, the step is refused and this player gets off, unless there are only three blocks of air below. Minecarts and drifting boats report a step only after it (`PLAYERS_CARRIED`, once per tick and world for all riders): the shared part stops the vehicle, moves it back to the old place and lets the player get off there. The place of a rider is that of the lowest vehicle, since a seat moves when its vehicle only turns. Getting on a vehicle or into a bed is asked at the place of that; who may not get off where the server puts them gets off where the vehicle is. Chorus fruit is a teleport with a cause of its own.
3. **Is it another place?** `PLAYERS_MOVED` brings all moved players of a world once per tick, `PLAYERS_CARRIED` those who ride. `is_same` compares the regions at the old and the new block, both searched anew: keeping them per player would cost memory for each and a check whether the state is still the same. The same regions: done.
4. **What changes?** Greetings compare the old and the new value of their flags, the effects what holds with what is wanted now.

An **effect** compares the value at the old and the new place. Game mode, time, weather, healing and feeding are shared: SoulGuard says in `wants` what its regions want, the shared part applies the difference and takes it back. Healing and feeding run from one task per second for each player who stands in such a region, and for nobody else. Greeting and farewell, titles and notices are SoulGuard's, called from `crossed`.

When a region or flag with an effect changes, the players in this world are looked at once, also those who stand still. `/soulguard flushstates` does the same on demand.

**With bypass [O7]:** all effects hold except the game mode; that is one condition in `rule::movement`.

### 5.3 Game mode

The earlier game mode is written to disk **before** the new one is set: the background writes `players/<uuid>.toml`, then a task on the player's world sets the mode. When the player leaves the region, the mode goes back, also if a command changed it inside **[O7]**; the file is marked as over and deleted once the server has saved the player. After a crash the file is found when the player joins, and the mode goes back if the player is no longer in such a region. The shared part writes the file into the folder the plugin names. Flight, speeds and status effects go the same way and stand in the same file; the time of an earlier effect runs on meanwhile.

**Two plugins that change it (R4).** A region over a plot could otherwise give back the wrong mode, for example creative. Each plugin has its own copy of `effect`; the copies talk through one event of their own, fired only when an effect begins or ends and only if somebody listens:

- **Beginning:** "does somebody hold this effect for this player?" If so, the newcomer sets its value and notes that the earlier one lies with the other. If not, it writes down the present one as described above.
- **Ending:** it hands over the earlier value. Whoever still holds the effect takes it and sets its own value again; if nobody does, the plugin that ends gives it back.
- So the place entered last wins, and in the end the player has what was there before both, in whichever order they are left. The file is deleted only later, so a crash in between finds at least one.
- Time and weather go the same way, without an earlier value.
- **The base:** a plugin that sets the normal game mode of a whole world changes the earlier value if somebody holds the effect, otherwise the mode itself.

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
    identity.txt                  the UUID of the world, and what is under way
    other-worlds/<time>-<uuid>/   regions.yml, regions.conflict.yml and backups of another world
  players/<uuid>.toml             only while a region has changed the game mode, flight, speeds or effects
```

**Names of worlds:** Soulshale gives the default world's three dimensions the same folder name. SoulGuard calls them as servers know them: `world`, `world_nether`, `world_the_end`; others by their folder. For an extra world among the dimensions of the default world Soulshale gives the path to it since beta.38 (`world/dimensions/minecraft/extra`); it is called by the last part of its dimension key, `extra`, which has no capital letters. A dimension of a data pack or of a plugin's own namespace that belongs to the default world is called `<folder>_<namespace>_<path>`. What earlier versions have saved in a folder named after the path (`worlds/world_dimensions_minecraft_extra/`), or an admin has brought along in one with capital letters, moves to the folder with the usual name before anything is read. Nothing is written over; if both have regions, those in the folder with the usual name count and the console names the others. The same names are used for `-w`, permissions and the import. Two worlds that would get the same name: the second uses its dimension key and the console says so. **[A]** `<time>` is `YYYYMMDD-HHMMSS` in UTC.

**Another world under the same name** (`store::belongs`): before the regions of a world are read, `identity.txt` is compared with the identity the server gives. If they differ, the regions stay and the new identity is noted, with `told: yes` as soon as the console has said so, which a real exchange takes away again. With `regions.new-world-starts-empty` the files of the old world move into a folder of their own and those of the new one, if there are any, back out of theirs. `identity.txt` first says which folder is filled and which is emptied; after a crash in the middle the next start finishes it, or takes it back if the setting was switched off meanwhile. `/rg takeback` goes the same way with a folder of another identity.

**What SoulWorlds does with worlds** (`worlds/followed.rs`): the event `soulworlds:world-fields` tells it, and a queue in the background follows it in this order. `store::part` puts aside what is still that of the world that has gone: the files are its own, or `before:` in `identity.txt` names it, which stands there when another world has kept them by the name. That matters because the next world may be open some ticks before the event comes. `store::bring` moves a folder of `other-worlds/` to the new name of a restored world, `store::copy` gives a clone the same `regions.yml`. All three do nothing if it is so already, because SoulWorlds may tell something twice after a crash: `news.wait` and `news.done` keep its work open until the files are written. The records of the event are SoulGuard's own, by its name: a shared crate would tie the releases of both plugins together.

### 6.2 Reading

- **When:** in `enable`, before any world ticks; in `load` there are no worlds yet. So there is no moment in which the server runs without protection, and none in which a closed world stops machines. The start waits for it: 50,000 regions, a file of 17 MB, take 0.54 seconds.
- **Worlds opened later:** read in the background from `WORLD_LOAD` on; the earlier `WORLD_INIT` is newer than the Soulshale version SoulKit names. Until then the world is closed; hoppers are refused but **not broken** while a world is closed, or a slow disk would cost the players their machines. The same holds for a world whose file is damaged.
- **How:** `saphyr-parser` (MIT or Apache-2.0, maintained, pure Rust), which hands over one element after another with its line. No tree of the whole file is built. *Alternatives:* `serde_yaml` is no longer maintained; a reader of our own would have to know all of YAML, because people edit these files by hand.
- **What does not count** is kept as text, written back and named on the console with its line: unknown flags and keys, wrong values, a parent that does not exist or would make a circle.
- **What closes the world:** a file that is no YAML, and everything that would leave open what is protected: a region whose place cannot be read, a wrong or repeated name, too many regions, an unknown key beside `regions:`. All such lines are named at once, up to 50.
- **A file that was cut off** can still be right YAML and would silently lack regions. The files SoulGuard writes therefore begin and end with a line of comment; if the first is there and the last is not, the world is closed.
- Repeated parts (`&name`, `*name`) are understood, up to a limit; `<<` is not, and closes the world.
- **[O13]:** the parent stands as `parent: <id>`, a place as a map of `world`, `x`, `y`, `z`, `pitch`, `yaw`; the original writes them so, and so do we.

### 6.3 Writing

1. A change asks for saving (`Soon` of SoulKit). One second after the last change, at the latest after 10, the background takes the present state. That is one pointer; nothing is copied and no change has to wait.
2. It writes region after region into `regions.yml.part` through a small buffer, flushes to the medium and swaps the files.
3. Before the swap it compares size, time and checksum of `regions.yml` with what SoulGuard last read or wrote. If somebody edited the file, the regions go to `regions.conflict.yml` and the console says so, until `/rg load -f` takes the file over or the edit is undone. The same holds after a `/rg load` that failed: the regions from before stay in force.
4. At most once per hour the old file goes to `backups/` before the swap; the oldest beyond five is deleted. A backup that fails does not keep the regions from being saved.

| Case | Result |
|---|---|
| Crash or power failure | the old or the new file, whole; at most the changes of the last seconds are missing |
| Disk full | the old file stays, the console says so, the next try follows after 10 seconds |
| Server stops | `disable` writes what is open and waits for it |
| Damaged file | never touched; `/rg load` after the repair opens the world |

*Alternative: a journal of every change.* It would save the last seconds after a crash, at the price of a second format. The original has nothing like it; not now.

### 6.4 Settings

`config.toml` of the server is read first, the file of the world over it. A setting that exists only for the whole server is named on the console if it stands in a world's file, and does not count there; the list of them is `ONLY_SERVER` beside the settings. A setting is added with the package that gives it an effect. `/soulguard reload` reads everything in the background, and swaps it in only if all files are right: settings and blocks of all worlds in one step, then regions that are wanted now, weather and handlers follow. `AT_START` beside the settings names the few that count only at the start; `keep_from_start` puts them back.

### 6.5 Import

`core/import` reads the old folder and makes a `Plan`, before anything changes: per world the regions there will be (`merge`), per file of ours the settings that change, and everything that is lost with its place and reason. The command shows the plan (`-n`) or carries it out in the background: settings first (`config::change` of SoulKit, which leaves the rest of a file as it is), then one new state per world.

- **Regions** go through the reader of `store`. So whatever closes a world there stops the import here.
- **A setting finds its old value by its own name.** Whoever adds one under the original's name has it imported without a further line. `RENAMED` holds the few with another name, `OTHERS` those without a counterpart, with the value that needs no word and the reason.
- 50,000 regions, a file of 15 MB: 1.3 seconds native, 2 to 4 as WASM, in the background; 99 of 100 ticks took at most 15 ms meanwhile, with WASM 32. **[measured, trial build]**

---

## 7. Seams

### 7.1 Soulshale

| Need | State |
|---|---|
| Resting handlers, contracts, groups, placeholders, own events, origin of beings | there |
| `may_area` with `protection_area_register` | there. `Protection::area` in the core gives one answer for a box, or the parts that differ; `Answers::edit` of the shared `contract` hands it over. |
| The dispenser whose bone meal grows something | GROWTH_BLOCKS names only the block in front; that one is the subject |
| Movement of riders | VEHICLE_STEER, PLAYERS_CARRIED (L5) |
| Items whose data tells a dispenser what to do (`dispense_behavior`, 26.4) | read from the item at BLOCK_DISPENSE, which does not say which of its steps will run, so all of them are asked |
| Teleport by chorus fruit | PLAYER_TELEPORT with the cause `CONSUMABLE`, since beta.40 |
| The container if it is a minecart; the cost of the item | there since events 1.76 and 1.85; not needed, since the place of the container is asked |
| Experience of breeding turtles, frogs and sniffers | neither ENTITY_BREED nor a reason at the orb (seen in beta.38 and `dev` `7a8447e8f`); `exp-drops` and `disable-xp-orb-drops` do not cover it |
| Snowballs, eggs and charges from dispensers | PROJECTILE_LAUNCH and `ORIGIN` since beta.39: the dispenser is the subject |
| Falling block refused to land | disappears without an item; the handler drops it |
| Who lit a TNT that explodes, also through other TNT or inside a sulfur cube | `OWNER` of the TNT and of projectiles |
| Who lit a creeper | a property of the creeper, read with `get`, since the SDK has no method for it; not saved, so after a restart the creeper counts by its place |
| The End's exit portal | PORTAL_CREATE (L6) |
| Beings pushed by an explosion, by wind or by a mace | KNOCKBACK, before the push |
| Who threw the trident that called a bolt | ENTITY_TRANSFORM names the bolt, whose cause is the player |
| Where a melon or pumpkin grows from | BLOCK_GROW names the stem |
| `may` telling containers, doors, animals, monsters and players apart | there (`soulshale.services` 1.3), since beta.40: whoever asks can name the block or the kind of being |
| A copper golem moving items between chests | INVENTORY_MOVE_ITEM with the golem |
| A jukebox changing its disc with the chest above it (26.4) | INVENTORY_MOVE_ITEM, after beta.40 (`soulshale.events` 1.102): one event for each disc. Nothing in it names the jukebox, so the block is looked at |
| Who used a spawn egg aimed at a fluid | ENTITY_SPAWN names no player and the click no place; the handler remembers the player from the click to the spawn, both in one call |
| Placing a cushion | ENTITY_PLACE |
| Hitting a cushion | HANGING_BREAK, after ENTITY_DAMAGE, which is asked first |
| Whose fire a cauldron puts out | CAULDRON_LEVEL_CHANGE with EXTINGUISH names the being |
| The compass of one player | there (`set_compass_target`, `soulshale.players` 1.31), since beta.40 |
| Playing out an event | missing; rare |
| Refusing a click on a block but not the item in the hand | there (`refuse_block`, events 1.67) |
| Resting handlers and asking for listeners in the SDK | there (`Subscription::set_armed`, `has_handlers`) |

**Three more things were missing.** N1 and N2 are there by now; none blocks the first version.

| | Today | Use case | Proposal |
|---|---|---|---|
| **N1** Does anybody listen? | A plugin can fire its own events, but not find out whether a handler exists. `fired_kinds` names only the server's kinds. | "Player enters a region" needs work for every moved player. Without a listener SoulGuard should not follow anybody. | `events.has_handlers(kind) -> Bool`, and an own event kind `HANDLERS_CHANGED` or a callback when that changes. **There since events 1.66, and used:** `events::is_heard`; HANDLERS_CHANGED has the worlds counted anew. |
| **N2** Changed permissions of a provider | `PERMISSIONS_CHANGED` fires for `commands.grant` and `revoke`, not when a permission plugin changes its own data. | Whoever keeps answers (build permissions, asked on every block) does not learn that they are old. | `commands.permissions_changed(player)`, called by providers, fires the event. **There, and used:** it forgets the answers at once. |
| **N3** Address of a login on WASM | `handshake_host` is empty for WASM plugins, but `hostname` of PLAYER_LOGIN has the address on both. | Host keys compare exactly this address. | **Nothing is missing:** host keys use `hostname`; tried on beta.38, native and WASM. |

**Perhaps later:** resting per world and not only per kind. A call costs 70 ns (9.2), which speaks against it, except for hoppers; G16 measures.

### 7.2 SoulEdit

**Asking for the selection (E1).** Instead of a table of C functions there is something simpler for this small part. It also works for WASM, needs no `unsafe` on either side and no common version of a structure:

| Need | How | |
|---|---|---|
| Read the selection | placeholder `souledit_selection`, asked with `services::placeholder` for the player | text: `cuboid <world> x,y,z x,y,z`, `poly2d <world> min-y max-y x,z x,z …`, `other <kind>`, or empty |
| World of `//world` | placeholder `souledit_world` | id of the world or empty |
| Set the selection | our own event `souledit:select` with the player and the same text; SoulEdit's handler sets it and marks the event as cancelled, which here means "done" | runs at once, on the same thread |

Making and reading a text costs some µs, once per typed command. If nobody answers, SoulEdit is missing and the command names `-b`. Everything beyond the selection is planned as functions that plugins call through the server (SoulEdit's plan, section 13).

SoulEdit is asked when a command needs it, so neither has to be loaded first and nothing else ties the two together.

**Edits.** SoulEdit asks the protection contract in the background, once for each chunk section an edit changes, and a second time for the single blocks where the answer is mixed. Never on a tick.

**`//wea` and `//wer`** are commands of SoulEdit (L3):

- `//wea` switches a mark in SoulEdit's session. While it is on, SoulEdit does not ask.
- `//wer` selects the region at the player that they may edit. SoulEdit asks all plugins of the protection contract by priority for the placeholder `<plugin>_edit_region`, written like `souledit_selection`, and knows none of them by name.
- `regions.edits-only-inside-regions` and the flag `worldedit` are two more conditions in `Protection::area`, asked once for each set of regions in a box. `may` stays the answer for hands.

### 7.3 Other plugins

- **Contract:** the shared `contract` registers while something is protected and translates `may` into a `Case`; SoulGuard abstains where no region decides (`Spot::answer`). A question that names a block or a kind of being gets the same rule as our own events: `chest-access` for a chest, `ride` for a horse. For `may_area` the contract asks `Answers::edit`, which here is `Protection::area` (3.4).
- **Placeholders:** a list like the flags (`outside::placeholder` in the core); answers come from the `View` and the player table, from any thread, without waiting.
- **Events:** region made, changed, removed; entering and leaving; PvP refused, which a listener may permit. Data as short text in lines `key=value`, described for authors of plugins in [for-developers.md](for-developers.md).
- **Functions and flags of other plugins** (L7), for native, WASM and Java plugins alike: section 14. Flags have numbers only in memory and names in files, and about 110 of 256 places are free for those of others.

### 7.4 Native and WASM

Both from the same code, the shared protection included; the only difference is one file of the library. What Soulshale's WASM layer offers:

| | WASM layer after 0.1.5 (`2303c75a5`, for Soulshale `9cda56bad`) |
|---|---|
| **Events** | **All event kinds and actions of section 4.1 are there** (compared one by one). The changeable fields we use exist as well (blocks an explosion keeps, target of a move, receivers of a chat message) |
| Resting handlers | **there** (`events.set_armed`, granted without asking the admin) |
| Cost per event | a few hundred ns, more with lists; native a call |
| Several worlds | one call at a time for all worlds. The alternative, one instance per world, would need the regions several times and players between instances; no |
| Falling blocks through a portal | as native, since the interface has the `uid` of a world |
| Host keys | work: PLAYER_LOGIN names the address (N3) |
| The compass of one player | **there** (`soulshale.players` 1.31, granted without asking the admin) |
| The End's exit portal | **there**, since the layer asks for events in the name of each plugin (`e100d22`) |
| Tables of functions | not there; that is why 7.2 avoids them |
| Reading 50,000 regions | 2 seconds of the 10 that `load` may take. A file of 16 MB with owners, members and two flags each needs 58 MiB, 94 MiB after reading it again; 128 MiB are requested. For more regions an admin raises `memory` below `[limits.soulguard]` in `permissions.toml` **[measured, trial build]** |
| **A crash** | the layer starts the plugin again after 10 seconds, a minute and five minutes, after the fourth crash not at all, and keeps the events in `cancel-on-crash` cancelled until it runs |

**Grants.** `[optional-permissions]` in `package/wasm-plugin.toml` lists them with what they are for, so the plugin starts without them. `grants.rs` names each that is missing on the console as soon as a setting or flag needs it, and what does nothing without it; a new grant starts the plugin again:

| Grant | For | Why the layer asks the admin |
|---|---|---|
| `commands.watch` | `blocked-cmds`, `allowed-cmds`, `security.block-in-game-op-command`; suggestions off the tick | the plugin sees every command, also passwords in them |
| `commands.run`, `commands.console` | `command-on-entry`, `command-on-exit`; the flags `console-command-…` | the plugin acts with the rights of a player or of the console |
| `server.access` | `security.deop-everyone-on-join` | the plugin could make operators, too |
| `services.provide` | the protection contract (7.3), so SoulEdit does not see regions without it; the console hears it at the start. Placeholders need no grant. | the plugin answers for the whole server |
| `players.kick` | the actions `kick` and `ban` of blacklists | the plugin could send anybody away |
| `files.read.WorldGuard` | `/soulguard import` | the folder belongs to another plugin |

**What stays refused after a crash.** `cancel-on-crash` in `package/wasm-plugin.toml` follows from all shared and own handlers: `Handlers` takes them in and can list them instead, `crash.rs` says for each topic whether it belongs there, and its test fails if the manifest differs. `scripts/lint_protect.py` reports a handler that does not go through `Handlers`. `server.py crash` tries it on a server.

- The layer knows only kinds of events. So while the plugin is down, **nobody** can break, place, click or hurt anything, members and operators included, outside of regions too. What rests, because nothing set needs it, is not refused; the wand's PLAYER_INTERACT never rests.
- **Left out:** steps, teleports, getting into vehicles and beds, or nobody could move: `entry` and `exit` do not count then. Commands and chat, which admins need for repairs. ENTITY_CHANGE_BLOCK and ENTITY_SPAWN, or landing sand and the things of dead players would vanish. What changes nothing in the world, such as hunger, experience and weather.
- **Other plugins** get no answer from the contract meanwhile, so edits of SoulEdit are not held up.
- **Lost** are changes of regions from the last 1 to 10 seconds before the crash, which wait to be saved together (6.3).

- **The native build pays nothing:** no check at run time and no smaller limit; the handlers are the same functions.
- **Advice in the documentation:** native for protection. A native handler that fails refuses one action; a WASM plugin that fails is gone for at least 10 seconds.

---

## 8. Growing: how something new is added

| New | Place | What it takes |
|---|---|---|
| **Flag** | one line in `core/flag/<section>.rs`: name, kind of value, default, group | its use in one rule or effect; its text in `lang/flags/` |
| **Setting** | one entry of `settings!` in `core/settings/<section>.rs`: comment, name, kind, default; a word in the list beside it if it holds only for the whole server | its use in one rule |
| **Command** | one file in `commands/<area>/`, one word in the list there | as in SoulEdit |
| **Event of both plugins** | in SoulKit, which gets a new version: one entry in `handler/<topic>.rs` of `soulkit-protect-server`: kind, function; its `Topic` with the actions it asks for | rows in the topic's table of situations |
| **Event only for SoulGuard** | one entry in `soulguard`'s `handler/<topic>.rs`; its `Topic` with what wakes it | a function in `core/rule/<topic>.rs` |
| **Action** | one word in `Action`, in SoulKit; one line in the `match` of `core/rule/<topic>.rs`; the compiler asks for it | its blocks in the catalog |
| **Effect on a player** | one file in `messages/`, one word in the list; shared only if SoulPlots has it, too | the change from old to new value |
| **Block or being of an existing kind** | one line in the shared `catalog` | nothing |
| **Placeholder** | one line in `core/outside/placeholder.rs` | nothing |

**What comes for free**

- From a flag's line: reading and writing, `/rg flag` with checks and suggestions, `/rg flags`, permission nodes, placeholder, waking the handlers, the reference in the documentation, the import.
- From a setting's line: the typed field, reading with key and line of a mistake, the world's file over the server's, the shipped `config.toml` with its comment, the import; a setting that forbids an action in `rule::forbidden` also wakes the handlers.
- From an event's entry: resting and waking, the line under `cancel-on-crash`, which a test asks for, the count in `/soulguard report`.
- From tests over all lists: names are unique, every text exists, every flag and setting is used by at least one rule, every shared and own handler has something that wakes it, no handler wakes for a flag it does not read.

**What it costs on hot paths:** nothing for a new flag that no region uses. The lists are constants; numbers of flags are set by the compiler.

*Decision: a small macro for the list of flags; settings use `settings!` of SoulKit.* There are about 100 of each. Written by hand, a setting would stand in five places: field, default, reader, shipped file and import.

---

## 9. Tests, benchmarks, targets

### 9.1 What is tested where

| Level | What | How |
|---|---|---|
| Decision | sections 4 and 6 of the specification | the table of examples (4.7) line by line; random regions, parents, priorities and groups against a slow version that goes through all regions and follows the text word for word |
| Many blocks | `near`, `may_area` | against single questions for every block of random boxes |
| Grid and changes | `RegionSet` | random changes against a plain list; an old state stays as it was |
| Rules | pistons, hoppers, explosions, movement … | tables "situation, expected answer", without a server; the shared topics also with the squares of 2.8 |
| Files | `regions.yml`, settings, import | read what was written; random and damaged files: no panic, bounded memory, world closed; writing cut off after every step leaves a whole file |
| Commands | each command | line, expected change and answer, as in SoulEdit |
| Memory | | counting allocator: a question requests none; 50,000 regions stay below the target |
| On a real server | that events arrive and refusing works, both builds | `scripts/server.py test` with bots: break, place, open, hit, walk, restart, stop in the middle; `scripts/server.py tricks` with the cases of [known tricks](known-tricks.md#3-cases-for-the-server-test) |

### 9.2 The early trial (G2)

Done on 2026-12-23 with a throwaway plugin that wrote down every event, on `v0.1.0-beta.37` and `dev-20261223-1200`. What each event says stands in 4.4. The answers in short:

| Question | Answer |
|---|---|
| **Hopper minecarts** | INVENTORY_MOVE_ITEM with `minecart` set when the minecart pulls; without it when a hopper block empties or fills the minecart, then with the minecart's place |
| **Dispensers** | BLOCK_DISPENSE before the effect for every item, refused without loss |
| **Connected chests, copper chests** | opening names the half clicked, moving items always the half `type=right` |
| **Copper** | weathering BLOCK_FORM; waxing and scraping only PLAYER_INTERACT |
| **Wind charges** | PROJECTILE_HIT with the shooter, for a being hit directly ENTITY_DAMAGE and KNOCKBACK, then ENTITY_EXPLODE with `flags` 0, which stands for levers, doors and the push together. From a dispenser `shooter` is empty; since beta.39 `ORIGIN` is the place of launch |
| **Movement** | table "Movement" in 4.4 |
| **Doors, beds, tall plants** | one event for the half clicked or placed |
| **Source and target** | only fluids, pistons, hoppers and falling blocks name both |
| **Empty vehicles, beings from machines** | VEHICLE_MOVE, but after the step and not refusable; ENTITY_SPAWN with its reason |
| **Refused hopper** | its block may be removed in the same call |

**Costs,** native. AMD Ryzen 9 5950X, load average 18 to 30 on 32 threads; CPU time of the thread, median of 21 rounds, two to four runs:

| | beta.37 | dev |
|---|---|---|
| Event whose handlers all rest | 15 ns | 15 ns |
| Event with one empty handler | 70 ns | 77 ns |
| Event with 40 empty handlers of the same kind, or one awake among 40 | 1.2 µs | 1.5 to 1.7 µs |
| **A real INVENTORY_MOVE_ITEM with one empty handler,** more than resting; 8,100 hoppers at once | **1.3 µs** | **1.6 µs** |
| Waking 40 handlers and putting them to rest | 60 to 68 µs together | 62 µs |
| `has_permission`, operator or not, node known or not | 57 to 70 ns | 60 to 67 ns |
| `services::may` without and with one provider | 22, 54 ns | 33, 57 ns |
| Kind, place, `ORIGIN` of a being | 77, 60, 87 ns | |
| NBT of a being | 3 to 7 µs | |
| State of a block | 53 ns | |

So calling a handler is cheap, building an event need not be: the item of a hopper's event travels as text and is read again for each event. That part is reported to Soulshale. Fluids and pistons were measured in G8 (9.3), for the whole program, because fluids do not run on the thread that was measured here.

**Builds of `dev`:** `dev-20261223-1200` gives `NONE` as the state of nearly every block in events and cannot be used; `dev-20261224-0000` is right again.

### 9.3 Targets

From section 19 of the specification, for the reference machine. All are goals **[A]** until G16 has measured them.

**Measured so far** with `benches/decide.rs`, `benches/store.rs` and `benches/shared.rs` on a build server (32 cores, load 2 to 5), 50,000 regions, random places:

| | Result |
|---|---|
| S2 no region here | 0.06 µs, 340 instructions |
| S3 up to four regions | 0.28 to 0.32 µs, 1,210 instructions |
| S5 1,000 blocks, regions and decisions only | 9 µs |
| S5 on a server, the whole handler for ENTITY_EXPLODE (native, beta.38, load 78 on 32 cores, least of 12 and in brackets the median) | 1,900 blocks: 34 µs (42) with one region, 116 µs (151) with 20 around it, 0.66 ms (0.72) with 150, where each block is decided on its own; TNT with 225 blocks: 40, 51 and 77 µs. Each being hurt: 0.1 to 1.5 µs |
| S8 a flag; a new region | 9 µs; about 30 µs |
| 1,000 new regions as one change; 500 removed that have children (14.2) | 10 ms; 11 ms |
| S6 one step onto the next block, asked for `entry` and compared: no region here; up to four | 0.15 µs; 0.48 µs |
| S9 reading the file (17 MB, 32 MB/s) and building the state | 0.54 s |
| S10 | 16 MB; 28 MB if each region has a text of its own |
| S11 writing the file, without the disk | 31 ms, by now 36 % fewer instructions, in the background; below 1 MB more memory |
| S12 | none |
| S14 from the catalog to the answer, without Soulshale's call: a player breaks; without the catalog: a piston pushes two blocks | 0.31 µs; 0.33 µs |
| S15 catalog and shared part, with rules that permit everything | 0.009 µs |
| Reading the catalog, 30,000 states, without Soulshale's calls | 2.5 ms |

**S1 on a server** (beta.37, nobody online, three servers side by side on a loaded machine, processor time of the whole program per tick): 0.37 to 0.40 ms without a plugin, 0.44 to 0.54 ms with SoulGuard, which has no handler awake but the ones that are always awake. The difference is in the server's main thread, 0.03 to 0.09 ms, and an empty plugin that listens to PLAYER_JOIN or PLAYER_LEAVE costs as much: with such a handler Soulshale handles the input of all players in one phase of its own in every tick. That is reported to Soulshale; handlers at rest, for worlds and for groups cost nothing. In the WASM build the runtime's clock adds 0.2 ms per tick on a thread of its own. Reading the catalog took 40 to 90 ms at the start in both builds, on the same loaded machine.

**What fluids and pistons cost on a server** (native, beta.38, load about 50 on 32 cores; processor time of the whole program, handlers awake compared with handlers at rest, 44 short windows of each; Soulshale's calls included): **0.12 µs per flowing fluid**, 0.30 ± 0.18 ms per tick with 2,570 events each tick, and **0.8 µs per piston**, 0.47 ± 0.20 ms per tick with 600 events each tick. The load makes both rough.

**What clicks cost on a server** (native, beta.37, single clicks of two players, load 59 on 32 cores; the time from the event to the answer): a permitted click 2 to 15 µs, most of it calls into the server for item, place and sneaking; a refused one 50 to 250 µs with message and smoke, 1.2 ms for the first of all. GAMEPLAY_ACTION carries 41 kinds of actions, of which three matter: the others cost 0.1 µs each, 400 of them in 20 seconds with two players. ENTITY_SPAWN with the setting for spawn eggs costs 0.1 µs for all others.

**What walking costs on a server (S6)** (native, beta.38, 200 scripted players who walk without crossing a border, `entry` and `greeting` in use, load 27 to 50 on 32 cores; time inside the handlers, the clock included): PLAYER_MOVE 0.1 µs per packet with the regions elsewhere and 0.15 µs inside three of them, PLAYERS_MOVED 0.1 µs per player. Together 0.04 to 0.05 ms per tick, so 0.1 to 0.13 ms for 500 players; at the higher load up to twice that. The time of a whole tick varied by several ms with and without the handlers, so no difference could be seen there.

**What riding and pushing cost on a server** (`scripts/server.py costs --native pushed riders walkers`, dev build after beta.39, the same 50,000 regions; instructions counted by callgrind, so the load of 55 on 32 cores does not matter). Twenty players on horses, the mean of all their steps: 1,470 for each VEHICLE_STEER and about 2,600 for each rider in PLAYERS_CARRIED, together about five times a walker, because the vehicle, its place and its passengers are asked of the server. Ten explosions with 100 cows around each: about 16,000 for each being that is pushed, in the handlers and the calls they make, and about 29,000 with the delivery by Soulshale; the two runs at rest differ by 16,000 for each being, so the second number is rough. Both rest while no region needs them.

**What a server with 50,000 regions pays for machines (S4, S5, S13)** (`scripts/server.py costs`, beta.39; four regions on top of each other at every block of the machines, a border every three blocks, 128 stripes times four layers in one place, which is much denser than usual). "In all" is SoulGuard, the calls it makes and what Soulshale does to deliver the event, compared with handlers at rest. Time is processor time of the whole program, the median of six pairs at load 78 to 100 on 32 cores, so it is rough; instructions come from callgrind and do not depend on the load. The WASM build has times only: under valgrind its layer 0.1.4 crashes in the first call that takes long.

| | Native, in all | Native, instructions | WASM, in all |
|---|---|---|---|
| One hopper event | 3.5 µs | 19,700 in all, 8,100 of them in the handler and its calls | 7.1 µs |
| One piston event | 1.5 µs | 5,700 in the handler and its calls | 4.8 µs |
| Flowing water, 40 ticks | 0.9 ms, within the noise (−2.5 to 8.1) | 2,300 for each BLOCK_FLUID_FLOW in the handler | 10.9 ms (5.0 to 17.9) |
| One explosion of 1,000 blocks | 1.4 ms, within the noise (−1.0 to 4.0) | 1,290 for each block in the handler | 1.8 ms, within the noise (0 to 6.2) |
| One step of a player, regions as common as in the rest of the world | | 470 for PLAYER_MOVE, 330 for each player in PLAYERS_MOVED | |


| | Target | Measured by |
|---|---|---|
| S1 no regions, default settings | 0 handlers awake except joining, leaving and worlds; no task; not registered as protection plugin; tick time with and without SoulGuard equal within the noise | count of awake handlers in a test; server |
| S2 one question, 50,000 regions, no region here | 0.1 µs | benchmark, places at random so that the caches are cold |
| S3 the same with up to four regions | 0.3 µs | the same |
| S4 5,000 questions per tick from pistons, fluids, hoppers | 1.5 ms over all threads, the calls by Soulshale included. Fluids: 0.6 ms, met. **Pistons: missed**, 4 to 9 ms for 5,000 events. **Hoppers: missed**, 18 ms for 5,000 events where four regions overlap; more than half of the instructions are Soulshale's delivery, so our part alone cannot reach the target | server with machines at a border |
| S5 explosion of 1,000 blocks | 0.1 ms more. Met with up to 20 regions around it; **missed where borders lie so close that each block is decided on its own**: about 0.7 ms with 150 regions | benchmark, server |
| S6 500 players walking, `entry` in use | 0.1 ms per tick. Just about met: 0.1 to 0.13 ms, from 200 players | benchmark of the rule; server with bots |
| S7 `may_area`, 131,072 blocks, ten regions | 0.2 ms; no region: 1 µs | benchmark |
| `may_area` for a chunk section, 50,000 regions, counted instructions | no region there 685, inside one region 4,100, two regions in it 5,500; block by block it would be 4.6 million inside a region. `edits-only-inside-regions` adds about 600 where no region is | callgrind |
| S8 changing a region or flag among 50,000 | 1 ms on the calling thread; counts for the next question | benchmark |
| S9 reading 50,000 regions | 1 s | benchmark |
| S10 memory for them | 20 MB | counting allocator |
| S11 saving them | nothing on a tick; below 1 MB of additional memory | counting allocator, server |
| S12 memory requested by a question | none with up to 16 regions at a place | test |
| S13 WASM | at most five times the time per event: met, 1.7 times for hoppers and 2.3 times for pistons. No call above 25 ms: not measured yet | server |
| S14 one whole check, from the handler's first line to its answer, 50,000 regions, up to four here | below 1 µs, 0.35 µs expected; no memory requested; without Soulshale's own calls | benchmark with recorded events |
| S15 the shared part alone, with rules that permit everything | 0.05 µs; at rest nothing: S1 holds with it | benchmark; S1 |

`near`, `decide`, `set` and the shared `pistons`, `nature`, `hoppers`, `movement` and `state` are the marked hot paths: a change states before and after.

---

## 10. Order of the work

Code starts after SoulEdit's first trial version.

### 10.1 First packages

| Package | Goal | Needs |
|---|---|---|
| **K1** SoulKit | the first version of the library, as its design describes | |
| **G1** Foundation | SoulGuard's repository like SoulEdit's: conventions, scripts, packages of both kinds, all on top of SoulKit; the plugin loads and answers `/soulguard version`. **Five crates instead of three:** `soulkit-protect` and `soulkit-protect-server` with the interface of 2.6 (`action`, `case`, `ground`, `ask`, `protects`), the squares of 2.8 as its first user in a test, and the handler for BLOCK_BREAK; the lint that keeps them free of SoulGuard. G3 and G6 build on it. | K1 |
| **G2** Trial of events | 9.2, as a throwaway plugin; records for each event also what plots need: source and target, who is behind it | nothing |
| **E1** Selection for other plugins, in SoulEdit | 7.2 | nothing |
| **T1** The original on a test server | the 13 open points; done, section 21 of the specification | |

### 10.2 The core and the first protected region

| Package | Goal | Needs | Results of T1 |
|---|---|---|---|
| **G3** Regions and decision | `region`, `flag`, `set`, `view`, `decide` with explanation, all flags in the list; `decide` is SoulGuard's `Ground` and `Spot`; `state` in `soulkit-protect`. The types of `region` and `flag` land first and on their own; G4 and G5 build on them. | G1 | O5, O6, O14 |
| **G4** Storage | `store`, saving in the background, backups, conflicts, names of worlds, reading in `enable`; the settings' list with server and world files; `/rg load`, `/rg save` | types of G3 | O13 |
| **G5** Region commands 1 | `access`; `define`, `redefine`, `remove`, owners and members, `flag`, `flags`, `info`, `list`, `setpriority`, `setparent`; `-b` and the selection; names to UUIDs | types of G3, K1; selection from E1 | O8 |
| **G6** Handlers and players | shared: `wake`, `players`, `refuse`, `catalog`, `cause`; SoulGuard's: `protects`, `needs`, messages of refusals; BLOCK_BREAK and BLOCK_PLACE as proof | G3, G2 helps | |

**M1:** `/rg define -b`, a stranger cannot break or place, a member can, a restart keeps everything. S1 to S3, S8, S14 and S15 measured.

### 10.3 The protection

Each of these packages has two halves that land together: the shared handlers with their table of situations for the squares, and SoulGuard's `rule` with the flags. Their work does not grow by it, it is only divided differently.

| Package | Goal | Needs | Results of T1 |
|---|---|---|---|
| **G7** Blocks and using | rows "Blocks by players" and "Using" of 4.1, both halves of doors and chests, `interaction-whitelist`, wand, `strict` for double chests, spawn eggs, trading and creepers | M1, G2 | O4 |
| **G8** Machines and nature | pistons, hoppers, dispensers, falling blocks, fluids, fire, growth, trees as a whole, with the settings `fire`, `ignition`, `physics`, `dynamics`, and `strict` for sponges, hoppers, golems, jukeboxes and spreading | M1, G2 | O6, O11, O15 |
| **G9** Fighting, explosions, mobs, vehicles | the rows of 4.1, chain back to the first cause, `sift` for many blocks, with the settings `mobs`, `player-damage`, and `strict.pushing-vehicles` | M1, G2 | O1, O2, O12 |
| **G10** Movement, effects, chat | sections 5 and 8 of plan and specification | M1, G2 | O3, O7, O8, O9 |

**M2:** the first version to try on a real server. S4 to S6 measured.

### 10.4 Completing the first version

| Package | Goal | Needs |
|---|---|---|
| **G11** Remaining settings | `gameplay`, `weather`, crops and eggs, item durability, host keys, operator security | G6 |
| **G12** Other plugins | protection contract (shared: registering, `may`), `may_area` as soon as it exists, placeholders, events | G3, G9 for `near` |
| **G13** Region commands 2 | `claim`, `select`, `teleport`, `bypass`, `migrateheights`, `migrateuuid` | G5 |
| **G14** Players' and admins' commands | `/god`, `/heal`, `/slay`, `/stack`, `/stopfire`, `reload`, `flushstates`, `running`, `report`, `why` | G6, G9 for `/god`; O10 |
| **G15** Import | 6.5 | G4 |
| **G16** Measurements and server tests | S1 to S13, a prepared world with 50,000 regions and machines, tests with bots | M1; grows with each package |
| **P1** Shared protection moves to SoulKit | 2.5: folders with history, manifests, SoulKit's conventions and changelog, a new version of SoulKit that SoulGuard names | M2; before SoulPlots' first code, not tied to M3 |
| **G17** WASM build | grants, `cancel-on-crash`, comparison run, S13 | M2 |
| **K2** SoulEdit uses the library | 2.3 | K1; right after it |
| **G18** Documentation and release | README, generated reference for commands, permissions, flags and settings, table for changing over, release for all platforms | all |

**M3:** first release.

### 10.5 Later

| Package | Waits for |
|---|---|
| **L3** `//wea`, `//wer`, `edits-only-inside-regions` (done) | nothing any more: `may_area` is there since beta.39 |
| **L5** Riders of all mounts (done) | nothing any more; needs beta.40 |
| **L6** The End's exit portal and the dragon's blocks (done) | nothing any more; the portal needs beta.40 |
| **L7** Functions and flags for other plugins: section 14, packages SG1 to SG5, all built | nothing any more, works on beta.39 |
| **L8** Popular extra flags | specified in [extra flags](extra-flags.md), with ten packages L8t to L8j in its section 9. L8a to L8i are done, L8j except for `disable-collision`, which waits for Soulshale |
| **L9** `/locate`, `/stoplag`, `vine-like-rope-ladders`, `allow-portal-anywhere` (done) | nothing any more; `/locate` needs beta.40 |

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
    M2 --> P1["P1 Move to SoulKit"] --> SP["SoulPlots' code"]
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
| 5 | help with G18 | help with G16 | | G18 |
| **M3** after K2 and G18 | | | | |
| 6 | L1 | L2 | P1, at the latest | |

With fewer developers the order within a step is A, B, C, D from left to right; K1 to G6 can also be done by one or two.

**Without collisions:** a package owns its files in `core::rule`, in both `handler` folders and in `lang/`. Common to all are the lists (one line per addition, `Action` and the catalog among them), the interface of G1 and the types of G3, whose changes land on their own.

**The open points** O1 to O13 are settled by T1. They hold up no package; the column "Results of T1" names the results a package has to build in.

---

## 11. Blacklist and build permissions

The blacklist (L1) and build permissions (L2) are there. The first version was prepared for both, so nothing had to be rebuilt:

| | Fits in | What it adds |
|---|---|---|
| **What an action is about** | already part of every question to a rule: block state, item or kind of being, because `interaction-whitelist` and the messages need it | nothing |
| **Order** | after the regions' answer: one refusal is enough | handlers of their own, registered later and not asked about what is refused already; at rest when switched off |
| **Waking** | "blacklist not empty" and "build permissions on" are two more reasons to wake | one line per handler concerned |
| **Blacklist** | `core::blacklist`: reads the format, builds a table from block, item and event to the entries. An item without an entry costs one search in a sorted list. `handler::blacklist` has one topic for each event, `journal` does what is slow | INVENTORY_CLICK, EQUIPMENT_CHANGE, BLOCK_DISPENSE; the log written in the background |
| **Build permissions** | `core::permits`: which permission an action needs, as a deed, a class and a number of 31 bits; its name is made only when no answer is kept. Answers per player in 128 places of 8 bytes, without a lock, for some seconds. `permits` in the plugin: a second set of rules for the shared handlers (`Holds` in SoulKit) and the use of items | nothing; see below |

**Kept answers** are read and forgotten in one place, `core::permits::Answers`. PERMISSIONS_CHANGED forgets them, for one player or, with an empty node, for all (N2); the time limit stays for plugins for permissions that do not tell. A node is not made in advance: the names of all blocks, beings and items with all deeds would take far more memory than the answers, and making one costs less than asking the server for it. Measured on a busy machine (load 85 to 130 on 16 cores): an answer that is kept costs about 0.1 µs, asking the server 1 to 2 µs; on WASM about 0.2 µs and 1.5 to 3 µs.

**Work packages:**

| Package | Goal | Needs |
|---|---|---|
| **L1a** Blacklist: format and decision | reader, table, whitelist mode, tests, import | M3 |
| **L1b** Blacklist: actions | `notify`, `tell`, `kick`, `ban`, log files, taking up and equipping | L1a |
| **L2** Build permissions | nodes, keeping answers, message | M3 |

L1 and L2 do not depend on each other and can run side by side.

---

## 12. Open assumptions

| Assumption | Matters for | Confirmed by |
|---|---|---|
| An event with a handler costs well below 1 µs on native, a resting one nothing | S1, S4 | G2: true for the call (70 ns) and for resting (15 ns); not for hoppers (1.3 µs) |
| The grid stays within S2 and S3 with crowded cells (many small plots, regions above each other) | 3.2 | confirmed in G3 for towns with 100 plots each (9.3); many regions above each other are not measured |
| Copying parts of the state stays below 1 ms with 50,000 regions | S8 | confirmed in G3: below 0.05 ms |
| `saphyr-parser` reads at least 20 MB per second | S9 | confirmed in G4: 32 MB per second, the building of the regions included |
| 300 to 400 bytes per region | S10 | confirmed in G3 where sets of flags repeat; 560 if each region has a text of its own |
| Refusing in the events behaves as the documentation says, without loss of items | all handlers | G2: yes, except for a falling block that lands, and except for armour stands and arrows of dispensers unless refused at BLOCK_DISPENSE |
| `arc-swap` and `saphyr-parser` build for `wasm32-wasip2` | WASM | confirmed in G1: both also ran in the WASM build on a server |
| `Priority::LOW` fits together with other plugins | 4.1 | not tried in G2; users |
| Names `world_nether` and `world_the_end` for the default world | import, permissions | confirmed in G15: the folders of a real WorldGuard 7.0.22 on Paper 26.3 have these names |
| Reading in `enable` is allowed to take a second | 6.2 | confirmed in G4: no limit for native, 10 seconds for the WASM build |
| The shared part stays within S15, and `spot` before `cause` avoids most questions to the server | 2.7 | confirmed in G6: 0.009 µs; how many questions are avoided shows with the beings (G9) |
| What the interface offers is enough for SoulPlots | 2.6 | SoulPlots' architecture plan: yes, with R1 to R6; the squares in G6 to G10 |
| An event of our own is answered within the same call | 5.3 | G10 |

None of them changes the structure.

---

## 13. Risks

| Risk | Effect | What we do |
|---|---|---|
| An event is missing or comes too late in a case nobody thought of | something gets through | G2 before the handlers; rows of section 6 of the specification as server tests; `/soulguard why` for reports |
| Handlers of a server with one region are too expensive in Soulshale itself | S4 missed although our part is quick | measured apart from ours in G2: hoppers are, 9.2 has the numbers; Soulshale gets them |
| A mistake in a handler refuses everything | nobody can build | the answer "refused" always names region and flag, or "SoulGuard failed", on the console at most once a minute |
| Two copies of the shared parts drift apart | double work, different behaviour | no new features in SoulEdit's copy, K2 right after K1 |
| The shared part bends towards regions, because only SoulGuard uses it for months | SoulPlots needs a second version after all | crates of their own, the squares as second user, the lint (2.6, 2.8); SoulPlots' plan is written before P1 and checks the interface |
| Both plugins on one server change a player's game mode where a region reaches over a plot's edge | the wrong mode comes back | they hand it over to each other (5.3) |
| Four developers wait for the types of G3 | idle time | types land first and alone |
| Similarity to the original | legal trouble | only public documentation and observed behaviour; own texts; `scripts/lint.py` looks for traces |
| Admins trust the WASM build like the native one | no protection after a crash until a reload; with the next layer 10 seconds in which only `cancel-on-crash` holds | `cancel-on-crash`, a clear sentence in the documentation, `plugins.required` |

---

## 14. The interface for other plugins (L7)

*State: 2026-12-24. All packages (14.6) are built. Where they differ from what was planned, 14.7 says so.* Names, versions, encoding, refusals, extensions, crates and settings are the same for all plugins of this project: [SoulKit, section 13](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#13-interfaces-for-other-plugins). Here is what SoulGuard offers with them.

### 14.1 What plugins use of the original

From WorldGuard's public [documentation for programmers](https://worldguard.enginehub.org/en/latest/developer/) and pages of plugins that use it, such as [mcMMO](https://wiki.mcmmo.org/plugin-integration/worldguard). How often each is used is our estimate **[A]**.

| Use | How often | With SoulGuard |
|---|---|---|
| May this player build here? Bypass included, which has to be asked apart in the original | very | there: `services::may`, `may_area` |
| A flag of their own: no experience here, no shops, no duels | very | extension (14.3), `flags.at` |
| Which regions are at this place? | very | `regions.at` |
| The value of one of our flags for a player | often | `flags.at` |
| Players who enter and leave a region | often | there: `soulguard:cross`, `soulguard:crossed` |
| Make, change, remove regions, people in them: renting, claims, arenas | often | `regions.change` |
| Data of a region, all regions of a world: maps, shops | often | `region.get`, `regions.list` |
| Regions that touch an area | sometimes | `regions.list` with `area` |
| Permit a fight that a region refuses | sometimes | there: `soulguard:pvp` |
| Something done again and again for players in a region with a flag | sometimes | `soulguard:crossed` and the plugin's own task |
| Kinds of flags made by the plugin itself | rare | a flag of the kind `text`, which the plugin reads |

### 14.2 Functions

API `soulguard`, version 1.2. `flags.test` and the events with fields came with 1.1; versions, `regions.saved` and `soulguard:saved` with 1.2.

| Function | Request | Answer |
|---|---|---|
| `regions.at` (open) | `world`, `at`, or `places`: up to 1,000 | names, highest priority first; for `places` a list of them |
| **`flags.at`** (open) | `flags`: names; `world`, `at` or `places`; `player` | the value of each flag as text, `null` where it has none |
| **`flags.test`** (open, 1.1) | `flags`: names of flags of the kind `state`, or none for the right to build; `world`, `at` or `places`; one of `player`, `standing` (`stranger`, `member`, `owner`) and `from`, a block; `otherwise`: `build`, `allow` or `deny` | `allowed`, or for `places` a list of `true` and `false` |
| `region.get` | `world`, `name` | everything the event `soulguard:region` has, as fields |
| `regions.list` | `world`; `area`, `owner`, `member`; `after`, `count`, `only`: which fields | a page of regions |
| **`regions.change`** | `world`, `changes`: up to 1,000 | `changed`, or a refusal with `index` and `field`: which change, and which of its fields |
| **`regions.saved`** (1.2) | `world`, `regions`: names with versions | for each one `saved`, `waiting`, `failed` or `different`; `all` and `text` for the file |
| `player.bypass` | `player`, `world` | `true` or `false` |

**`flags.at`** decides exactly as a handler does: priority, parents, region groups, the default. Without `player` the question is about a stranger. The bypass is not part of it, as in the original; `player.bypass` answers that.

**`flags.test`** is the decision of our own handlers (`Ranked::is_allowed`), asked from outside: one flag that denies refuses, otherwise one that allows permits, and otherwise the right to build decides, or what `otherwise` says. Without `otherwise` the defaults of the flags say which: a flag that stands for a kind of building asks for the right to build, one that is allowed by default permits. `standing` is somebody who is a stranger, a member or an owner in every region there, for whoever draws a map or explains a region without a player at hand. `from` is a block that acts, such as a piston or a dispenser: it belongs to the regions it lies in.

**`regions.change`**, each change with `name` and `do`:

| `do` | Fields |
|---|---|
| `make` | `area`, or none for a template; `if-exists`: `refuse` (the default), `keep`, `replace`; and everything of `set` |
| `set` | only what is to change: `area`, `priority`, `parent`, `flags` (text, or `null` to remove one), `groups`, `owners`, `members` as a whole, or `add-owners`, `remove-members` … for single ones |
| `remove` | `children`: `remove` or `keep` them without a parent |

- **All or nothing:** the changes are made on a copy of the world's regions and swapped in as one state (3.1). A thousand regions are one swap and one file, not a thousand.
- **One after the other, but parents count at the end.** A region can come after its children, and a circle that a later change undoes is none. Everything else is as if each change were made alone: whoever removes a region cannot change it afterwards.
- **`replace`** leaves only the name and the children, which belong to the other regions.
- **The same rules as for the commands,** except those about the player who types: names, bounds of section 20 of the specification, no circle of parents, readable flag values. Limits on how many regions a player may own are up to the caller.
- **Saving** follows as for commands, once for many changes. There is no function to save.
- **`soulguard:region` tells of these changes** like of all others, with a new key `by`: the id of the plugin.
- **A world whose file has a mistake** answers `closed`. The original has a special set of regions for this case, which plugins forget.

**Versions** (1.2) have the form of [SoulKit, 13.17](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#1317-versions-and-whether-a-change-is-saved), which also says why they are made of the content and why saving is asked with them.

- **`foreign/values.rs`** is the only place that says what a value of a region is and how it looks: answers, versions and conflicts come from it.
- **Compared in `change::make`,** which runs under the lock of `Worlds::change_by`, before the first change is made. A mismatch takes the state along (a copy of a few pointers); what the refusal says is put together afterwards, without the lock.
- **`changers.rs`** notes for each change which values of which region are different and who it was, for at most 1,000 regions in one change. It rests until a call asks for versions. After `/rg load` it compares by name, since the numbers of regions are others then.
- **`Files::written`** holds the regions as the file has them and why the last attempt has failed. Whoever writes the file locks it only to put the new state in, so `regions.saved` can ask it on any thread. The memory is shared with the regions in force.
- **After an edit by hand that was not read,** `regions.yml` stays and the regions go into `regions.conflict.yml`, as before. For other plugins that is `failed`, with the name of that file in `text`.

**What it costs,** in instructions of one call without the server around it (trial build, a region with ten flags among 900):

| Call | Before 1.2 | Without versions | With them |
|---|---|---|---|
| `regions.change`, one flag | 88,600 | 87,800 | 144,800: comparing one version, two new ones in the answer |
| `region.get` | 41,500 | 42,200 | 190,300: 19 versions |

Without versions the difference is that of an optional field that is read and one that is not sent. With them a version takes about 8,000, of which a checksum is a third where the processor has no instructions for it, as under valgrind. So a long list with versions belongs on a thread of the caller's own or behind `only`, not into a tick.

**For AI agents** there is an interface of its own, `soulguard:tools`, by [SoulKit's agreement](https://github.com/hthoene/SoulKit/blob/main/docs/tools.md): `place`, `may` and `flags`. `may` is `Protection::explain`, as behind `/soulguard why`, so there is no second way to decide. They only read.

**Later, each as an addition:** the settings of a world, reading regions near a player for maps while they walk.

### 14.3 Flags of other plugins

An extension `my-jobs:soulguard`, version 1.0, with one function: `describe` answers `flags`, each with `name`, `kind`, `default`, `group`, `help`. Kinds in the first version: `state`, `switch`, `whole`, `decimal`, `text`, `list`, `place`.

- **They are flags like ours:** `/rg flag`, suggestions, `/rg info`, `/rg flags` with the name of the plugin and its help for whoever points at the flag, region groups, parents, `regions.yml`, `soulguard:region`, `%soulguard_flag_<flag>%`.
- **SoulGuard itself does nothing with them.** The plugin asks with `flags.at` when it matters.
- **At any time,** not only before the start as in the original. Values for flags that nobody knows stay in the file as text already (3.6). When the flag appears, the regions that have such values are read once more, as one new state.
- **If the plugin goes,** the flag stays known until the next start, and the values stay in the file for ever.
- **A name twice:** the same kind is shared, as in the original, with the default, group and help of whoever came first; another kind, or a name of ours, is refused with a line in the log. Names of extra flags that are still to come count as ours, and so does one that differs only in `_` for `-`, which placeholders take for the same.
- **Names:** up to 64 ASCII letters, digits, `-` and `_`, a letter first, not ending in `-group`, which means the group of another flag in a file.
- **A value of the wrong kind** stays as text without effect and is named on the console, as for our flags. Setting the flag replaces it.
- **Bounds:** the bits have 256 places, about 145 are ours, so there is room for 111. Beyond that a flag is refused with a line in the log. If that is ever too few, foreign flags get a list of their own, since no handler asks for them.

**Cost:** handlers do not know foreign flags, and what a region says about ours stays the same bits. A question between native plugins takes about 3 µs, 4 to 7 µs with a WASM build (`rent cost`, release builds, 900 regions, on a busy machine): 0.4 for the call, 0.1 to 0.3 for the decision, the rest for writing and reading the fields. With 100 foreign flags in each of 5,000 regions a decision takes as many instructions as without (450, 1,620 and 2,700 for no region, up to four, and a piston; differences below 4 %). For each broken block or each kill that is nothing. A plugin that wants to know for each player in each tick listens to `soulguard:crossed` and keeps the answer.

### 14.4 Events

- **`soulguard:cross` and `soulguard:crossed` follow whoever listens** (`has_handlers`, `HandlersChanged`). Done; the setting `region-events` is gone (a file that still has it gets a note and is read as before), since nothing is left for it to decide: without a listener nobody is followed, and with one the listener wants it.
- **Two names for each,** `soulguard:cross` with lines and `soulguard:cross-fields` with fields (1.1), after [SoulKit, 13.5](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#135-encoding). `BothForms` makes the fields of the lines, so there is one place that says what an event tells. `soulguard:cross` and `soulguard:pvp` ask the listeners with lines first; if one of them cancels, that is decided.
- **Published with `events.publish`,** which lets only SoulGuard use its names. `BothForms` of SoulKit does it, for SoulPlots as well. The crate `soulguard-api` hears genuine ones only: it looks at the plugin the server names as the source.
- **Without a listener nothing is prepared:** no text, no comparison of old and new regions. `soulguard:region` and `soulguard:pvp` ask `has_handlers` as well now.
- **A region with more than 1 MiB of text,** which the server lets nobody publish, is told as `change=all`.
- **What it costs, measured** (native release package, Soulshale 0.1.0-beta.39). Without a listener a step costs what it did: 467 instructions in the handler of `PlayerMove` with 20 players among 50,000 regions, 468 to 469 before. The time of one event, from before SoulGuard's handler to after it, middle and best tenth of 500, on a machine with other work (load 93 on 32 processors, so only the comparison counts):

| Who listens | Step across a border, `cross` | Refused hit, `pvp` |
|---|---|---|
| nobody | 0.3 µs, 0.2 µs | 22 to 26 µs, 17 to 19 µs |
| a native plugin, lines | 31 to 45 µs, 26 to 28 µs | 47 to 70 µs, 33 to 35 µs |
| a native plugin, fields | 35 to 53 µs, 29 to 31 µs | 58 to 83 µs, 38 to 42 µs |
| a plugin in Java, fields | 49 to 84 µs, 31 to 50 µs | 92 µs, 45 to 53 µs |

A listener costs this only where regions change under a player or refuse a fight, not at each step.

### 14.5 The way through the code

| Part | Holds |
|---|---|
| `crates/soulguard-api` | requests, answers, `Region`, the four events; `Flag<T>`, a flag of a plugin's own with the type of its values, and `add_flags` |
| `soulguard-core/src/set/batch.rs` | `RegionSet::apply`: many changes as one, which one failed |
| `soulguard-core/src/flag/foreign.rs` | `Flag::add` takes the fields of `describe` as text and checks them. The names stand behind our own list, in a table that is only ever appended to. `Flag::name`, `kind` and `default` look there for numbers from `Flag::COUNT` on; the text of a name is kept for the life of the server, at most 111 of them |
| `soulguard-core/src/store/read.rs` | `read_again`: the values of new flags that were text until then, as one new state |
| `soulguard/src/foreign/` | the functions: `ask.rs` places, `list.rs` regions, `change.rs` changes from text to `RegionChange` and back to a refusal; without a server but for `mod.rs`; `flags.rs` takes in the flags of others |
| `soulguard/src/foreign/agents/` | the functions for AI agents |
| `soulguard-core/src/outside/worth.rs` | what a flag comes to for somebody at a place, for `flags.at` and the placeholder `flag_…`; whether flags permit something, for `flags.test` |
| `soulguard-core/src/set/page.rs` | the next regions behind a name, for the parts of a list |
| `soulguard/src/worlds.rs` | `learn`: gives the regions of all open worlds the values of new flags |
| `soulguard/src/foreign/values.rs`, `saved.rs`, `soulguard/src/changers.rs` | the values of a region and their versions; whether they are on the disk; who has changed them |
| `scripts/interface.py` | tries functions and flags with `examples/rent`, native and WASM, and `examples/rent/java`, on real servers; `scripts/tester` is the second plugin with the same flags |

**What SG3 has to connect.**

| Step | Rule |
|---|---|
| **The call** | One `Worlds::change` for the whole list, with `RegionSet::apply` inside: one swap, one file, one round of events. |
| **Values** | `apply` takes a finished `Value`. SG3 turns the text into one as `/rg flag` does (`soulguard-commands/src/region/flag.rs`), with line breaks and places in other worlds, and refuses types of blocks, items and beings the server does not have (`known` there). That needs the server, so it comes before `Worlds::change`. |
| **Errors** | `Worlds::change` answers with a `Message` for players. SG3 needs a way that keeps `Failed` and tells a missing world, a closed one and switched-off regions apart. `Failed::index` is the `index` of the refusal. |
| **Refusals** | `Unfit::Region` holds a `Refused`: `Exists`, `Missing`, `TooMany`, `Global`, `Circle`, `HasChildren`. The others: `NoParent`, `Value` and `Group` with the flag, `People` for a list that is too long. |
| **Parents** | They are settled at the end. A missing one is named with the change that wants it, a circle with the last change that is part of it. |
| **`__global__`** | `set` makes it if it is not there. `make`, an area and a parent are refused. |
| **`remove`** | `Children::Remove` or `Release`; without the field `Refuse`, so that a region with children stays. |
| **Order in one change** | Flags before `groups`: removing a flag takes its group along. For people the whole list, then who goes, then who comes. |

**How SG4 connects them.**

| Step | Rule |
|---|---|
| **When** | Plugins that are there already are asked in `enable`, before the first world is read. Otherwise the console warns of unknown flags at every start. After a reload of the settings those are asked again that had no good answer. |
| **`Flag::add`** | Takes the fields of `describe` as text. `NotAdded` is the line for the log. Only flags that are new (`true`) go on to `read_again`; with none, nothing is read. |
| **`read_again`** | For each open world, in the background, with `Files::disk` locked, so that no loading or saving comes in between. It looks at every region. `None`: nothing to do. Its problems go to the console. |
| **Swapping** | Only if the regions are still the ones that were read (`is_same`), otherwise once more from the start. Then `events.changed` with the old and the new state. |
| **Nothing to save** | If `in_file` was the old state, it becomes the new one; the same for `written`. Otherwise `/rg load` speaks of unsaved changes, and the file is written again at every start. |
| **A plugin that goes** | Nothing: its flags stay until the next start. One that comes back gets the same flags, with `false`. |

**To be measured again:** setting one flag among 50,000 regions (`change/flag` in `benches/decide.rs`). After SG1 and SG2 it took 9.6 and 11.5 µs in two runs under different load, against the 9 µs of 9.3. Whether it has become slower is open: compare with the state before on a quiet machine, or count instructions.

### 14.6 Work packages

| Package | Holds | Needs |
|---|---|---|
| **SG1** Changes, built | many changes as one state, without a server | nothing, works on beta.38 |
| **SG2** Foreign flags, built | the table, reading values again, commands, suggestions, placeholder | nothing, works on beta.38 |
| **SG3** Functions, built | the crate, 14.2, the key `by`, the example `examples/rent` | AP3 of SoulKit, SG1 |
| **SG4** Extension, built | `describe`, arrival and loss of flags | SG2, SG3 |
| **SG5** Events, built | 14.4 | `LineEvent` of SoulKit |

**Test cases**

- **SG1:** the 500th of 1,000 changes is refused and nothing has changed; a region and its child in one call, in either order; a circle of parents over three changes; `replace` keeps nothing of the old region; removing with children; two callers and a command at the same moment; one write of the file for 1,000 changes.
- **SG2:** a value in the file before the flag is known, afterwards, and after a restart without the plugin; a value of the wrong kind stays as text; region groups and parents; the 257th flag; every decision of ours is the same with 100 foreign flags as without, in the table of situations; the benchmarks of 9.3 unchanged.
- **SG3:** `flags.at` agrees with `/soulguard why` for all situations of the table; 1,000 places in one call; a closed world; pages while regions are removed; polygons with 4,096 corners; a WASM caller with and without the grant.
- **SG4:** the plugin before and after SoulGuard; each reloaded; two plugins with one name; SoulGuard as WASM.
- **SG5:** the first listener comes, the last one goes: the handlers of movement wake and rest; another plugin fires an event of SoulGuard, and nobody believes it; a listener keeps somebody out.

### 14.7 What is different from the plan

| Difference | Reason |
|---|---|
| In a world without regions by the settings (`regions.enable = false`) questions are answered as without regions; only changes are refused, with `off` | nothing is protected there, so that is the truth, and callers need no case of their own |
| A WASM plugin sets no flags that run commands, unless `api.commands-from-sandbox = true` | the consent to change regions would otherwise be one to use the console |
| `area: null` in `set` makes a region a template | `make` without an area does the same |
| Fields that mean nothing for a `do`, such as `priority` with `remove`, are a mistake of the caller | passing over them would hide it |
| If nothing is different after a call, nothing is swapped or saved, no event comes, and `changed` is 0 | plugins that make sure of their regions at each start would write all files |
| An answer about many places that would be larger than 512 KiB is refused with `limit`, the number of places that fit | Soulshale lets no larger ones through than 1 MiB |
| No test that `false` stays silent (SG5) | the setting `region-events` it was about is gone (14.4) |
| The placeholder `%soulguard_flag_…%` asks flags of nature, such as `leaf-decay`, for nobody, as the handlers do | it shares the code with `flags.at` |

**Counted for one check** among 5,000 regions, in instructions before and after SG3: 436 and 437 outside of regions, 1,616 and 1,615 for a player who breaks a block inside, 2,694 and 2,694 for a piston, 1,281 and 1,281 for a step. No handler calls anything of the interface. SG4 changed neither the core nor a handler. SG5, with 20 players who walk across borders while no plugin listens (release packages, two runs each): 468 to 469 before and 469 after for `PlayerMove`, 632 to 639 and 628 to 630 for each player looked up in `PlayersMoved`, 150 and 150 for `enter` at a border. `PlayersMoved` is counted by player, since a bundle never holds the same number of them.
