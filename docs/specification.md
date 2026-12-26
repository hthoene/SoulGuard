# SoulGuard: behaviour specification

This document says **what** SoulGuard does, not how; that is in the [architecture plan](architecture.md). SoulGuard replaces WorldGuard ("the original") on Soulshale servers. Command names, flags, defaults and effects follow what its users know; every description, algorithm and text here is our own. SoulGuard deviates only for a compelling reason: licence, Soulshale, clearly better speed, or loss of data. Section 20 lists every such difference with its reason.

State of the original: version 7.0.22 of 2026-12-13 for Minecraft 26.4, the version Soulshale speaks too. Only public documentation and public release notes were read, never its source. Where they are silent, its behaviour was watched on a test server (section 21).

## Contents

1. How to read the entries
2. Common rules
3. Regions
4. How a decision is made
5. What counts as which action
6. Edge cases at region borders
7. Flags
8. Movement and what is kept per player
9. Region commands
10. Claiming
11. Other commands
12. Settings
13. Blacklist
14. Build permissions
15. Host keys and operator security
16. Storage and bringing WorldGuard data over
17. What SoulGuard offers other plugins
18. Working with and without SoulEdit
19. Goals
20. Differences from the original
21. Where the public documentation is silent or contradicts itself
22. The first version and what can come later
23. Licence
24. Decisions on the scope
25. Commands and permissions at a glance
26. Sources

---

## 1. How to read the entries

Commands look like this:

> **`/rg define <id> [owners…]`** (`create`, `def`, `d`) · `soulguard.region.define` · common · world

- `<x>` is required, `[x]` optional, `[-a]` a switch, `[-w <world>]` a switch with a value.
- **Importance:** `common` (most servers use it), `rare` (specialists).
- **Sender:** `any` (also the console), `world` (the console too, if it names a world), `player` (needs a body).
- **First version:** everything is meant for the first version unless it is marked *later*; section 22 gives the reasons.
- ***Proposal*** marks what is not decided yet. The text describes the proposed answer.
- **[A]** marks an assumption: the public documentation is silent or unclear there.
- **[T]** marks what we saw the original do on a test server, from outside, with scripted players. Section 21 says how it was tried. That is allowed, because we may watch what a program does.
- Letters in brackets such as [F] name the public page, see section 26. `[RN 7.0.13]` is the release note of that version.

## 2. Common rules

### 2.1 Names of commands

- Main commands: `/region` and `/rg` for regions, `/soulguard` for the plugin itself. There is no `/worldguard` or `/wg` (section 20).
- `/god`, `/heal`, `/locate`, `/stack` and the others keep their names. If a plugin that loaded earlier owns one, it keeps it (Soulshale skips the later one). Each of these commands therefore also exists below the main command: `/soulguard god`, `/soulguard heal` and so on.
- `/locate` replaces Vanilla's command as the original does; Vanilla's stays reachable as `/minecraft:locate`. In the WASM build it is `/soulguard:locate`, because Soulshale gives the name of a command of the server to no plugin that runs inside another one, as a WASM plugin does inside the WebAssembly layer; `/soulguard locate` works in both builds.
- `/;` is an alias of `/stack` in the original and of `//sel` in SoulEdit (as in WorldEdit). Whichever plugin loads first gets it. We recommend nobody rely on it.

### 2.2 Arguments

- Arguments are separated by spaces; quotes keep spaces together. Switches may stand anywhere. The value of `/rg flag` is the rest of the line; the switches `-w`, `-g` and `-e` count before it and at its very end, inside it they are text.
- An unknown switch, a missing or a surplus argument is an error that names the token and shows the usage. Nothing is changed then.
- Every argument has suggestions: region ids the sender may use, flags, values that fit the flag, region groups, worlds, online players, permission groups after `g:`.

### 2.3 Which world, which region

- The three dimensions of the default world are called `world`, `world_nether` and `world_the_end`, as servers know them, because Soulshale gives all three the same folder name; other worlds are called by their folder, extra ones among the dimensions of the default world by the last part of their dimension key (`extra`) **[A]**. `-w`, permissions, SoulGuard's own folders and the import use these names. If two worlds would get the same name, the second one uses its dimension key, and the console says so.
- World: `-w <world>` first, then the world chosen with SoulEdit's `//world`, then the sender's own world. The console without any of these gets an error that names `-w`.
- Region left out (`info`, `select`): the region at the player's position. If there are several, the answer is a clickable list of those the player may use the command on [RN 7.0.18]; nothing is chosen for the player. Parents of a region found this way do not count as further hits [RN 7.0.6].
- Region ids are not case-sensitive. An id that does not exist is an error with up to three similar ids.

### 2.4 Players and groups in commands

- Owners and members are given as player names, UUIDs or `g:<permission group>`; several at once, separated by spaces. A comma does not separate: `Kim,Lee` counts as one name [T].
- Names are turned into UUIDs in the background: online players first, then the server's list of known players, then Mojang's profile service. Nothing waits for that: the answer comes as soon as the names are known. An unknown name is an error and changes nothing.
- `-n` stores the name itself instead of a UUID [ST]. It exists for servers without online mode; the answer warns that names can change owners.
- `/god`, `/heal`, `/slay` and `/locate` take a player as the original does [C]: the beginning of a name, `@name` for exactly this name, `*` for everybody, `#<world>` for everybody in a world, `#near` for players near the sender (30 blocks [T]). Upper and lower case do not matter, after `@` neither [T]. **If a beginning fits several players, all of them are meant:** `/god kim` reaches KimA and KimB [T]. The answer therefore names everybody it reached. Only `/locate` refuses then, for a compass points to one place.

### 2.5 Bypass

- Whoever has `soulguard.region.bypass.<world>` is not held up by regions in that world: building, using, entry and exit, blocked commands, chat flags, item drops. **A `pvp` flag set to deny still holds** [P], also for operators: nobody hits another player where a region says `pvp deny`, and nobody shoots out of such a place. This is what the original's page about permissions says of this permission; it was not tried on the original. Where `pvp` is not set and only the missing membership refuses a hit, the bypass counts as everywhere else.
- `/rg bypass` switches this off and on for oneself (9.4). With `regions.disable-bypass-by-default` it is off after joining.
- Operators have all permissions unless `op-permissions = false`, so an operator does not notice any protection until `/rg bypass`. As long as the bypass is on, `/rg info` and the region wand say so to an operator, because "protection does not work" often means just this [Q].
- Flags that are not about protection also hold for bypassing players: greetings, healing, time and weather, invincibility [T]; titles likewise. **The exception is `game-mode`:** it does not change a player with bypass [T].

### 2.6 Messages

- All texts are ours, in language files, English by default, the client's language where a file exists. Placeholders stand in braces.
- When an action is refused, the player gets one message and, if `use-particle-effects` is on, a small particle effect at the block or entity. Actions the player does not start knowingly (walking over a pressure plate or crops, picking up items) are refused silently [RN 7.0.3].
- The same refusal message is sent at most once every half second per player [T]. `refusals.repeat-after-ms` changes that, `refusals.show` puts the message above the hotbar or switches it off.
- The messages of `entry` and `exit` come at most every 2 seconds while somebody keeps walking against the border [T]; `refusals.repeat-entry-after-ms` changes that.
- Messages follow the [chat design](https://github.com/hthoene/SoulKit/blob/main/docs/chat-design.md) all our plugins share, not the original's colours (20): the name in front, grey text with white values, gold for what can be clicked or typed, one red sentence for a refusal and the way out behind it in grey. Further lines of an answer are indented, titles have no lines beside them. What people have written, such as greetings and `deny-message`, stays as it is and has no name in front. Name and colours are settings (12.13).
- Whoever points at something clickable reads what a click does: names of regions and flags, UUIDs, the arrows of pages, commands a message offers. A click runs only what shows something; everything else it puts into the chat field.
- `deny-message` of the region replaces the text; `%what%` in it names the refused action in the player's language **[A]**. An empty text means silence.
- Texts in flags accept the colour codes the original documents (`&a`, `` `r ``), `\n`, and `%name%`, `%world%`, `%online%`, `%id%`, `%health%` [F]. They also accept placeholders of other plugins through Soulshale's placeholder service.

### 2.7 When something fails

- **Region data of a world cannot be read:** the world is closed. Everything that a region could forbid is refused for everybody without bypass, with a message that says so, as in the original [SQ]. The damaged file is never written over (difference, section 20). The console names file and line. Hoppers are refused, too, but do **not break** while a world is closed: a slow disk or a damaged file must not cost players their machines.
- **What closes a world** besides a file that is no YAML: a region whose place cannot be read, a wrong or repeated name, and a file whose end is missing, because nobody could say what is protected then. If `/rg load` fails while the world is open, its regions stay as they were.
- **An unknown flag in the data** is kept unchanged and shown as unknown [RN 6.2.1]. It works again when the plugin that owns it is back.
- **A value of a wrong type** is kept in the file, does not take effect, and is named on the console.
- **An error inside SoulGuard while deciding** means "refused". Soulshale also treats a failed handler as a refusal.
- **`/soulguard reload` with a faulty file:** the old settings stay in force, the message names file, key and line.

## 3. Regions

### 3.1 Shapes and names

| Shape | What it is |
|---|---|
| cuboid | a box, both corners belong to it |
| poly2d | a polygon on the ground plan with lowest and highest block; the blocks of the outline belong to it |
| global (`-g`) | no place at all; serves as a template for other regions |
| `__global__` | the whole world, one per world, exists as soon as somebody changes it |

- A name consists of letters, digits and `_ , ' - + /` and is unique per world. `__global__` is reserved. Names of only digits are allowed. The length limit is 255 characters; it is ours (section 20), the original took 1,000 [T].
- Other shapes of a selection (sphere, cylinder, ellipsoid, convex) are refused with a message, as in the original. A polygon needs at least 3 points and has at most as many as SoulEdit allows for a selection.
- Regions may lie partly outside the world height or border.
- Coordinates are whole blocks. Points written as decimal numbers (`1730.0`) are read as their whole number.

### 3.2 What a region has

- id, shape, priority (a whole number between -2147483648 and 2147483647, 0 by default), at most one parent, owners, members, flags with an optional region group each.
- Owners and members are players (UUID or name) and permission groups. **An owner is always a member too.** The difference matters only for command permissions (section 25), region groups and claiming.
- Permission groups come from Soulshale's group service. Without a plugin that answers it, `g:` entries are kept but match nobody, and the command says so.

### 3.3 Parents

- A child takes over owners and members of its parent and every flag it has not set itself, together with that flag's region group. This goes on through the parent's parent.
- Circles are refused. The parent must not be `__global__` [T] and must be in the same world **[A]**.
- Removing a region with children needs `-f` (children too) or `-u` (children lose their parent).
- Redefining a parent keeps its children [RN 7.0.6].
- **A parent with a higher priority than its child covers the child,** also if the parent lies elsewhere or has no place at all [T]. The original documents this as a trap [PR]. `setparent` and `setpriority` therefore warn, but do it.

### 3.4 The global region

- It has the lowest rank of all and, unless told otherwise, protects nothing: `passthrough` counts as allow.
- `passthrough deny`, or having an owner or member, makes it protect the whole world ("no building in the wilderness"). An explicit `passthrough allow` wins over members [RN 7.0.3].
- Other regions do **not** inherit from it. A flag on it with `-g nonmembers` means people who are not members **of the global region**, that is, usually everybody. The command says so when somebody sets it.
- `build allow` on it has no effect. `build deny` on it stops everything outside other regions, pistons included; the command warns and names `passthrough deny` instead.

## 4. How a decision is made

This section is the heart of SoulGuard. Everything else refers to it.

### 4.1 Who acts

Every action has a **subject**:

| Subject | Example |
|---|---|
| a player | breaking a block; also through an arrow, a thrown potion, a tamed wolf, TNT the player lit, a mob that is after the player |
| a place | a piston, a dispenser, flowing water, a hopper, a creeper: the block where it stands or, with `use-entity-origin`, where the entity was created |
| nobody known | an explosion a plugin made; it counts as a stranger everywhere |

SoulGuard follows the chain back to the first cause: arrow → bow → player, potion cloud → bottle → thrower, falling sand → the block it fell from, TNT → who lit it, otherwise the place where the TNT stood. A mob is a subject of its own place, unless it currently has a player as its target; then that player is the subject [S].

- **TNT in a minecart** belongs to whoever lit it, otherwise to the place where the minecart was put down, not to the place it rolled to [T].
- **TNT inside a sulfur cube** belongs to whoever lit it. If that is not known, the subject is unknown, wherever the cube comes from [T].
- **A creeper** keeps the player it hunted when its explosion begins, even if this player dies of it or leaves [RN 7.0.21]. Lit with flint and steel it belongs to who lit it: what it breaks and which animals and things it harms are asked for that player **[A]**. Players it hurts are hurt by a mob, as without a lighter.
- **What was shot, thrown or lit** by a player belongs to them also after they have left; a tame animal acts for its owner. An end crystal belongs to whoever hit it, otherwise to its place.
- **Whatever comes through a portal** keeps the place it started from. A place in another world is a member of nothing here.

### 4.2 Which regions count

1. Take all regions that contain the affected block **and all their parents, wherever these lie, also those without a place** [T]. The global region comes last, below all others.
2. Sort them by priority, each parent by its own. Regions of equal priority form one level.
3. **A child covers its parents:** a parent is left out if a child of it, directly or through others, counts here with the same or a higher priority. Nothing is lost, because the child has taken over what the parent says. A parent with a higher priority than all its children here is a region of its own and is asked before them [T].

### 4.3 Is the subject a member

- **A player** is a member of a region if named as owner or member there or in one of its parents, or belongs to a named permission group.
- **Membership is asked of the region whose turn it is** [T]. If a child has a flag from its parent, the flag's group is asked of the child: its own members count, and those of the parent. If the parent is asked itself, because it has the higher priority, only the people named in it or in its own parents count; a member of the child alone is a non-member there. Of two children of one parent at the same place each is asked for itself: a member of one is a non-member in the other. The same holds for owners.
- **A place** is a member of a region if it lies in it, or in one of its parents, or in a region that shares a name in `nonplayer-protection-domains` with it. A place counts as owner, too. So a piston in a child is a stranger to a parent that has the higher priority and does not lie there, and stands still [T].
- With `use-max-priority-association = true`, a place belongs only to the regions of the highest priority it lies in. The global region always works that way: a place inside any other region is not a member of the global region [G].
- **An unknown subject** is a member of nothing.

### 4.4 May it build: the `build` answer

Go through the levels from the highest priority down:

1. Leave out regions with `passthrough allow` that have no `build` value of their own for this subject.
2. If a remaining region of this level has `build` set for this subject: one deny refuses, otherwise allow permits. Done.
3. Otherwise, if regions remain: the subject must be a member of **every** one of them. Done.
4. Otherwise go to the next level.

If no level decides, the action is permitted.

A child left out in step 1 does not cover its parents here: they are asked at their own priority, wherever they lie [T]. So `passthrough allow` on a child alone does not open it; its parent then protects the place, and members of the child alone may not build. On the parent it opens both.

### 4.5 May it do this: flags of an action

Each protected action has one or more flags of its own (section 5), for example `block-break` or `chest-access`.

1. For each of these flags find its value (4.6). Some actions ask several questions one after the other (`+` in section 5); steps 1 to 4 hold for each, and one refusal refuses the action.
2. If one is deny, the action is refused.
3. Otherwise, if one is allow, it is permitted, **even if `build` says no**.
4. Otherwise the `build` answer decides.

So flags are exceptions to membership, in both directions, and `use allow` on `__global__` opens doors in all regions.

### 4.6 The value of a flag at a place

1. Go through the levels from the highest priority down. For each region look for the flag on the region itself, then on its parents, one after the other. The first one whose region group takes in the subject gives the value; the group is asked as in 4.3. So where the subject is not in the group of the child's flag, the parent's value holds, wherever the parent lies [T].
2. The first level on which a region has a value decides.
3. Several values on one level: for allow/deny flags one deny wins. For lists (`deny-spawn`, `blocked-cmds`, `allowed-cmds`) the lists are joined. For all others the region whose id comes first in the alphabet wins. The original calls the last two cases undefined [F]; ours is always the same.
4. If no region has it, the flag's default holds (section 7).

**Region groups** (`-g`): `all`, `members` (with owners), `owners`, `nonmembers`, `nonowners`. A flag has one value and one group per region.

For events without any subject (snow falls, a mob appears naturally) the subject counts as non-member [T], so a flag with `-g members` or `-g owners` does nothing there. `/rg flag` says so when somebody sets a group on such a flag.

### 4.7 Worked examples

| Situation | Result |
|---|---|
| Region `town`, no flags, a stranger breaks a block | refused: not a member |
| The same, a piston inside `town` pushes inside `town` | permitted: the piston is a member |
| The same, a piston outside pushes into `town` | refused |
| `town` and `market` overlap, same priority; Kim is a member of `market` only | refused in the overlap: Kim must be a member of both |
| `market` gets priority 10 | permitted: only the highest level counts |
| `market` has `town` as its parent, same priority; Kim is a member of `market` | permitted; and members of `town` may build in `market` too |
| `town` priority 5 and parent of `market` priority 0; Kim is a member of `market` | refused: the parent covers the child |
| `template` (no place, priority 5) is the parent of `plot` (priority 0); Kim owns `plot` | refused, and pistons in `plot` stand still: the parent covers the child from afar |
| The same, `template` has `block-break -g members allow` | Kim may break, but not place: `template` says nothing to Kim, then `plot` has the flag from it and Kim is a member of `plot` |
| `template` (no place) is the parent of `plot`, same priority; `plot` has `passthrough allow` | only people of `template` may build; Kim, who owns `plot`, may not |
| `east` (Kim is a member) and `west` (nobody) overlap, both children of `template` with `use -g nonmembers deny`, `west` with the lower priority | no doors for Kim: `east` says nothing to Kim, in `west` Kim is a stranger |
| `town` with `pvp -g nonmembers deny`, `market` over it without being a child; Kim belongs to `market` | Kim is not a member of `town`: no PvP |
| The same, `market` is a child of `town` | Kim counts as a member of `town`: the deny does not hold for Kim |
| `event` with priority 10, `passthrough allow`, `pvp allow` over `town` | PvP allowed, building still decided by `town` |
| `town` with `build deny` and `block-break allow` | everybody may break, nobody may place, pistons stand still |
| `town` with `use allow`; `plot` priority 10 inside without flags; a stranger opens a door in `plot` | permitted: `plot` says nothing about `use` |
| `__global__` with `passthrough deny`; a piston in `town` pushes outwards | refused: places in a region are not members of the global region |
| `mall`, `template` (no place, parent `mall`, `use allow`), `plot` (parent `template`), `mall` has `use deny` | in `plot` `use` is allowed, elsewhere in `mall` refused |

## 5. What counts as which action

All actions a player or a thing can do are reduced to a few kinds. Each asks at the place of the **affected** block or entity.

A comma means: one `allow` among these flags is enough, one `deny` refuses. A `+` means: several questions, each must be permitted (4.5). "Only `build`" means that no other flag permits it; nor does `deny` on `interact` or `use` refuse it.

**Blocks**

| What happens | Flags of its own (besides `build`) |
|---|---|
| Break a block, crops included | `block-break` |
| Place a block; empty a bucket | `block-place` |
| Fill a bucket from water, lava or powder snow | `block-break` |
| Use a door, trapdoor, gate, button, lever, bell or enchanting table; read a lectern | `interact`, `use` |
| **Use a crafting table, loom, stonecutter, smithing table, cartography table, grindstone or ender chest; set a compass at a lodestone** | none: always permitted, also for strangers and with `interact` or `use` deny |
| Step on a pressure plate, tripwire or sculk sensor | `interact`, `use` (refused silently) |
| Use an anvil | `use-anvil` |
| Tilt a big dripleaf | `use-dripleaf` (refused silently) |
| Open a chest, trapped or copper chest, barrel, shulker box, furnace of any kind, hopper, dispenser, dropper, brewing stand or crafter; put into or take from a decorated pot, chiselled bookshelf, shelf or jukebox; take a book from a lectern | `chest-access` |
| Open a beacon; put food on a campfire; tune a note block; switch a daylight detector; fill a bottle at a cauldron; pick berries | `interact` |
| Turn a repeater or comparator; touch the dragon egg; eat cake; put a plant into a pot or take it out; put out a candle with the hand; edit a sign | only `build` |
| Dye a sign | only `build` + `block-place` |
| Light a candle with flint and steel | only `build` + `block-place`, `lighter` |
| Put a book on a lectern | `interact`, `use` + `block-place` |
| Put out a campfire with a shovel; empty a bucket into a cauldron; shear a beehive or a pumpkin; use bone meal | `interact` + `block-place` |
| Fill a bucket at a cauldron | `interact` + `block-break` |
| Till, strip, make a path; wax copper; fill a composter; turn a copper golem statue | `interact` + `block-place` + `block-break` |
| Put an eye into an end portal frame; make redstone ore glow (refused silently) | `block-place` + `block-break` |
| Any other right click on a block that reacts | `interact` |
| Sleep in a bed; use a bed where it explodes | `interact`, `sleep` |
| Charge or use a respawn anchor, also where it explodes | `interact`, `respawn-anchors` |
| Light something with flint and steel or a fire charge | `block-place`, `lighter` |
| Light TNT | `interact`, `tnt`; `lighter` does not count |
| Trample farmland, turtle or sniffer eggs; crack brittle ice by standing on it **[A]** | `block-trampling` (refused silently) |
| Put out one's own fire in a cauldron or in powder snow, which uses up the water or the snow [RN 7.0.3] | only `build` (refused silently) |
| Use a spawn egg on a block | `interact` + `block-place` **[A]** |

**Beings and things**

| What happens | Flags of its own (besides `build`) |
|---|---|
| Right click on an animal: feed, breed, tame, shear, dye, milk, leash, name, catch in a bucket | `interact` |
| **Trade with a villager** | none: always permitted, also with `interact` or `use` deny. The extra flag `villager-trade` refuses it ([extra flags](extra-flags.md)) |
| **Light a creeper with flint and steel** | none: always permitted, also for strangers |
| Mount a horse, a saddled pig, a boat or a minecart; sit on a cushion **[A]** | `interact`, `ride` |
| Put a harness on a happy ghast, a lead on a boat [RN 7.0.14]; give a sulfur cube a block or take it back | `interact` |
| Light the TNT inside a sulfur cube | as lighting TNT |
| Open the inventory of a chest boat, or of a horse | `chest-access` |
| Open the inventory of a chest or hopper minecart | only `build`; `chest-access` does not count |
| Place a boat or minecart | `vehicle-place`; `block-place` does not count |
| Damage or break a boat or minecart, also without destroying it [RN 7.0.13] | `vehicle-destroy`; `block-break` does not count |
| Hurt a peaceful being, among them villagers, golems, wolves, polar bears and bees; for a mob as for a player | `damage-animals` |
| Hurt a monster or a bat | always permitted |
| Hurt a player | `pvp` (5.1) |
| Turn an item in a frame | `item-frame-rotation` |
| Put an item into a frame or take it out; place or break a frame, painting or leash knot; change, hit or place an armour stand; place or hit an end crystal; place or break a cushion [T]; hit a mannequin **[A]**; give an item to an allay | only `build` |
| Throw a splash or lingering potion | `potion-splash`, permitted by default; whom it harms is asked as an attack |
| Fishing rod, lead, wind, mace or snowball that pulls or pushes an entity | as hurting this entity. The push of a mace as well: whoever may not hurt a being does not move it. For explosions see section 6. |
| Shoot at a button, a target block or a bell | `interact`, `use` |
| Shoot down a pot, a chorus flower or dripstone | `block-break` |
| Set a candle or campfire on fire with a burning arrow; light TNT with one | `block-place`, `lighter`; `interact`, `tnt` |
| Hurt somebody with a firework | as hurting them, and `firework-damage` |
| Right click on another player | always permitted |
| Take up or drop an item | `item-pickup`, `item-drop`, both permitted by default |

These rows were seen on the original [T], except the following, which come from the documentation or follow from similar rows: buckets with fluids in the world, plates, tripwire and sensors, taking a book from a lectern, the inventory of a horse, explosions of beds and anchors, trampling, paintings and leash knots, potions, rods and wind, other players, items on the ground, and "any other right click".

- **Waterlogged blocks** count as place or break of the water in them. **Buckets** are asked at the block that gets or loses the fluid, not at the one clicked: a fence or slab beyond the border is that block itself. A bucket with a being in it counts like one with a fluid.
- **An item used while sneaking** is a question of its own. That a crafting table is free for all, or `use` opens a lever, permits neither a block nor a bucket nor a being at that place.
- **A spawn egg aimed at water** instead of a block is not refused by the original [T]. `strict.spawn-eggs-on-fluids` closes that (12.14).
- **Doors, beds, tall plants:** both halves are asked; one refusal refuses all.
- **Double chests:** opening asks for both halves, and so do hoppers and everything else that moves items: a double chest over a border belongs to both sides. Placing and breaking a half asks for this half only [T].
- **A chest placed beside a single chest beyond the border** joins it, as in the original [T]. The stranger cannot open it, but whatever lies in the stranger's half drops when that half is broken. `strict.double-chests` closes that (12.14).
- **`interaction-whitelist`** (12.4): blocks and entities on this list are never protected against using, only against breaking. What makes another block of one, such as stripping, tilling, dyeing a sign or lighting something, is not using it here **[A]**.
- **`build deny`** refuses every row that `build` decides, for everybody, except where a flag of the row says allow.
- **What a player does in the air** (eating, throwing a snowball) is not asked here, but where it hits.
- **`use` allow opens doors but not chests;** `chest-access allow` opens chests but not doors. `interact allow` opens everything that names `interact` above, mounting included [T], but no contents [RN 7.0.3].

### 5.1 Players against players

- The attacker is the subject, the victim's place the affected place. In addition, a `pvp` value of deny at the **attacker's** place refuses, so nobody shoots out of a safe zone.
- Counts as attack: hitting, each target of a spear, arrows, tridents, snowballs and eggs, fireworks, harmful potions and clouds, TNT lit or an end crystal struck by a player, tamed wolves, lightning from a channelling trident, thorns, wind charges, fishing rods. Lava and fire do not: they are blocks, decided when they are placed.
- Hurting oneself is always permitted.
- If the `pvp` flag is not set, `build` decides, as for every protection flag [F]. In a region without flags that means [T]: **a member may hit everybody there, strangers too; a stranger may hit nobody, not even another stranger.** Only the attacker's membership at the victim's place counts: a stranger standing inside may hit somebody outside.
- Before SoulGuard refuses, it asks other plugins through an event; one of them may permit the hit after all (17.3).

## 6. Edge cases at region borders

The rule behind all rows: the subject is a place or a player, and each **affected block** is asked on its own.

| Case | What happens |
|---|---|
| **Piston** pushes or pulls | Whatever stands behind it: slime, honey, flying machines. Every moved block is asked at its old and new place, every broken one at its place. One refusal stops the whole movement. `pistons deny` at the piston or at a moved block stops it, too. Pulling by a sticky piston is asked in the same way. Slime and honey machines, pistons moving pistons, and several pistons at once are the same case. |
| Piston from a parent region into its child | Permitted; the other direction is not, unless `nonplayer-protection-domains` joins them. |
| **Water and lava** flow across a border | Only with `high-frequency-flags`. `water-flow`, `lava-flow` deny: not into a place with this value. With `protect-against-liquid-flow` too: the source place must be a member of the target place. Without both settings water flows everywhere, as in the original. |
| Lava lights something | `lava-fire` at the place of the fire (`high-frequency-flags` needed). |
| Water and lava make stone | `lava-harden` at the place of the new block. |
| Water washes away a block | The settings `disable-water-damage-blocks`; otherwise as a flow into this place. |
| **Bucket** from outside, aimed inside | The player is the subject, the place of the fluid counts. |
| **Dispenser** at a border | The dispenser's place is the subject. Asked at the block in front: water, lava and powder snow buckets, fire, bone meal, shulker boxes, boats, minecarts, armour stands, spawn eggs, TNT, wind charges, buckets with beings, and any item whose data (`dispense_behavior`, since 26.4) makes a dispenser place, light, change or create something; shears, saddles and armour ask at the being. Players are dressed without being asked, it takes nothing from anybody. Arrows and potions from it carry its place as the subject. |
| **Hopper** pulls or pushes over a border | The hopper's place is the subject, the container's place is asked with `chest-access`. If refused, nothing moves and the hopper **breaks** (`break-hoppers-on-denied-move`, on by default), so that it does not keep trying; not while the world is closed (2.7). Droppers and crafters that put something into a container count the same, but stay whole. Between two hoppers the one that moves the item is asked. `ignore-hopper-item-move-events` switches this check off. |
| **Container over a border** (double chest) | Asked at both halves, whichever half the hopper touches [T]. |
| **Copper golem** carries items | The original does not hold it up: a golem and a chest outside empty a copper chest inside [T]. `strict.copper-golems` closes that (12.14). |
| **Dragon egg** that jumps when touched | The original asks only for the click **[A]**. `strict.dragon-eggs` asks for the place it jumps to as well (12.14). |
| **Jukebox** under a chest changes its disc with one from the chest (26.4) | Not held up **[A]**, also over a border. `strict.jukeboxes` closes that (12.14). |
| Hopper minecart | Takes items out of a container as an **unknown subject:** in a protected region it gets nothing, **not even in its own region** and no matter who placed it, unless `chest-access`, `build` or `passthrough` allow it. Containers outside all regions it may empty, also from inside a region. The minecart never breaks [T]. |
| Hopper block and hopper minecart | As between two containers: a hopper outside that would pull from a minecart inside or push into it is refused and breaks [T]. |
| Hopper takes an item lying on the ground | Permitted, also over a border [T]. `strict.hoppers-taking-items` closes that (12.14); an item that has fallen into the hopper lies at the hopper's own place. |
| **Explosion** | First its own flag (table below) at its centre: deny means that no block breaks, but the explosion happens, and whom it hurts and pushes is asked where they are [T]. With TNT the centre does not matter, only the place of each block [T]. Then each block it would destroy is asked with the explosion's subject, and blocks that are refused stay. The rest breaks as usual. **Creepers are stricter:** if only one of these blocks lies where `creeper-explosion` is deny, the creeper destroys nothing at all, outside neither; with TNT and `tnt` deny the blocks outside do break [T]. For the other explosions we do as for creepers **[A]**, except for wind (below), which breaks nothing. An explosion that lights fires (bed, ghast) is asked again for each fire with the same subject, and lights none if none of its blocks breaks **[A]**. So a TNT cannon outside breaks nothing inside, one inside works [T]. |
| **Explosion hurts beings and things** (animals, armour stands, frames, cushions, boats, minecarts) | Each is asked at its own place with the explosion's subject, as if that subject hit it. TNT outside harms none of them inside [T]. In addition, with `explosion-flags-block-entity-damage` (on by default) the explosion's flag at the place of the being also protects it, but not `tnt` and `wind-charge-burst`, which are about blocks alone [T]; `strict.explosions` adds them (12.14). Players: `pvp`, if another player caused it, and `mob-damage` for creepers. |
| **Explosion pushes** | Whom it may not hurt it does not push. Players in creative mode, who are not hurt, are pushed whatever the flag of the explosion says; only `breeze-charge-explosion` keeps everybody from being pushed. If another player is behind it, `pvp` decides, for wind as well. Whoever throws a wind charge can always jump with it [T]. |
| **Falling blocks** of every kind: sand, gravel, anvils, concrete powder, dripstone, sulfur spikes, icicles, scaffolding, the dragon egg | The place it fell from is the subject; where it lands is asked with `block-place`. If refused, it drops as an item, so nobody loses it [T]. A block thrown by TNT or slime, or falling through an end portal, is the same case. |
| **Arrow, trident, snowball** from outside | The shooter is the subject; asked is what it hits: a being, a frame, a painting, a button, a chorus flower, a pot, a target block, TNT that a burning arrow would light. A refused hit does nothing, not even press the button; at a block the shot flies on. |
| **Wind** that moves doors, trapdoors, gates, buttons and levers or blows out candles | Each is asked at its own place; where it bursts does not matter [T]. **A player's or dispenser's wind charge:** `interact`, `use`, `wind-charge-burst` in one question, so one deny keeps them shut for everybody, one allow opens them for strangers, too, and without a flag members' wind moves them [T]. **A breeze's:** moves them wherever the breeze stands, unless `breeze-charge-explosion`, `interact` or `use` is deny [T]. **The gust of a mace** ("wind burst"): an explosion like others, moves them whoever has the mace, unless `other-explosion` or `block-break` is deny [T]. `strict.explosions` asks for the right to use them with breezes and maces as well (12.14). **About candles `use` and `interact` say nothing** [T]: only `wind-charge-burst` or `breeze-charge-explosion` decides, for a mace `other-explosion` and `block-break`, and with `strict.explosions` who may build. |
| Projectile without a known shooter | Its place of launch is the subject. |
| **Fire** spreads | The burning block's place is the subject. `fire-spread` at the place that would burn (`high-frequency-flags` needed). |
| **Trees and huge mushrooms** | Only the blocks a subject may not place are left out. The subject is the sapling's place or, with bone meal, the player. If the sapling itself may not go, nothing grows. |
| **Sponge** beside a border | Soaks up the water beyond it, too, as in the original [T]. `strict.sponges` closes that (12.14). |
| **Bone meal** on grass, moss, nylium, coral, sea grass, also from a dispenser | As trees: only what would grow beyond the border is left out [T]. Both halves of a tall plant grow or none, and so does a plant that gets higher, such as kelp or a dripleaf. If nothing may grow, a player keeps the bone meal. For a dispenser the block in front of it is the subject, because Soulshale does not name the dispenser. |
| Ice under a player or a cold sulfur cube (26.4) | `frosted-ice-form` at the place of the ice; the cube counts by its place. |
| Grass, vines, mycelium, sculk spreading over a border | Only the flags of section 7.4 count, not the border. `strict.spreading` closes that (12.14), also for the fruit of melons and pumpkins, which belongs to its stem. |
| **Vehicles** | A boat or minecart belongs to where it is. A stranger may neither ride, push it by hitting nor break it inside. A moving empty minecart may roll in and out, and walking into it pushes it **[A]** (`strict.pushing-vehicles`, 12.14). A boat that breaks lily pads: the rider is the subject [RN 7.0.1]. |
| **Player in a vehicle** at a border with `entry deny` | The vehicle stops at the border and the player gets off at the last permitted place. |
| **Enderman, ravager, wither, zombie at a door** | The mob's place is the subject, plus its own flag or setting. |
| **Cobwebs of somebody who dies with the effect "weaving"** | `block-place`; a player is asked as themselves. |
| **Mob that comes from outside** and changes blocks | Counts as a member of the place where it now stands; with `use-entity-origin` as one of the place where it was created. So a creeper that walked in destroys blocks, but not while it hunts a stranger; if it hunts a member, it does [T]. |
| **Nether portal** | With `nether-portal-protection` (on): if arriving would make a new portal where the traveller may not build, the journey is refused. |
| **Lightning** | `lightning` at the place: deny means no bolt; its fire is asked at each fire block. A trident's thrower is the subject for beings it hurts or changes, such as a villager that becomes a witch **[A]**. *Soulshale does not say which bolt changed a being; until then `mob-spawning` and `deny-spawn` decide whether the new being appears, and the old one stays if not.* |
| Leash across a border | Leading an animal out needs `interact` at the animal's place when leashing it; walking out with it afterwards is permitted **[A]**. |
| **Item thrown over a border** | `item-drop` at the thrower's place, `item-pickup` at the taker's. |
| Command blocks, other plugins, `/setblock`, `/fill` | Not held up. SoulEdit and others that ask Soulshale's protection service get an answer (17.1). |
| Two worlds with the same coordinates | Regions belong to one world, never to both. |

**Flag of an explosion by its cause**

| Cause | Flag | Setting for the whole world (12.6) |
|---|---|---|
| Creeper | `creeper-explosion` | `block-creeper-explosions`, `…-block-damage` |
| TNT, TNT minecart, sulfur cube with TNT [T] | `tnt` | `block-tnt`, `block-tnt-block-damage` |
| Ghast fireball | `ghast-fireball` | `block-fireball-explosions`, `…-block-damage` |
| Wither skull | `ghast-fireball` | `block-wither-skull-explosions`, `…-block-damage` |
| Wither itself | `wither-damage` | `block-wither-explosions`, `…-block-damage` |
| Ender dragon | `enderdragon-block-damage` | `block-enderdragon-block-damage` |
| Breeze | `breeze-charge-explosion` | `block-windcharge-explosions` **[A]** |
| Wind charge of a player or dispenser | `wind-charge-burst` for doors and buttons, with `use` and `interact`; pushing players: only `pvp` | `block-windcharge-explosions` |
| Bed, respawn anchor, end crystal, everything else | `other-explosion` | `block-other-explosions` |

## 7. Flags

- **Values:** state = `allow` or `deny`; `none` or no value removes the flag. Number, decimal number, text, true/false, place, list (comma separated).
- **Default** is what holds if no region says anything; "build" means: the `build` answer decides (4.4).
- **Group** is what holds without `-g`. Everything is `all` except `entry`, `exit` (`nonmembers`) and `spawn` (`members`). `nonplayer-protection-domains` has none.
- **Whom:** P = the acting or affected player, T = places and things as well, N = nature, no subject.
- Which event of Soulshale serves each flag stands in the architecture plan, section 4.1.

### 7.1 Overrides

| Flag | Value | Default | Whom | Importance | What it does |
|---|---|---|---|---|---|
| `passthrough` | state | deny; on `__global__` allow | P T | common | allow: the region protects nothing, its other flags still work. Says nothing about walking through. |
| `nonplayer-protection-domains` | list of names | empty | T | rare | Regions with a common name share their things: pistons, water, dispensers may work across their border. Between a region and `__global__` this works only from the region outwards [G]. |

### 7.2 Protection

| Flag | Value | Default | Whom | Importance | What it does |
|---|---|---|---|---|---|
| `build` | state | membership | P T | common | Everything in section 5 at once. `deny` also stops members, pistons, falling sand. |
| `interact` | state | build | P T | common | Using blocks and beings, mounting included; not contents. |
| `block-break`, `block-place` | state | build | P T | common | Breaking, placing. |
| `use` | state | build | P T | common | Doors, buttons, tables and the like. |
| `damage-animals` | state | build | P T | common | Hurting peaceful beings. |
| `chest-access` | state | build | P T | common | Contents of blocks and vehicles. |
| `ride` | state | build | P | common | Mounting. An unsaddled pig or strider is not a mount [RN 7.0.1, 7.0.4]. |
| `pvp` | state | build | P | common | Section 5.1. Deny also holds for players with bypass. |
| `sleep` | state | build | P | common | Beds, also where they explode. |
| `respawn-anchors` | state | build | P | rare | Respawn anchors, also where they explode. |
| `tnt` | state | build | P T | common | Lighting TNT, its explosion and damage. |
| `vehicle-place`, `vehicle-destroy` | state | build | P T | common | Boats and minecarts. |
| `lighter` | state | build | P | common | Flint and steel, fire charge. |
| `block-trampling` | state | build | P T | common | Farmland, turtle and sniffer eggs. |
| `frosted-ice-form` | state | build | P | rare | Ice of the frost walker enchantment. |
| `item-frame-rotation` | state | build | P | rare | Turning items in frames. |
| `firework-damage` | state | build | P T | rare | Damage by fireworks. |
| `use-anvil` | state | build | P | rare | Anvils. |
| `use-dripleaf` | state | build | P T | rare | Tilting big dripleaves. |
| `wind-charge-burst` | state | build | P T | rare | Burst of a thrown wind charge. Only in the release notes [RN 7.0.11]. |

### 7.3 Mobs, fire, explosions

| Flag | Value | Default | Whom | Importance | What it does |
|---|---|---|---|---|---|
| `creeper-explosion` | state | allow | T | common | Creepers. |
| `enderdragon-block-damage` | state | allow | T | rare | Dragon breaking blocks. |
| `ghast-fireball` | state | allow | T | common | Ghast fireballs and wither skulls. Not the small fire of blazes [RN 5.7.1]. |
| `wither-damage` | state | allow | T | rare | Explosion and block breaking of the wither itself. |
| `breeze-charge-explosion` | state | allow | T | rare | Wind charge of a breeze. Only in the release notes [RN 7.0.11]. |
| `other-explosion` | state | allow | T | common | All other explosions, plugins included. |
| `fire-spread` | state | allow | N | common | Fire spreading and burning blocks away. `high-frequency-flags`. |
| `enderman-grief` | state | allow | T | common | Endermen taking and placing blocks. |
| `snowman-trails` | state | allow | T | rare | Snow golem trails. |
| `ravager-grief` | state | allow | T | rare | Ravagers breaking blocks. |
| `mob-damage` | state | allow | P | common | Mobs hurting players, their potions and arrows included. |
| `mob-spawning` | state | allow | N | common | Any new mob, also by egg, spawner, command. |
| `deny-spawn` | list of entity types | empty | N | common | These types do not appear. |
| `entity-painting-destroy`, `entity-item-frame-destroy` | state | allow | T | rare | Mobs and things breaking paintings or frames; players: `block-break`. |

### 7.4 Nature

All are state flags with default allow, for nature without a subject. Existing plants and blocks stay as they are.

| Flag | Importance | What it does |
|---|---|---|
| `lava-fire` | common | Lava lighting fires. `high-frequency-flags`. |
| `lightning` | rare | Lightning, also by trident and command **[A]**. |
| `water-flow`, `lava-flow` | common | Flowing into this place, waterlogged blocks included. `high-frequency-flags`. |
| `lava-harden` | rare | Cobblestone, stone, obsidian, basalt from lava. Only in the release notes [RN 7.0.18]. |
| `snow-fall`, `snow-melt` | common | Snow layers. |
| `ice-form`, `ice-melt` | common | Ice. |
| `frosted-ice-melt` | rare | Ice of the frost walker enchantment melting. |
| `mushroom-growth` | rare | Mushrooms spreading. |
| `leaf-decay` | common | Leaves. |
| `grass-growth`, `mycelium-spread` | rare | Grass, mycelium. |
| `vine-growth` | common | Vines, cave and nether vines, kelp. |
| `rock-growth` | rare | Dripstone, budding amethyst. |
| `sculk-growth` | rare | Sculk and what grows from it. |
| `crop-growth` | rare | Crops, stems, sugar cane, cactus, bamboo, berries, cocoa, nether wart, chorus **[A]**. |
| `soil-dry` | rare | Farmland turning to dirt because it is dry. |
| `moisture-change` | rare | Any change of farmland's moisture. Only in the release notes [RN 7.0.11]. |
| `coral-fade` | rare | Coral dying without water. |
| `copper-fade` | rare | Copper weathering. |

### 7.5 Movement

| Flag | Value | Default | Importance | What it does |
|---|---|---|---|---|
| `entry`, `exit` | state | allow; group `nonmembers` | common | Walking, riding, flying, teleporting in or out (section 8). |
| `exit-via-teleport` | state | allow | rare | Whether a teleport out works although `exit` says no. |
| `exit-override` | true/false | false | rare | At the target: may be entered from a region with `exit deny`. |
| `entry-deny-message`, `exit-deny-message` | text | our text | common | Empty: silence. |
| `notify-enter`, `notify-leave` | true/false | false | rare | Tells everybody with `soulguard.notify`. |
| `greeting`, `farewell` | text | none | common | Chat line. |
| `greeting-title`, `farewell-title` | text | none | common | Title, after `\n` the subtitle. |
| `enderpearl`, `chorus-fruit-teleport` | state | allow | common | Asked where the player stands and where it would land. |
| `teleport` | place | none | common | Target of `/rg teleport`. |
| `spawn` | place | none; group `members` | common | Target of `/rg teleport -s` and place of respawn for who dies in the region. |
| `teleport-message` | text | our text | rare | After `/rg teleport`. |

### 7.6 Map making and chat

| Flag | Value | Default | Importance | What it does |
|---|---|---|---|---|
| `item-pickup`, `item-drop` | state | allow | common | Items; pickup also for allays and arrows. |
| `exp-drops` | state | allow | common | Experience from mobs, blocks (also in explosions), furnaces (results taken, or the furnace broken), grindstones, fishing, bottles, breeding, trading. Villagers gain their levels all the same. A grindstone still takes the enchantment, which is then gone without experience for it. Where no player is known (bottles, broken furnaces, explosions), groups of the flag count as for somebody who is no member. Not from breeding turtles, frogs and sniffers, whose experience Soulshale does not report. |
| `deny-message` | text | our text | common | Section 2.6. |
| `invincible` | state | none | common | allow: no damage of any kind. deny: takes `/god` away inside, except with `soulguard.god.override-regions`. |
| `fall-damage` | state | allow | common | Falling, also flying into a wall [RN 6.2.1]. |
| `game-mode` | game mode | none | common | Set on entering, the earlier one returns on leaving. |
| `time-lock` | text | none | common | `0` to `24000` or `+n`, `-n` relative to the world. |
| `weather-lock` | `clear`, `rain` | none | common | `downfall` is accepted, too. Only what the player sees. |
| `natural-health-regen`, `natural-hunger-drain` | state | allow | rare | Healing by a full food bar or peaceful difficulty; getting hungry. |
| `heal-delay` | whole number | 0 = off | common | Seconds between two steps. |
| `heal-amount` | whole number | 0 | common | Half hearts per step; negative hurts. |
| `heal-min-health`, `heal-max-health` | decimal | 0; the player's maximum | rare | Limits of a step. |
| `feed-delay`, `feed-amount`, `feed-min-hunger`, `feed-max-hunger` | whole number | 0; 0; 0; 20 | common | The same for food. |
| `blocked-cmds`, `allowed-cmds` | list | none | common | Section 8.6. |
| `pistons` | state | allow | common | Pistons that work in or into the region. |
| `send-chat`, `receive-chat` | state | allow | common | Section 8.6. |
| `potion-splash` | state | allow **[A]** | common | Splash and lingering potions; a harmful one is also asked as an attack. |

Healing and feeding steps raise but never lower the value of a player who is invincible or in creative mode [RN 6.2.1].

### 7.7 Setting flags

- Texts: everything behind the flag name, `\n` for a new line. `-e` sets an empty text or list, which differs from "not set": it hides the value of a region below.
- Places: `here`, or `x,y,z`, optionally with view direction `x,y,z,yaw,pitch` [T]; the world is the region's. With `location-flags-only-inside-regions` they must lie inside, except with `soulguard.region.locationoverride.<region>`.
- A list can be changed as a whole only, as in the original.
- Names of other versions are accepted if there is exactly one meaning: `greeting` and `greet`, `farewell` and `leave` are **not** guessed; an unknown flag is an error with up to three similar names.

## 8. Movement and what is kept per player

### 8.1 Entering and leaving

- SoulGuard looks when a player reaches another block, not when it turns its head. It compares the regions at the old and new place; if they are the same, nothing happens, except with `entry deny` (next point).
- **Entry:** if `entry` at the new block is deny, the step is refused, whether the region is new for the player or not [T]. **Exit:** if the player leaves at least one region and `exit` at the old place is deny, it is refused, unless the new place has `exit-override = true`.
- Refused: the player is set back to the last permitted place, facing the same way, with the message of the flag. A vehicle stops and the player gets off. This also catches mounts and seats that other plugins make.
- **Riders:** horses, camels, pigs, striders, nautiluses, happy ghasts and boats somebody steers are asked before each step, for every player on them, also for those who sit on somebody else. If one of them may not go on, nobody moves; only who may not gets off, so the others can go on. **Over more than three blocks of air nobody is made to get off:** a happy ghast just stops there, because the fall would kill its rider. Minecarts and boats that drift tell of a step only when it is done, so they are put back to where they were.
- **Getting on and off:** `entry` is asked at the place of the boat, minecart, animal, cushion or bed before the player gets on it, and where the player lands when getting off. So a seat just behind the border is no way in.
- **Teleports** are asked at the target before they happen, also those by a command of the console [T]; `exit` counts only if `exit-via-teleport` is deny. Ender pearl and chorus fruit have their own flags in addition. A refused chorus fruit is eaten. `use-player-teleports = false` leaves teleports out. A refused pearl is not given back **[A]**.
- **Already inside** when `entry` becomes deny, or joining there: the player may stay, but **every step onto another block where `entry` is deny is refused, with the message, also on the way out** [T]. Only from the outermost block can the player step out; a teleport out works. `flushstates` changes nothing about it. The same holds for a step into a neighbouring region with `entry deny`.
- **Dying** and respawning never fail because of `entry` or `exit`.
- Players with bypass are not held up, but see greetings.

### 8.2 Messages on the way

- Greeting, farewell and titles come when the value at the new place differs from the one at the old place. Two neighbouring regions with the same text cause no message [F].
- They also come after respawning in the region. They do not come on joining the server inside it, nor when somebody changes the text while the player stands there [T].
- Order: farewell of the old place, then greeting of the new one [RN 6.2.1].
- With `titles-always-use-default-times` (on) the title gets the usual times, so that another plugin's settings do not shorten it.

### 8.3 What a region changes in the player

- `game-mode`, `time-lock`, `weather-lock` change on entering and go back on leaving, on logout, on changing the flag, and when SoulGuard is switched off. The earlier game mode is stored on disk, so a crash inside does not leave a player in creative mode (difference, section 20).
- A change of game mode by command inside the region works, but on leaving the player still gets the mode from before entering [T].
- Healing and feeding run once per second and only for players who stand in a region with these flags.

### 8.4 God mode

- `/god` holds until logout or `/ungod`. `auto-invincible` gives it on joining to those with the permission `soulguard.auto-invincible`.
- An invincible player takes no damage, does not burn, starve or drown.
- The flag `invincible` deny takes god mode away at this place, except from those with `soulguard.god.override-regions`.
- With `invincibility-removes-mobs` a mob that attacks someone who is invincible because of a **region** disappears.

### 8.5 Respawn

If a player dies in a region with `spawn` and belongs to its group, it respawns there. Beds and anchors rank below that; who does not belong to the group respawns at the bed [T].

### 8.6 Commands and chat

- `blocked-cmds`: the listed commands do not work here. `allowed-cmds`: only the listed ones work. If both hold, a command must be in the second and not in the first.
- An entry matches whole words from the beginning: `/tp` also covers `/tp Kim` but not `/tpa`; `/region flag` covers only this subcommand. `/minecraft:tp` counts as `/tp`. Aliases must be listed on their own: `/msg` stops neither `/tell` nor `/w` [T].
- Spaces between slash and name are left out first, so `/ tp` counts as `/tp`. Entries are stored in lower case and with a slash, `Msg` becomes `/msg`; upper and lower case of the typed command do not matter. An entry with a namespace (`/minecraft:msg`) never matches anything [T]; `/rg flag` says so and names the form without it.
- `/soulguard` and `/rg bypass` are never blocked for those who have the permission for them (difference, section 20).
- `send-chat deny`: the player's messages do not go out. `receive-chat deny`: the player gets none. If nobody is left to receive one, it is not sent at all; with `cancel-chat-without-recipients = false` it is still passed on (console, chat bridges).
- Private messages (`/msg`) are commands, not chat.

## 9. Region commands

All below `/region` and `/rg`. "Standing" means: without id, the region at the player's place (2.3). Permissions of single regions: section 25.

### 9.1 Making and changing

> **`/rg define <id> [owners…] [-w <world>] [-g] [-n] [-b <box>]`** (`create`, `def`, `d`) · `soulguard.region.define` · common · world

Makes a region from the sender's selection. `-g`: without a place, as a template. `-b x1,y1,z1,x2,y2,z2`: the box with these corners instead of a selection; this is ours, so that the command works from the console, in scripts and without SoulEdit. If the id exists, the command refuses and names `redefine` [T]. The answer says the size, warns if the region overlaps others, and hints at Vanilla's spawn protection if it lies there [RN 7.0.2]. A new region protects at once.

> **`/rg redefine <id> [-w] [-g] [-b <box>]`** (`update`, `move`) · `soulguard.region.redefine.<region>` · common · world

New shape, everything else stays: owners, members, flags, priority, parent, children. `-g` takes its place away.

> **`/rg claim <id>`** · `soulguard.region.claim` · common · player

Section 10.

> **`/rg remove <id> [-w] [-f | -u]`** (`rem`, `delete`, `del`) · `soulguard.region.remove.<region>` · common · world

`-f` with all children, `-u` children lose their parent. A region with children needs one of the two, never both. Removing `__global__` empties it.

### 9.2 People, rank, parent

> **`/rg addmember <id> <who…> [-w] [-n]`** (`addmem`, `am`) · `soulguard.region.addmember.<region>` · common · world

> **`/rg addowner <id> <who…> [-w] [-n]`** (`ao`) · `soulguard.region.addowner.<region>` · common · world

> **`/rg removemember <id> <who…> [-w] [-a] [-n]`** (`remmember`, `removemem`, `remmem`, `rm`) · `soulguard.region.removemember.<region>` · common · world

> **`/rg removeowner <id> <who…> [-w] [-a] [-n]`** (`remowner`, `ro`) · `soulguard.region.removeowner.<region>` · common · world

`-a` removes all. The change holds from the next action on, also for players inside. Adding someone twice is no error. Owners or members on `__global__` make it protect the world (3.4); the answer says so.

> **`/rg setpriority <id> <number> [-w]`** (`priority`, `pri`) · `soulguard.region.setpriority.<region>` · common · world

> **`/rg setparent <id> [parent] [-w]`** (`parent`, `par`) · `soulguard.region.setparent.<region>` · common · world

Without a parent it is taken away. The sender needs the permission for the parent as well **[A]**.

### 9.3 Flags

> **`/rg flag <id> <flag> [value] [-w] [-g <group>] [-e]`** (`f`) · section 25 · common · world

Without a value: removes the flag and its group. With `-g` and without a value: changes only the group; if the flag has no value yet, the group is kept and holds as soon as it gets one [T]. `-e`: section 7.7. The answer hints at what is often wrong: `build` on a region, a flag that needs `high-frequency-flags`, or a group on `__global__`.

> **`/rg flags [id] [-w] [-p <page>]`** · `soulguard.region.info.<region>` · common · world

Clickable list of all flags in the order of section 7: set, inherited and default values look different; a click fills in the command.

### 9.4 Looking and going

> **`/rg info [id] [-w] [-u] [-s]`** (`i`) · `soulguard.region.info.<region>` · common · any

Shape and size, priority, parents, owners, members, flags. `-u`: UUIDs instead of names; `-s`: also selects it.

> **`/rg list [page] [-w] [-p <player>] [-i <text>] [-s]`** · `soulguard.region.list` or `soulguard.region.list.own` · common · world

`-p` only of this player, `-i` only ids with this text, `-s` only those that touch the selection. Who has only the `.own` permission sees their own ones.

> **`/rg select [id] [-w]`** (`sel`, `s`) · `soulguard.region.select.<region>` · common · player

Makes the region the player's SoulEdit selection. Not for regions without a place. Without SoulEdit, or a plugin that answers in the same way, it says that nothing keeps selections.

> **`/rg teleport <id> [-w] [-s] [-c]`** (`tp`) · `soulguard.region.teleport.<region>` · common · player

To the `teleport` place, with `-s` to `spawn`, of the region or else of a parent, whatever group the flag has; without such a place it is an error that names the flag. `-c`: to the middle of the box around it, only in spectator mode and with `soulguard.region.teleportcenter.<region>` as well. Not both switches. It is a teleport like any other, so the target's `entry` is asked: if it is deny, the teleport fails [T], and whoever refuses it says why. After arriving comes our text, or `teleport-message` of the region; an empty one is silence.

> **Region wand** · `soulguard.region.wand` · common · player

Right click with the item from `regions.wand` (leather) in the main hand on a block lists the regions there, those with the highest priority first and each clickable for `/rg info`, and says whether the player may build. Whoever has the bypass permission learns that no region holds them up. The click does nothing else. `minecraft:air` switches the wand off **[A]**.

> **`/rg bypass [on | off]`** (`toggle-bypass`) · `soulguard.region.toggle-bypass` · common · player

Switches the own bypass until logout, in all worlds at once; without a word it changes to the other state. Needs the bypass permission for at least one world as well; switching it on in a world without that permission says so. After joining it is on, unless `disable-bypass-by-default` is set. With `announce-bypass-status` those who may pass regions are told on joining.

### 9.5 Data

> **`/rg load [-w]`** (`reload`), **`/rg save [-w]`** (`write`) · `soulguard.region.load`, `soulguard.region.save` · common · any

Without `-w` the player's world, from the console all worlds [RN 5.9]. Both work in the background. `load` first asks for `/rg load -f` if changes are not yet saved (difference, section 20).

> **`/rg takeback [folder] [-w]`** · `soulguard.region.takeback` · rare · any

Brings back regions that were put aside because another world came under the same name with `new-world-starts-empty` (16.1): those put aside last, or those in the named folder of `other-worlds`. The present ones are put aside in exchange. Our own addition.

> **`/rg migrateheights [-w]`** · `soulguard.region.migrateheights` · rare · world

Regions from height 0 or lower up to 255 or higher (the borders before Minecraft 1.18) are stretched to the full height of the world. In the background, after the regions were saved and the file was copied to the backups; if that fails, nothing changes.

> **`/rg migrateuuid`** · `soulguard.region.migrateuuid` · rare · any

Turns names of owners and members in all worlds into UUIDs, in the background and after a copy of each file that changes; `keep-names-that-lack-uuids` says what happens to names no player has. If Mojang does not answer for a name, it stays in any case, and the answer says so. `perform-on-next-start` does the same once at the start and is set to false in the file afterwards; if a name got no answer or a world is closed, the next start tries again.

`/rg migratedb` does not exist, because there is only one form of storage (section 20).

## 10. Claiming

`/rg claim <id>` makes a region from the player's selection with the player as owner [CL], in the world that counts without `-w` (2.3). It is refused if

1. the id exists already (also with other upper and lower case),
2. the player has reached the number of regions from `max-region-count-per-player`; the largest number of the player's groups counts, else `default` (7). Regions the player owns in this world count, not memberships; also those owned through a permission group or a parent,
3. the volume is larger than `max-claim-volume` (30,000 blocks),
4. it overlaps a region the player does not own, also through a group or a parent; the answer does not name it, or
5. `claim-only-inside-existing-regions` is on and it does not touch a region the player owns.

- `soulguard.region.unlimited` lifts 2 and 3.
- The number is asked for claims only. Whoever is made an owner by others can own more, as in the original; `strict.limit-added-owners` closes that (12.14).
- Regions without a place and `__global__` do not count as overlapping. **[A]** Regions with `passthrough allow` do.
- `set-parent-on-claim` gives the new region a parent. If this parent does not exist, the claim is refused with a message, and the console says so **[A]**.
- **Polygons** count with their exact outline here; the original does not fully support them [CL] (difference, section 20).
- Two claims at the same moment: one after the other, the second sees the first.

## 11. Other commands

### 11.1 For players

| Command | Permission | Importance | Effect |
|---|---|---|---|
| `/god [player] [-s]`, `/ungod [player] [-s]` | `soulguard.god`, `soulguard.god.other` | common | Invincible on, off. `-s`: without a message to the other player. |
| `/heal [player] [-s]` | `soulguard.heal`, `.other` | common | Health, food and saturation full [RN 6.2.1]. |
| `/slay [player] [-s]` | `soulguard.slay`, `.other` | common | Kills, also invincible players. Whoever is dead already is not named in the answer. |
| `/locate [player]` | `soulguard.locate` | rare | Compass points to this player, without a name to the spawn. More below [T]. |
| `/stack` (`/;`) | `soulguard.stack` | common | Joins equal stacks in the inventory up to their normal size. Items with other data stay apart. Nothing is lost if the inventory changes meanwhile. |

**`/locate`** sets only the sender's compass, to the block the player stands on at that moment; it does not follow them. It may be oneself, and somebody in another world: there the compass spins, as the game does it. Without a name it points to the spawn of the world the sender is in. It lasts until the sender dies, changes the world or leaves, or until `/setworldspawn`. The console cannot use it. All of this [T]. A Soulshale without the calls for it does not load this version at all and says so in the console; where only a WebAssembly layer withholds them, the answer says so and nothing changes.

With `.other` alone one can also use the command on oneself **[A]**. The console must name a player. With `-s` only the others read nothing, the sender still gets the answer. `/stack` leaves armour and the other hand alone.

### 11.2 In an emergency

| Command | Permission | Importance | Effect |
|---|---|---|---|
| `/stopfire [world]`, `/allowfire [world]` | `soulguard.fire-toggle.stop` | common | Fire no longer spreads in this world, until `/allowfire` or a restart. Everybody is told. Works also while the regions of the world cannot be read. A world that is unloaded and comes back begins without it. |
| `/stoplag` (`/halt-activity`, `/haltactivity`) `[confirm] [-c] [-i] [-s]` | `soulguard.halt-activity` | rare | Only with `confirm`, otherwise it says what it does and how to agree. Removes from all worlds, and from chunks as they load: living beings unless tame (named ones, villagers and mannequins too), lying items, experience, lit TNT, TNT minecarts, falling blocks. What is tame, armour stands, frames, displays, boats, other minecarts, crystals and arrows stay. Until `-c` or a restart no living being and no armour stand appears, not even tame or by command; fluids do not flow, blocks do not react to redstone, and what loses its hold stays. Sand falls, items and TNT still appear. `-i` shows the state, `-s` tells only the sender. Told are the console and players with the permission; more than ten removed from a world are counted for the sender [T]. |

### 11.3 `/soulguard`

| Command | Permission | Importance | Effect |
|---|---|---|---|
| `/soulguard version` | everybody with one SoulGuard permission | common | Version, Soulshale's version. |
| `/soulguard reload` | `soulguard.reload` | common | Settings of the server and of every world, texts, blacklist, regions (12.1). Regions that are not in the file yet are saved before. |
| `/soulguard flushstates [player]` (`clearstates`) | `soulguard.flushstates` | rare | Forgets what is kept per player, looks afresh. God mode, `/rg bypass` and the earlier game mode stay, because the player or an admin has chosen them. |
| `/soulguard running` (`queue`) | `soulguard.running` | rare | Background work: name lookups, loading, saving, import. |
| `/soulguard report` | `soulguard.report` | rare | Writes a file for support, `reports/report-<time>.toml` in SoulGuard's folder: versions, plugins, how many players and regions there are, how often each flag is set, the settings that differ from the defaults, and the last kinds of errors. No names of players, groups, worlds or regions, no addresses, no texts: a setting is shown only if it is a switch, a number or an id of the game, of any other only that it was changed. Without upload. |
| `/soulguard why [player] [action]` | `soulguard.debug` | common | **Ours, in place of `/wg debug test…`:** explains for the block or being in the crosshairs what SoulGuard would decide and which region, flag and priority decide it. Up to 20 blocks away; for the item in the player's main hand. Without an action everything that fits: `break`, `place`, `use` for a block, `use`, `hurt` for a being. `-t` takes the crosshairs of the player named. Changes nothing and asks no other plugin. The names `debug testbreak`, `testplace`, `testinteract`, `testdamage` lead to it. |
| `/soulguard import [folder] [-w <old>=<new>] [-n] [-f]` | `soulguard.import` | common | **Ours:** takes over WorldGuard's data, section 16.3. |

## 12. Settings

### 12.1 Files

- `config.toml` in SoulGuard's folder holds the settings for all worlds; `worlds/<world>/config.toml` holds only what differs in one world. A key marked **S** exists only for the whole server.
- Sections and keys have the same names as in the original, so that its documentation and guides still help. The format is TOML instead of YAML, as in all our plugins (difference, section 20). Each key in the shipped file has a comment of ours.
- `/soulguard reload` takes over changes of all files at once while the server runs, also `regions.enable`. A wrong value: the message names file, key and line, and all settings stay as they were. Only `op-permissions` waits for a restart; the answer says so if it was changed.
- Lists of blocks, items, beings and effects use Minecraft's names (`minecraft:` may be left out). Tags such as `#minecraft:logs` are allowed, too, and follow the data packs after `/reload`; one that is gone stays in the list and is named once on the console.
- **Everything is off or neutral after installation**, as in the original: without regions and changed settings SoulGuard forbids nothing.

"Later" in the last column means: not in the first version, see section 22. "rare" or "common" means: in the first version.

### 12.2 General

| Setting | Default | Effect | |
|---|---|---|---|
| `op-permissions` **S** | true | Operators have all of SoulGuard's permissions, even if the permission plugin says nothing. false: they need each of them like everybody else. Takes effect after a restart. | common |
| `auto-invincible` **S** | false | God mode on joining with `soulguard.auto-invincible`. | rare |
| `auto-invincible-group` **S** | false | The same for the group `wg-invincible`. | rare |
| `auto-no-drowning-group` **S** | false | Group `wg-amphibious` breathes under water. | rare |
| `use-player-move-event` **S** | true | false: no entry, exit, greeting, healing, time or weather at all. | rare |
| `use-player-teleports` | true | Section 8.1. | rare |
| `use-particle-effects` | true | Section 2.6. | rare |
| `host-keys` **S** | empty | Section 15. | rare |
| `security.deop-everyone-on-join` **S** | false | Section 15. | rare |
| `security.block-in-game-op-command` **S** | false | Section 15. | rare |
| `refusals.show`, `.repeat-after-ms`, `.repeat-entry-after-ms` | `chat`, 500, 2000 | Ours, section 2.6: where a refusal is told (`chat`, `action-bar`, `nowhere`) and how soon again; the last one for `entry` and `exit`. | common |
| `build-permission-nodes.enable`, `.deny-message` | false, our text | Section 14. | common |
| `build-permission-nodes.keep-answers-ms` | 3000 | Ours, section 14. | rare |

### 12.3 `protection`

| Setting | Default | Effect | |
|---|---|---|---|
| `item-durability` | true | false: tools and armour never wear out. | common |
| `disable-xp-orb-drops` | false | No experience, from the same sources as with the flag `exp-drops`. | rare |
| `use-max-priority-association` | false | Section 4.3. Advisable for plots in a town. | common |

### 12.4 `event-handling`

| Setting | Default | Effect | |
|---|---|---|---|
| `interaction-whitelist` | empty | Blocks and beings (by the name of their item) nobody protects against using. At most 1,000 names, `minecraft:` can be left out. | common |
| `ignore-hopper-item-move-events` | false | Hoppers and hopper minecarts are not checked. | common |
| `break-hoppers-on-denied-move` | true | A refused hopper breaks and drops its contents. | common |

### 12.5 `gameplay`, `default`, `physics`, `ignition`, `fire`

| Setting | Default | Effect | |
|---|---|---|---|
| `gameplay.block-potions` | empty | These effects cannot be drunk, thrown or shot, except with `soulguard.override.potions`. A dispenser does not put them out either, whoever filled it **[A]**. | common |
| `gameplay.block-potions-overly-reliably` | false | Whoever holds such a potion in one hand cannot use another one of the same kind (drink, splash or lingering potion, arrow) in the other hand either **[A]**. | rare |
| `gameplay.disable-conduit-effects` | false | No effect from conduits. | rare |
| `default.pumpkin-scuba` | false | A carved pumpkin on the head lets breathe under water. | rare |
| `default.disable-health-regain` | false | No healing by itself. | rare |
| `physics.no-physics-gravel`, `.no-physics-sand` | false | Gravel; sand and red sand do not fall. | rare |
| `physics.vine-like-rope-ladders` | false | Ladders hold without a wall as long as the topmost one has one. If the topmost goes, those below fall down to the next with a wall. One gone without a word, as in an explosion, leaves those below until the block behind them changes. | rare |
| `physics.allow-portal-anywhere` | false | The blocks of a nether portal stay without a frame. | rare |
| `physics.disable-water-damage-blocks` | empty | Water does not wash these away. | rare |
| `ignition.block-tnt`, `.block-tnt-block-damage` | false | TNT does not explode; breaks nothing. | common |
| `ignition.block-lighter` | false | Flint and steel and fire charges do not work, except with `soulguard.override.lighter`. | common |
| `fire.disable-lava-fire-spread` | false | Lava lights nothing. | common |
| `fire.disable-all-fire-spread` | false | Fire does not spread or burn away blocks. | common |
| `fire.disable-fire-spread-blocks` | empty | These do not burn. | rare |
| `fire.lava-spread-blocks` | empty | If filled: lava flows only over these. | rare |

### 12.6 `mobs`

| Setting | Default | Effect | |
|---|---|---|---|
| `block-creeper-explosions`, `block-creeper-block-damage` | false | No explosion at all; no broken blocks. | common |
| `block-wither-explosions`, `block-wither-block-damage` | false | The wither itself. | common |
| `block-wither-skull-explosions`, `block-wither-skull-block-damage` | false | Its skulls. | common |
| `block-fireball-explosions`, `block-fireball-block-damage` | false | Ghast fireballs. | common |
| `block-windcharge-explosions` | false | Wind charges. Only in the release notes [RN 7.0.13]. | rare |
| `block-other-explosions` | false | All other explosions. | common |
| `block-enderdragon-block-damage` | false | The dragon breaks no blocks. | common |
| `block-enderdragon-portal-creation` | false | The way out of the End does not open when the dragon dies. The bedrock around it and the egg come all the same **[A]**. | rare |
| `anti-wolf-dumbness` | false | Tame wolves are not hurt by lava, fire, suffocation, falling, cactus. | rare |
| `allow-tamed-spawns` | true | Beings somebody has tamed are spared by the rules about appearing [RN 5.9]. **[A]** | rare |
| `disable-enderman-griefing`, `disable-snowman-trails` | false | | common |
| `block-painting-destroy`, `block-item-frame-destroy`, `block-armor-stand-destroy` | false | Against mobs and explosions, not players. | common |
| `block-plugin-spawning` | true | The rules about appearing also hold for beings made by plugins and `/summon`. | rare |
| `block-above-ground-slimes` | false | Slimes only below height 60 **[A]**. | rare |
| `block-zombie-door-destruction` | false | | common |
| `block-vehicle-entry` | false | Mobs do not get into boats and minecarts. | rare |
| `block-creature-spawn` | empty | These types do not appear. | common |

### 12.7 `player-damage`

All false by default, all common: `disable-fall-damage` (flying into a wall included), `-lava-`, `-fire-`, `-lightning-`, `-drowning-`, `-suffocation-`, `-contact-`, `-void-`, `-explosion-`, `-mob-damage`, and `disable-death-messages`. Rare: `teleport-on-suffocation` (to the nearest free place above), `teleport-on-void-falling` (to the highest safe place of the column, else to the spawn), `reset-fall-on-void-teleport`.

Both teleports obey `entry deny`, unlike the original, which only warns that they let players past barriers **[A]**.

### 12.8 `crops`, `turtle-egg`, `sniffer-egg`

`disable-creature-trampling` and `disable-player-trampling` in each of the three, false, common.

Nothing in the game tramples sniffer eggs; the settings are there for the import and for what may come.

### 12.9 `weather`

| Setting | Default | Effect | |
|---|---|---|---|
| `prevent-lightning-strike-blocks` | empty | No lightning on these blocks: asked for the block a bolt ends in and the one below it. | rare |
| `disable-lightning-strike-fire` | false | | common |
| `disable-thunderstorm`, `disable-weather` | false | No thunder; no rain either. Rain that falls already stops when the world's settings are read. `/weather` cannot bring it back. | common |
| `always-raining`, `always-thundering` | false | If set together with the ones above, those win **[A]**. | rare |
| `disable-pig-zombification`, `disable-villager-witchification`, `disable-powered-creepers` | false | Lightning does not change them. It still hurts them. | rare |

### 12.10 `dynamics`

All false: `disable-mushroom-spread`, `-ice-melting`, `-snow-melting`, `-snow-formation`, `-ice-formation`, `-leaf-decay`, `-grass-growth`, `-mycelium-spread`, `-vine-growth`, `-rock-growth`, `-sculk-growth`, `-crop-growth`, `-soil-dehydration`, `-coral-block-fade`, `-copper-block-fade`, `-lava-harden` and `-soil-moisture-change` (the last two stand in no table of settings, but in the file the original writes). They do in a whole world what the flags of section 7.4 do in a region, and also hold where a region allows it. Common: ice, snow, leaves, vines, soil. `snow-fall-blocks` (empty): if filled, snow lies only on these; rare.

### 12.11 `regions`

| Setting | Default | Effect | |
|---|---|---|---|
| `enable` | true | false: no regions in this world, everything permitted. | rare |
| `wand` | `minecraft:leather` | Item of the region wand. | common |
| `disable-bypass-by-default` **S** | false | Bypass is off after joining. | common |
| `announce-bypass-status` **S** | false | A line on joining says whether bypass is on. | rare |
| `invincibility-removes-mobs` | false | Section 8.4. | rare |
| `explosion-flags-block-entity-damage` | true | Section 6. | common |
| `high-frequency-flags` | false | Needed for `fire-spread`, `lava-fire`, `water-flow`, `lava-flow`. | common |
| `protect-against-liquid-flow` | false | Section 6; needs the one above. | common |
| `use-entity-origin` | false | Mobs belong to where they were created. `use-paper-entity-origin` is accepted as well. Mobs without a known origin count by their place. | rare |
| `max-claim-volume` | 30000 | Section 10. | common |
| `claim-only-inside-existing-regions` | false | Section 10. | rare |
| `max-region-count-per-player.<group>` | `default = 7` | Section 10. | common |
| `set-parent-on-claim` | empty | Section 10. Only in the release notes [RN 7.0.7]. | rare |
| `cancel-chat-without-recipients` | true | Section 8.6. | rare |
| `nether-portal-protection` | true | Section 6. | common |
| `edits-only-inside-regions` | off | `member`, `owner`: SoulEdit and other editing tools change blocks only in regions the player belongs to or owns. Section 18. | rare |
| `location-flags-only-inside-regions` | false | Section 7.7. | rare |
| `titles-always-use-default-times` | true | Section 8.2. | rare |
| `new-world-starts-empty` | false | Another world under a known name begins without regions. Section 16.1. Our own addition. | rare |
| `uuid-migration.perform-on-next-start` **S** | false | As `/rg migrateuuid`, once at the next start. | rare |
| `uuid-migration.keep-names-that-lack-uuids` **S** | true | Section 9.5. | rare |

### 12.12 Settings of the original that do not exist

An import names each of them if it was changed, with the reason.

| Setting | Reason |
|---|---|
| `summary-on-start`, `custom-metrics-charts` | One line on the console instead; SoulGuard sends no statistics. |
| `disable-permission-cache` | Soulshale answers permission questions from memory. |
| `protection.remove-infinite-stacks` | Soulshale cannot have such stacks. |
| `event-handling.block-entity-spawns-with-untraceable-cause` | Soulshale always names the reason why a being appears; for spawn eggs there is `strict.spawn-eggs-on-fluids` (12.14). |
| `event-handling.emit-block-use-at-feet`, `regions.fake-player-build-override` | For server mods and their pretended players; Soulshale has none. |
| `regions.use-creature-spawn-event`, `regions.use-pre-creature-spawn-event` | Switch inner details of the original. |
| `security.host-keys-allow-forge-clients` | Soulshale hands over the address without the addition of such clients. |
| `regions.sql.*`, `blacklist.logging.database.*` | Section 20. |
| `blacklist.logging.file.open-files` | A file is open only while something is written into it. |
| `simulation.sponge.*`, `chest-protection.*` | Section 22; the original is about to remove both. |

### 12.13 `messages` and `colors` **S**

Ours, and the same in all our plugins. `messages.prefix` is the name in front of messages, `"SoulGuard"` by default and `""` for none. `colors` has `text`, `hint`, `value`, `heading`, `name`, `command`, `separator` and `error`, each a colour of chat, `"#ffaa00"` or `"none"` for that of the text around it, with ` bold` behind it for bold text. The defaults are those of the [chat design](https://github.com/hthoene/SoulKit/blob/main/docs/chat-design.md) (2.6). A file of 0.2.0 or earlier gets them once: what still had an old default changes, what an admin has set stays, and the file as it was is kept as `config.before-2.toml`.

### 12.14 `strict`: stricter than the original

By default SoulGuard lets through what the original lets through, also where that is a gap players make use of. This section names every switch that closes one, so that an admin finds them in one place. The tricks behind them are in [known tricks](known-tricks.md).

**Settings and flags of the original**

| Switch | Closes |
|---|---|
| `regions.high-frequency-flags` **and** `regions.protect-against-liquid-flow` | water and lava flowing in from outside. **The gap used most.** |
| `regions.high-frequency-flags` with `fire-spread`, `lava-fire` deny | fire and lava lighting what burns inside |
| `regions.use-entity-origin` | creepers, endermen, withers and ravagers led in from outside |
| flags `creeper-explosion`, `wither-damage`, `ghast-fireball`, `other-explosion`, `enderman-grief`, `ravager-grief` deny, or the settings of 12.6 for a whole world | mobs breaking blocks, wherever they come from |
| flags `enderpearl`, `chorus-fruit-teleport` deny | getting behind walls |
| `security.deop-everyone-on-join`, `host-keys` | taken over accounts of admins |

**Ours,** all false, each for one world. Switched off they cost nothing: the handler does not wake for them.

| Setting | With `true` | |
|---|---|---|
| `strict.double-chests` | Placing a chest beside a single one that would join it, and breaking one half of a double chest, are asked at the other half, too; one refusal refuses. | common |
| `strict.spawn-eggs-on-fluids` | A spawn egg aimed at water or lava is asked like one used on a block, where the being would appear. | common |
| `strict.sponges` | Water a sponge would soak up is asked block by block with `block-break`; the sponge's place is the subject. What is refused stays. | common |
| `strict.copper-golems` | A copper golem counts like a hopper that stands where it was built: it neither takes from nor fills a container this place may not reach. | common |
| `strict.dragon-eggs` | A dragon egg somebody touches jumps only to where the place it lay at may place blocks. | rare |
| `strict.jukeboxes` | A jukebox counts like a hopper for the chest above it: where its place may not reach the chest, no disc moves in either direction. It never breaks. | rare |
| `strict.hoppers-taking-items` | A hopper or hopper minecart takes up items lying around only where its place may open containers. | rare |
| `strict.spreading` | Grass, mycelium, vines, mushrooms, sculk, melons and pumpkins do not grow over a border: where they grow from counts like a stranger from there. | rare |
| `strict.pushing-vehicles` | Walking into a boat or minecart moves it only if one may ride it. | rare |
| `strict.trading` | Trading with a villager is asked with `interact`. | rare |
| `strict.lighting-creepers` | Lighting a creeper is asked like lighting a fire. | rare |
| `strict.explosions` | Where the flags `tnt` and `wind-charge-burst` refuse, there is no such explosion, and TNT hurts and pushes nobody there. The flags of other explosions also keep players in creative mode from being pushed. The wind of breezes and the gust of a mace open doors and pull levers only for those who may use them. | common |
| `strict.limit-added-owners` | `/rg addowner` refuses a player who already owns as many regions as claims allow (section 10). | rare |

A setting that waits can be set already; the console says at the start that it does nothing yet.

### 12.15 `api` **S**

Ours: what other plugins may do with the functions of 17.4.

| Setting | Default | Effect |
|---|---|---|
| `api.enabled` | true | false: every call is refused with `off`. Protection, placeholders and events stay. |
| `api.denied-plugins` | empty | Ids of plugins that are refused. |
| `api.log-changes` | false | A line in the log for each call of `regions.change`. |
| `api.max-open-orders` | 64 | Common to all our plugins; SoulGuard has no orders, so it limits nothing yet. |
| `api.commands-from-sandbox` | false | Whether WASM plugins may set flags that run commands, such as `console-command-on-entry`. Whoever may change regions could otherwise reach the console, which their sandbox forbids them. |

## 13. Blacklist

`worlds/<world>/blacklist.txt` in the format of the original, so that existing files keep working [B]:

- A section starts with a list of blocks and items in brackets; below it events and options.
- **Events:** `on-break`, `on-destroy-with`, `on-place`, `on-use`, `on-interact`, `on-drop`, `on-acquire`, `on-equip`, `on-dispense`.
- **Actions,** several with commas: `deny`, `allow` (only in whitelist mode), `notify` (all with `soulguard.notify`), `log`, `tell`, `kick`, `ban`.
- **Options:** `ignore-groups`, `ignore-perms`, `message` (`%s` is the item's name), `comment`.
- `blacklist.use-as-whitelist = true` turns it round: only what has `allow` is possible. Whoever is refused something the list does not name is told. Without a file, or with an empty one, nothing is refused; the console says so **[A]**.
- A block goes by its name with all its states, also on a wall. Water and lava from a bucket are placed as the blocks `water` and `lava`.
- `on-use` is a right click with the item, also on beings. A click that opens or switches the block (a door, a chest) does not use the item **[A]**. `on-interact` is a right click on the block.
- `on-equip`: armour that may not be worn goes back into the inventory, because the server tells only afterwards **[A]**.
- Several sections for one item: all their actions run. Tags are allowed as in the settings.
- `on-acquire`: picking up and taking out of containers; refused means the item stays where it was. An item the player already has is not taken away **[A]**.
- `on-dispense` has no player: `tell`, `kick` and `ban` do nothing.
- `notify` and `log` for the same player, event and item at most once every 3 seconds with a counter **[A]**; `blacklist.repeat-after-ms` **S**.
- **Log:** `blacklist.logging.console.enable` (true), `blacklist.logging.file.enable` (false), `.file.path` with `%Y %m %d %W %H %h %i %s %u %%`, `.file.max-size-mb` (100) **S**: a full file is kept once as `<file>.old`. The path counts from SoulGuard's folder on. `%u` is cleaned so that no name leads out of the folder. Written in the background, in local time; the WASM build knows only UTC.
- Old names of items are translated if the meaning is certain; otherwise the console names line and word, and the rest of the file works.
- **Mistakes** (an unknown event, option or action, a line that belongs to nothing) are named with file and line. At the start the other lines count; `/soulguard reload` leaves everything as it was.
- Blacklist and regions are independent of each other: one refusal is enough.

## 14. Build permissions

With `build-permission-nodes.enable`, everything needs a permission, independently of regions [BP]:

- `soulguard.build.block.<place|remove|interact>.<block>`, `soulguard.build.entity.<place|remove|interact|damage>.<type>`, `soulguard.build.item.use.<item>`; also with action and name swapped (`soulguard.build.block.<block>.place`).
- Without the permission the action is refused with `deny-message`.
- Holds only for players, and in every world whose settings switch it on. It is asked last, after the regions with all their flags and the blacklist, and only about what those have let happen. `soulguard.region.bypass` does not help here: these permissions have nothing to do with regions **[A]**.
- One of the two spellings is enough. Operators have all of them, unless the server's own setting takes that from them.
- **What asks for what** **[A]**:

| Permission | Deeds |
|---|---|
| `block.place` | placing, emptying a bucket (`lava`, `water`), lighting a fire (`fire`) |
| `block.remove` | breaking, filling a bucket, a shot that breaks something |
| `block.interact` | clicking what reacts, changing a block with an item (hoe, axe, bone meal), lighting a candle, a campfire or TNT, stepping on plates and tripwire; the last without a message |
| `entity.place` | boats, minecarts, armour stands, frames, paintings, crystals, what comes out of a spawn egg |
| `entity.remove` | breaking frames, paintings and leash knots |
| `entity.interact` | right clicks that do something, mounting, turning and filling a frame |
| `entity.damage` | hurting beings by hand, shot or potion, hitting boats, minecarts, armour stands and crystals; other players are `player` |
| `item.use` | a right click with an item that places no block, unless the click opens or switches the block |

- **A deed can be two** **[A]**: flint and steel needs `item.use.flint_and_steel` and `block.place.fire`, a bucket `item.use.lava_bucket` and `block.place.lava`, a boat `item.use.oak_boat` and `entity.place.oak_boat`.
- **Not asked** **[A]**: explosions, picking up and dropping items, pushing boats and minecarts, and everything no player does.
- **Answers are kept** per player and permission for `keep-answers-ms`, 3 seconds by default, because breaking blocks asks often. A change Soulshale tells about, `/soulguard flushstates` and leaving forget them at once. At most 128 answers per player, 1 KB, and only for players who were asked anything.
- Switched off, no handler wakes for it.

## 15. Host keys and operator security

- **Host keys:** `host-keys.<name or uuid> = "secret.play.example.com"`: this player may join only through this address, otherwise it is refused with a text that does not name the address. UUIDs are advisable. Upper and lower case do not matter. Port and a dot at the end do not count. Behind a proxy the address is what the proxy passes on; the file says so [H]. The console says who was refused.
- `deop-everyone-on-join`: takes operator rights from everybody who joins.
- `block-in-game-op-command`: players cannot use `/op`, also not as `/minecraft:op` or through `/execute` and `/return`. The console can.
- **In the WASM build** the last two need a grant of the admin, `server.access` and `commands.watch`, as the flags `blocked-cmds` and `allowed-cmds` do. Without it they do nothing, and the console names the grant as soon as one of them is set. Host keys need none. What the build does after a crash is in section 7.4 of the architecture.

## 16. Storage and bringing WorldGuard data over

### 16.1 Files

- `worlds/<world>/regions.yml` in the format the original documents [SD]. Existing files, tools and habits (edit the file, `/rg load`) go on working.
- Changes are saved in the background shortly after they happen (after 10 seconds at the latest **[A]**), on `/rg save` and on stopping. Several changes are one write.
- **Written safely:** first a new file next to it, then swapped. A crash leaves the old or the new file, never half of one. The five last versions stay as backups, at most one per hour.
- A file that cannot be read stays untouched (2.7).
- **Regions go by the name of a world,** as in the original. `identity.txt` holds the identity (UUID) of the world they belong to. If a world with another one is loaded under the name, it keeps the regions, its identity is noted, and the console says so once for a name. With `regions.new-world-starts-empty`, which a single world can have, too, `regions.yml`, `regions.conflict.yml` and the backups go to `other-worlds/<time>-<uuid>/` instead, and those of this identity come back if there are any. The settings of the world and its blacklist stay with the name in any case. Nothing is deleted, and switching the setting changes nothing for the world that is there. Without `identity.txt`, or with a damaged one, the regions count for the world that is there (addition, section 20).
- **What SoulWorlds does on purpose is followed whatever that setting says** (addition): the regions of a deleted world go aside, those of a restored one come back, also under another name, a copy gets copies, and a world that takes the place of another one has its own. The event `soulworlds:world-fields` tells it. New ground for the same world, or an earlier state of it, changes no region: they protect places, not what is built there.
- What SoulGuard does not know in the file (flags, keys) is kept and written back. If the group of a flag is unknown, `deny` holds for everybody and any other value for nobody.
- If somebody edits the file while the server runs and SoulGuard wants to save, it notices, saves its state as `regions.conflict.yml` and says so, instead of overwriting the edit (difference, section 20). `/rg load -f` then takes the edited file over.

### 16.2 The format, as far as we read it

`regions.<id>` with `type` (`cuboid`, `poly2d`, `global`); cuboid: `min`, `max` with `x`, `y`, `z`; poly2d: `min-y`, `max-y`, `points` with `x`, `z`; `priority`; `parent` (id) [T]; `flags`, where the group of a flag stands as `<flag>-group` in capitals and a place as a map of `world`, `x`, `y`, `z`, `pitch`, `yaw` [T]; `owners` and `members`, each with `players`, `unique-ids`, `groups`. The documentation's example and two public files of server owners were compared.

### 16.3 `/soulguard import [folder] [-w <old>=<new>] [-n] [-f]`

What an admin has to do to change over:

1. Install SoulGuard and, best, SoulEdit; remove WorldGuard.
2. With the old folder `plugins/WorldGuard` in place: `/soulguard import`. `-n` only shows what would happen. The WASM build sees the old folder with the grant `files.read.WorldGuard`.
3. Give the new permissions (table in the documentation, section 25).

The command

- reads each world's `regions.yml`, `config.yml`, `blacklist.txt` and the main `config.yml`; the old folder is never changed. A folder is looked for beside SoulGuard's own, in it, and in the server's,
- names old worlds without a match on this server and leaves them out, unless told with `-w <old>=<new>`, several with commas; `-w <old>=` leaves one out. Places in flags get the new names, too,
- changes nothing at all if one of the files is damaged, a world here is closed, or the regions are in a database,
- refuses if regions exist here already, unless `-f`, which adds the missing ones and never replaces any. A region whose parent is another one here than there is left out: it would get people and flags it never had,
- writes the settings the old files have changed into `config.toml` and `worlds/<world>/config.toml`, before the regions. A blacklist is copied as it is, except that lines SoulGuard does not understand are commented out; one that is here already stays. What an admin has set here already stays and is named. They count at once; those for the whole server after a restart,
- lists at the end: regions per world, unknown flags (kept), settings that do not exist (12.12), names without a UUID, parents with a higher priority than their children, places in worlds that are not here, and lines of blacklists that are not understood. In the answer the first 15 lines, in `import-report.txt` all of them with all regions.

**Regions in MySQL:** the original has deprecated this form and offers `/rg migratedb mysql yaml` [SD]. SoulGuard does not read MySQL. The admin runs that command in WorldGuard first; the import says so when it finds the setting switched on. **Very old data with names** comes over; `/rg migrateuuid` afterwards.

## 17. What SoulGuard offers other plugins

Plugins known to build on WorldGuard, and what they use (from their public pages): ProtectionStones and AreaShop create, change and remove regions and set flags with groups; CombatLogX, Shopkeepers and WorldGuard Extra Flags Plus register flags of their own; map plugins such as Dynmap-WorldGuard read all regions with shape and flags; placeholder expansions show the region of a player; scripting add-ons ask for regions and react to entering; FastAsyncWorldEdit limits edits to own regions. These are Java plugins; they do not run with SoulGuard by themselves (section 24, point 6). But they show what is needed:

### 17.1 Soulshale's protection contract

SoulGuard registers as a provider. Whoever asks (SoulEdit, others) needs no knowledge of SoulGuard. [For developers](for-developers.md) describes this section for authors of plugins, and which edits of plugins regions cannot stop.

| Question | SoulGuard's answer |
|---|---|
| `may` BREAK, PLACE | as `block-break`, `block-place` for this player (section 4) |
| `may` INTERACT | as using the block or being that is named, with an empty hand: `chest-access`, `use`, `sleep`, `ride` and so on, as in section 5. Without a name as `use` with `interact` |
| `may` DAMAGE | as an attack on this being: `pvp` for players, and for the kind that is named `damage-animals`, `vehicle-destroy` or building; monsters are free. Without a name as for an animal |
| `may` ENTER | the flag `entry`; `exit` is not part of it, because the question does not say where the player comes from |
| `may_area` | for a box and BREAK or PLACE: allowed, denied or mixed, if wanted with one bit per block. It comes from editing tools, which may be allowed less than hands; section 18 |

- With bypass, `pvp` excepted: allowed.
- Where no region decides and the world is not protected, SoulGuard **abstains**, so that other protection plugins are asked. A region with `passthrough` decides nothing either.
- Priority `High`. As "allowed" ends the question at the server, the highest priority stays free for plugins that only refuse.
- Without any region SoulGuard is no provider, so whoever asks costs nothing. With `regions.edits-only-inside-regions` it is one all the same.
- Without a player (a machine, a plugin): abstains outside regions, refuses inside, like an unknown subject.
- Refuses everything in a closed world (2.7).
- Every answer is possible from any thread and sees a consistent state of the regions.

### 17.2 Placeholders

`%soulguard_region%` (highest region here), `%soulguard_regions%` (all), `%soulguard_owners%`, `%soulguard_members%`, `%soulguard_can_build%`, `%soulguard_flag_<flag>%`, `%soulguard_region_count%` (own ones in this world), each for the player asked, at their place, and `%soulguard_players_in_region_<region>%`, the same for all ([extra flags](extra-flags.md#29-who-may-enter)). Empty where there is nothing to say and for players who are offline. In the first version.

### 17.3 Events

Custom Soulshale events with short text in lines `key=value`:

| Event | When |
|---|---|
| `soulguard:region` | region made, changed, removed, with all its data; one event for the whole world after loading and after more than a hundred changes at once |
| `soulguard:cross` | before a player comes into regions or out of them, once `entry` and `exit` permit it; whoever cancels it keeps the player back |
| `soulguard:crossed` | afterwards; not on joining and leaving the server |
| `soulguard:pvp` | PvP refused, which a listener may permit after all, as in the original [D-E] |

Each has a second name with `-fields` at its end, under which it says the same with fields, for plugins in Java and other languages.

Players are followed for `soulguard:cross` and `soulguard:crossed` only while another plugin listens to one of them.

### 17.4 Functions for plugins

Functions that native, WASM and Java plugins call through the server: regions at a point, regions that touch a box, all regions of a world; one region with all data; one or several flags for a player or a place; whether flags permit something, for a player, a kind of people or a block that acts; bypass; make, change, remove regions, on request only if they are still as the caller has seen them; whether changes are on the disk. [api.md](api.md) lists them, and [for-developers.md](for-developers.md#regions-and-flags-the-functions) says how they are used.

**Flags of their own:** a plugin adds flags with name, type, default, default group and help, at any time, not only before the start as in the original [D-F]. Two plugins with the same flag: same type is shared, another type is refused. SoulGuard keeps, shows and decides them like its own and does nothing with them; the plugin asks. Their values stay in the file when the plugin is gone. [for-developers.md](for-developers.md#flags-of-your-own) says how, section 14 of the architecture why.

## 18. Working with and without SoulEdit

**With SoulEdit**

- The selection for `define`, `redefine`, `claim`, `list -s` and the target of `select`, `info -s` is SoulEdit's. SoulGuard reads it, and the world chosen with `//world`, through the placeholders `souledit_selection` and `souledit_world`, and sets it with the event `souledit:select`. That works with both builds of either plugin. SoulEdit does not offer them yet; until then `-b` names the box.
- SoulEdit asks the protection contract for every edit, also for undo and redo; blocks outside the allowed area stay as they are. `souledit.bypass.regions` on its side skips the question; our bypass permission answers "allowed". Either is enough.
- `block-break`, `block-place`, `build`, `passthrough`, membership and priority count for edits. Blacklist and build permissions do not (they would need a question per block and kind) **[A]**.
- `may_area` is asked with a player, a box and the action. Where no region touches the box, SoulGuard answers at once for the whole box; otherwise it applies the regions in order of rank and fills the bits. Every shape and overlap can be expressed that way, so the agreed form is enough.
- **Edits only inside regions:** FastAsyncWorldEdit can limit players to regions they own or belong to, so that they do not edit the wilderness. Here that is the setting `regions.edits-only-inside-regions` with `off`, `member` or `owner`, `off` by default, because WorldGuard with WorldEdit alone has no such limit. It can differ per world. A block may be changed if hands may change it **and** the player is a member (an owner always is one) or, with `owner`, an owner of at least one region there, also through a parent. `__global__` does not count, since it is no place. A region with `passthrough` counts, if the player belongs to it. Only `may_area` answers differ; what players do by hand stays as it is. Questions without a player are not limited.
- **The flag `worldedit`** ([extra flags](extra-flags.md#26-the-world)) is asked last. It only takes away: `allow` permits nothing that `build` or the limit refuse.
- **Who passes:** `soulguard.region.bypass.<world>` lifts all three (regions, limit, flag), `soulguard.worldedit.bypass` only the flag; `/rg bypass` switches both off. On SoulEdit's side `souledit.bypass.regions` skips the question. Either side is enough, so an operator who wants to feel the limit switches off both, with `/rg bypass` and `//wea`.
- **`//wea`** (switch the limit off and on for oneself) and **`//wer`** (select the region one may edit) are commands of SoulEdit. `//wea` counts for the player until they leave, for every protection plugin. For `//wer` SoulEdit asks each plugin that answers the protection contract, the one that decides first before the others, for its placeholder `edit_region`; SoulGuard answers with the highest region at the player that they belong to as the setting wants it (`member` while it is off), as a box or polygon.
- **Beside SoulPlots or another protection plugin** nobody comes first by name: the priorities of the contract count. Where SoulGuard refuses, nobody else can permit. With the limit SoulGuard refuses everywhere outside of its regions, so also on plots: whoever wants edits on plots sets it only for the worlds without them.

**Without SoulEdit**

Everything works except what needs a selection. `define`, `redefine` and `claim` then take the box with `-b`; `select`, `list -s`, `info -s` say that SoulEdit is missing. The original does not start without WorldEdit at all.

## 19. Goals

Speed ranks before memory, a correct answer before both. The numbers are goals to be measured, not promises.

| Goal | Value | Reason |
|---|---|---|
| **Idle:** no regions, default settings | no handler for blocks, fluids, mobs, hoppers or movement is active; no task per tick | Soulshale can put handlers to rest. An event is switched on only while a loaded region or setting needs it: no leaf event without `leaf-decay`. |
| **One question** "may this happen here", 50,000 regions in the world | at most 0.1 µs where no region lies, 0.3 µs with up to four; no memory requested, no lock | Pistons, fluids and hoppers cause thousands of questions per tick. 5,000 of them then cost at most 1.5 ms spread over all threads. |
| **Explosion** of 1,000 blocks | at most 0.1 ms in addition | Look for the regions once for the whole box, then per block. |
| **Movement,** 500 players walking | at most 0.1 ms per tick | Soulshale hands over all moved players at once; without a change of block nothing happens. |
| `may_area` for a box of 131,072 blocks (the largest with bits), ten regions in it | at most 0.2 ms in the background; without bits and without a region 1 µs | SoulEdit asks for thousands of such boxes in a huge edit. |
| **Changing** a region with 50,000 others | visible for the next question, at most 1 ms on the thread that did it | No new building of everything after each `/rg flag`. |
| **Loading** 50,000 regions | at most 1 second, before players join | Until then the world would be closed. |
| **Memory** with 50,000 cuboids, each with one owner and three flags | at most 20 MB, that is 400 bytes per region | Equal texts, players and flag sets are stored once. |
| **Saving** | nothing on a tick; at most twice the file's size in memory | |

No question waits for a file, a network or another player's thread. Regions are read from a finished, unchangeable state; changes replace it.

## 20. Differences from the original

Everything not listed here follows the original. What is only missing so far is in section 22.

| Difference | Reason |
|---|---|
| **No `/worldguard` or `/wg`** (2.1): the plugin's own command is `/soulguard`. | The plugins go by their own names. |
| **Own names for permissions** (`soulguard.*`) with a table for changing over (section 25). | SoulGuard is a plugin of its own; the same rule as in SoulEdit. |
| **Our own look of messages** (2.6): colours, the name in front and lists without lines, where the original has light purple, yellow and blue. | All our plugins and Soulshale's own commands look the same. |
| **Settings in TOML** instead of YAML, with the same sections and keys. The import converts. | All our plugins share one way to read settings; TOML names the wrong line. Regions and blacklist keep their format, because people have much data in them. |
| **No MySQL**, neither for regions nor for the log of the blacklist; no `/rg migratedb`. | The original itself advises against it because of major issues and will remove it; loss of data. |
| **A damaged region file is never written over**, five backups, an edit from outside is noticed. The original's file header warns that a mistake resets the contents. | Loss of data. |
| **A new world under an old name can begin without regions** (`regions.new-world-starts-empty`, off; 16.1), and the old world gets its own back. By default regions go by the name of the world as in the original, but the console says once that it is another world. | Regions of a deleted world forbid or permit things in a new one, and nobody notices. On by default it would leave a world unprotected whose identity was lost on a move. |
| **`/rg load` asks first** if changes are not yet saved. | Loss of data. |
| **The earlier game mode is stored on disk.** | A crash would leave players in creative mode and thus lead to duplicated items. |
| **Handlers only run while something needs them.** Setting `high-frequency-flags` and similar switches keep their meaning, but cost nothing when no region uses the flags. | Speed. |
| **Changes take effect with the next action.** The original keeps answers for one or two seconds [D-S]. | We need no such store; it would only cost memory. |
| **Works without SoulEdit**, with `-b` for the box. The original needs WorldEdit to start. | Two plugins of ours should not depend on each other; Soulshale treats a missing required plugin as a failure to load. |
| **`/soulguard why` in place of `/wg debug test…`:** explains SoulGuard's own decision, does not play out an event and does not name other plugins. | Soulshale has no way to play out an event. The original's test can also really set off actions of other plugins, as its documentation warns. |
| **Answers for build permissions are kept for a few seconds** (14), adjustable. | Speed. A change is noticed at once if the plugin for permissions tells Soulshale. |
| **No `/wg profile`, no upload of reports.** | The server has its own measuring tools; data of a server should not go to a public site. |
| **Settings without meaning here** (12.12). | Soulshale. |
| **Nobody has to get off high above the ground** (8.1): a refused mount stops with its rider. | A fall would kill players and cost them what they carry. |
| **`vine-like-rope-ladders` and `allow-portal-anywhere` work.** With the original they change nothing on Minecraft 26.3 (21, row 30). | They do what its documentation says; both are off by default. |
| **While `/stoplag` holds, beings still come through portals.** | Refused on the way, a tame animal would be lost. |
| **`strict`** (12.14): switches that close gaps the original leaves open, all off. | Addition; changes nothing until switched on. |
| **`/ tp` with spaces counts as `/tp`** for `blocked-cmds` (8.6). | The original lets it through, which nobody can rely on. |
| **Edits in bulk** (SoulEdit and others) are checked through the protection contract, with regions but without blacklist and build permissions. | Speed: a question per block and kind would undo the gain. |
| **The limit to own regions is a setting of SoulGuard,** `regions.edits-only-inside-regions`, and off by default. FastAsyncWorldEdit has it on its own side, on by default and with one permission per protection plugin. | Only the protection plugin knows its regions, and one answer serves every editing tool. With plain WorldEdit and WorldGuard there is no limit. |
| **Conflicts the original leaves open** (same priority, different texts) are decided in a fixed way (4.6). | The result does not depend on the order in memory. |
| **Claims with a polygon** count exactly. The original warns that they are not fully supported. | Otherwise claims could overlap other people's regions. |
| **`/soulguard` and `/rg bypass` cannot be blocked** by `blocked-cmds` for those who may use them. | Admins could lock themselves out with `allowed-cmds`. |
| **Teleports against suffocation and the void obey `entry deny`.** | The original warns that they let players past barriers. |
| **Hoppers do not break while a world is closed** (2.7). | Players would lose their machines because of a slow disk or a damaged file. |
| **Switches inside the value of `/rg flag` are text** (2.2). | A greeting may contain `-e` or `-w` without quotes. |
| **Limits:** 255 characters per name, 4,096 entries per list, 1,024 people per region **[A]**, 100,000 regions per world. | Memory; adjustable. |

## 21. Where the public documentation is silent or contradicts itself

**Contradictions, and what we chose**

- `interact` "covers mounting" (flag page); vehicles and animals were taken out of it (release notes 6.2.1). Seen: either `interact` or `ride` permits mounting. We do the same.
- Reading a lectern but not taking the book: once `interact` allow with `chest-access` deny (release notes 7.0.1), once `use` allow (common scenarios). Both work here.
- `pvp` and `build`: PvP is listed among what `build` decides and among the flags without a default; at the same time new regions are described without a word about PvP between strangers. Seen: `build` does decide (5.1).
- `allow-tamed-spawns`: the settings page speaks of whether such animals can appear at all, the release notes of 5.9 of sparing tamed animals. We follow the release notes.
- Commands that take a player: selectors differ from Minecraft's and are older. We follow the original's; Minecraft's own (`@a`, `@p`) are not added, because `@name` has another meaning.
- `weather-lock`: `rain` in the documentation, `downfall` in the release notes. Both accepted; stored as `rain`.
- The file is called `region.yml` once in the documentation; in public data of servers it is `regions.yml`. We read both, write the second.
- `/rg redefine` is shown without an id once; it needs one.
- `exp-drop` and `exp-drops`: the flag is `exp-drops`.
- Flags that are missing on the flag page but stand in the release notes: `lava-harden`, `moisture-change`, `wind-charge-burst`, `breeze-charge-explosion`. We have them.

**Tried on a test server with the original,** 2026-12-23

Paper 26.3 (build 277), WorldGuard 7.0.22, WorldEdit 7.4.6, all with their default settings, flat world, offline mode, LuckPerms 5.5.95 for single permissions. Scripted players speaking the protocol of 26.1 through a translator (ViaProxy 3.5.1). What happened was read from the server's own commands (health, position, block, contents, game mode) and from what the players received. Every point ran beside a control: a member, a place without a region, or both.

| # | Setup and action | What happened | Assumed before |
|---|---|---|---|
| 1 | Region with two members, no flags; all pairs of members and strangers hit each other, both inside, and across the border. Again with `pvp` and `build` allow and deny. | A stranger hits nobody whose place is inside, a member everybody. From inside to outside everybody hits. `pvp deny` refuses in both directions, `pvp allow` permits all. | the same |
| 2 | Creepers created inside or outside, exploding inside or at the border, with and without a player to hunt; `creeper-explosion`, `tnt`, `other-explosion` deny. | A creeper from outside destroys blocks inside, unless it hunts a stranger. One exploding outside destroys nothing inside. With `creeper-explosion deny` within its reach it destroys nothing outside either; TNT does. | the same, but nothing about blocks outside |
| 3 | `entry deny` set while players were inside (walked in, teleported in), joined there, or after `flushstates`; steps inside, out, into a neighbouring region with `entry deny`. | Every step onto a block with `entry deny` is refused, on the way out too. The step from the outermost block to the outside works. | may move inside and leave |
| 4 | 76 kinds of right clicks on blocks, 21 of right clicks and 7 of hits on beings and things by strangers, with one flag or several on allow; the blocks again by members with flags on deny. | The table in section 5. | many rows differ |
| 5 | `use` on parent and child with different groups and priorities, for a member of the parent, a member of the child and a stranger. | The parent's value holds for those the child's group leaves out. A member of the child is no member of a parent with higher priority. | the same, without the second sentence |
| 6 | `leaf-decay` and `mob-spawning` deny with each group. | Deny holds for all, `nonmembers` and `nonowners`, not for `members` and `owners`. | the same |
| 7 | Player with bypass and one without enter a region with game mode, invincibility, time, weather, healing, greeting, blocked command. | All hold with bypass, except game mode and the blocked command. On leaving, the earlier game mode returns even after a change by command. | game mode holds as well, a change by command stays |
| 8 | `define` with a used id; `/rg teleport` into `entry deny`; dying in a region with `spawn`, with a bed elsewhere, as member and stranger. | Refused; refused; `spawn` ranks above the bed for its group. | the teleport works |
| 9 | Ten lists of commands, each against `/msg`, its aliases, `/me`, `/list`, with and without `minecraft:`. | Section 8.6. | the same, except entries with a namespace |
| 10 | `/god kim`, `/heal kim` with KimA and KimB online; other forms of names; `#near` at 20, 29, 31 and 40 blocks. | Both are meant. `#near` reaches 30 blocks. | an error |
| 11 | Hopper blocks and hopper minecarts pulling and pushing, inside, outside and over the border; minecart created by command or placed by a member or a stranger. | Section 6. | a minecart may empty containers of its own region |
| 12 | A stranger hits 15 kinds of monsters, a bat and 8 kinds of peaceful beings. | Monsters and the bat are hurt, the others not. The enderman kept its health for a member too; no refusal came. | the same, except bats |
| 13 | `regions.yml` written by the original after `setparent`, `spawn`, `teleport`. | Section 16.2. | the same |
| 14 | Child with a parent that lies there, lies elsewhere or has no place, with lower, equal and higher priority, also with one more region in between; two children of one parent at one place. Owner and member of each, and a stranger, break and place: without flags, with `block-break` and `block-place` or `build` on parent or child or both, each group, allow and deny; `passthrough` on either; `greeting` on both. | Sections 4.2 to 4.6. Where the parent lies made no difference in any case: it counts with its own priority. For whom the child's group leaves out, the parent's value holds. Owners of the child are owners for the parent's flag, unless the parent has the higher priority. | the priority of a parent from elsewhere plays no part; a member of one child counts for all children; a child with `passthrough allow` is open to all if its parent lies elsewhere |
| 15 | A piston in the child, with the parents of row 14; at a new spot each time, because the original remembers its answer for some seconds. | It works, except under a parent with higher priority that does not lie there. In the parent it may push into the child. | works always |

**Tried again for known ways around protection,** 2026-12-23, the same server and versions

| # | Setup and action | What happened | Assumed before |
|---|---|---|---|
| 16 | TNT blocks lit by redstone outside that fly in, and inside; TNT minecarts put down outside and moved in, and inside; each beside a place without a region. | From outside nothing breaks, from inside it does. `use-paper-entity-origin` makes no difference. | the same for TNT, nothing about minecarts |
| 17 | Sulfur cubes with TNT, made outside and inside, lit by redstone; without flags, with `tnt`, `other-explosion` and `build` allow. | They break nothing inside, wherever they were made, except with `tnt` or `build` allow. | nothing |
| 18 | TNT one block outside, beside it inside: armour stand, cow, boat, frame, cushion. | All stay unharmed; without a region all are gone. | the same |
| 19 | A stranger outside places a chest beside a single chest inside, opens it, puts a hopper under the outer half, breaks the outer half; inner chest as left and as right half. | The chests join. Opening is refused, the hopper gets nothing and breaks. What lay in the outer half drops when it is broken. | nothing |
| 20 | A stranger inside aims a spawn egg at water. | The cow appears. | refused |
| 21 | Copper golem and chest outside, copper chest inside. | The golem carries the items out, as without a region. | nothing |
| 22 | A stranger places a cushion, sits on one, hits one. | All three refused. | nothing |
| 23 | Gravel thrown in from outside. | It does not land and drops as an item. | the same |
| 24 | Greeting and title: joining inside, changing the text while a player stands inside, respawning inside after dying outside. | Only the respawn shows them; for joining only the chat line was looked at. | nothing |
| 25 | A stranger walks against `entry deny` for 11 seconds. | The message comes every 2 seconds. | every half second |
| 26 | A stranger outside puts a sponge beside water that reaches inside. | All water is gone, inside too. | nothing |
| 27 | A stranger outside uses bone meal on moss and on grass one block from the border. | It grows outside only. | the same |

**Tried for `/stoplag`, ladders and portals,** 2026-12-24, the same server and versions

| # | Setup and action | What happened | Assumed before |
|---|---|---|---|
| 28 | `/stoplag` with and without `confirm`, `-c`, `-i`, `-s`, by an operator, with a player without the permission beside; around it 50 kinds of beings and things, tame, named, saved for good, leashed, riding; the same in chunks that load afterwards. | The table in section 11. | named beings stay |
| 29 | While it holds: beings and things created, water, lava, sand, torches without a hold, lamps, pistons, redstone, fences. | Living beings and armour stands do not appear, the rest does. Sand falls. Nothing else moves or reacts, and fences do not join. | sand stops |
| 30 | `vine-like-rope-ladders` and `allow-portal-anywhere` on, after a reload and after a restart: ladders and portals that lose wall and frame, by command and by a player. | As with both off: the ladders fall, the portal goes. | they work |

**Tried for whom explosions, wind and maces push,** 2026-12-25, the same server and versions

| # | Setup and action | What happened | Assumed before |
|---|---|---|---|
| 31 | TNT of the owner, of a stranger and of nobody, creepers, wind charges of both, breezes, inside a region without flags; beside it owner, stranger, cow and monster, players in survival and in creative mode. | The owner's push everybody. A stranger's push the stranger and monsters. Nobody's hurt and push all players and monsters. Creative mode makes no difference. | the same |
| 32 | The same with `pvp`, `damage-animals` and `build`, allow and deny. | `pvp allow`: a stranger's push all players; `pvp deny`: only whoever caused it. The others decide about cows. | the same |
| 33 | `tnt deny`. | TNT hurts and pushes as without it. Blocks inside stay, blocks outside break, wherever the centre is. | no explosion at all |
| 34 | `creeper-explosion`, `other-explosion` and `mob-damage` deny. | Players in survival mode are neither hurt nor pushed, players in creative mode are pushed. | nobody is pushed |
| 35 | `breeze-charge-explosion deny`; `wind-charge-burst` allow and deny. | Nobody is pushed; no difference. | with `wind-charge-burst deny` nobody is pushed |
| 36 | The centre in a region where all these flags are deny, everybody else outside. | Hurt and pushed as usual. | no explosion at all |
| 37 | A mace beside others; the same with the enchantment "wind burst" and `other-explosion deny`. | The smash pushes those the player may hurt. The gust pushes all the same. | the same |
| 38 | Wind charges thrown by the owner and by a stranger, from a dispenser and of a breeze, at doors, trapdoors, gates, levers, buttons and candles, inside, with the centre just outside and just inside; without a region and without the original beside it. Without flags, then `wind-charge-burst`, `use`, `interact`, `build`, `other-explosion`, `breeze-charge-explosion`, `block-break`, `block-place`, single and in pairs; the first with priority, parent and `__global__` as well. | The rows about wind in section 6. The owner's wind moves everything, a stranger's and that of a dispenser outside nothing. `use` and `interact` leave candles alone, the rest is about all of them. Priority and parent change nothing. | nothing moves, not even for the owner: a mistake of the first trial, whose charges moved nothing on a server without the original either |
| 39 | Breezes outside that shoot at a player at the border and inside, also with `build deny`. | Everything moves, unless `breeze-charge-explosion`, `use` or `interact` is deny. | only what the breeze's own region holds |
| 40 | The gust of a mace with "wind burst", of the owner and of a stranger, with these flags. | It moves everything for both, unless `other-explosion` or `block-break` is deny; `use`, `interact` and `build` change nothing. | asked like using them |

**Tried for `/locate`,** 2026-12-25, the same server and versions

| # | Setup and action | What happened | Assumed before |
|---|---|---|---|
| 41 | `/locate` with the beginning of a name that fits one or two players, `@name` in other case, `*`, `#near`, `#world`, a player in the Nether, oneself, two names, a switch; by an operator, a player without the permission and the console. | One player: the compass gets their block. Several: refused. `@name` ignores case, also for `/god`, `/ungod`, `/heal` and `/slay`. The player in the Nether is found. The console is refused. | `@name` minds case |
| 42 | The player found walks on; the sender dies, changes the world; `/locate` alone in the Overworld, the Nether and the End, and after `/setworldspawn`. | It stays where it was. After death and in another world it points to the server's spawn again. Alone it means the spawn of the world the sender is in. | nothing |

**Not seen,** so these stay as written: the rows named below the tables in section 5; whether `interact deny` also keeps members from mounting; explosions other than creepers and TNT at a border; everything still marked **[A]** elsewhere, none of which holds up a package.

## 22. The first version and what can come later

**First version:** regions with everything in sections 3 to 10, all flags whose event exists, the commands of section 11 except those marked, the settings marked "common" and "rare", host keys, storage, import, protection contract, placeholders, events.

**Not in the first version:** the following. Everything marked *later* has its place: flags, settings and commands are one entry each in a list.

| What | When | Why |
|---|---|---|
| Build permissions (14) | **there, in the version after the first** | Large, but independent of regions; many servers do not use them. |
| Functions for plugins (17.4) | **there** | As planned in section 14 of the architecture. |
| Flags of other plugins (17.4) | **there** | As planned in section 14 of the architecture. |
| `//wea`, `//wer`, `edits-only-inside-regions` (18) | **there** | Needs `may_area`. |
| `/locate` | **there, in the version after 0.2.0** | Needs a Soulshale with the calls for the compass of one player (`soulshale.players` 1.31). |
| `strict.jukeboxes` (12.14) | built, for a Soulshale after beta.40 | It is off by default, as in the original. |
| Popular flags of the add-on WorldGuard Extra Flags Plus (commands on entering, flying, walking speed, keep inventory, effects, teleport on entering …) | **specified in [extra flags](extra-flags.md)**, which says what is built; the rest later | Not part of the original, but widely used: 49 flags. |
| Chest protection by signs `[Lock]` | **left out, unless users ask** | The original advises against it and will remove it: names instead of UUIDs, no protection against hoppers. |
| Simulated sponges | **left out** | Obsolete since Minecraft 1.8; the original will remove them. |
| MySQL for regions and blacklist log | **left out for good** | Section 20. |
| `/wg profile`, `stopprofile`, upload of reports | **left out for good** | Section 20. |
| Infinite stacks, traces of unknown causes, pretended players, `emit-block-use-at-feet`, `use-creature-spawn-event`, statistics | **left out for good** | Make no sense on Soulshale (12.12). |

## 23. Licence

- WorldGuard is still under the **LGPL, version 3** (its page on Modrinth, state 2026-12-13, says `LGPL-3.0-only`; its documentation says the same for contributions). Our plugins are under Apache-2.0.
- **What follows:** nothing of WorldGuard may go into SoulGuard: no code, no translated code, no texts, no messages, no documentation, no default files with their comments. Names of commands, flags and settings and the form of a data file are needed so that users find their way; they are used as facts, everything around them is written new.
- The name "WorldGuard" appears only where it is needed to say what SoulGuard replaces or imports. No logo; the page says that there is no connection to EngineHub.
- This is our reading, not legal advice.

## 24. Decisions on the scope

1. **Permissions:** only `soulguard.*`, with a table for changing over, as in SoulEdit. `worldguard.*` is not read. (sections 20, 25)
2. **Blacklist and build permissions** are not part of the first version; both followed right after it. (sections 12.2, 13, 14, 22)
3. **Regions in MySQL** are imported only from the file, after WorldGuard's own command has written it. (sections 16.3, 20)
4. **Chest protection by signs** is left out. (sections 12.12, 22)
5. **Popular extra flags** of the add-on follow after the first version, package by package, as [extra flags](extra-flags.md) says. (section 22)
6. **Java plugins that need WorldGuard** (ProtectionStones, AreaShop …) do not find it with SoulGuard, and the page says so clearly. Such servers can go on running WorldGuard on Soulshale's layer for Java plugins. An imitation of WorldGuard's interface would be a project of its own.

The original was tried on a test server; section 21 has the results.

## 25. Commands and permissions at a glance

- By default all permissions are for operators only. `/rg info`, `list.own` and the like are not free by default either, as in the original.
- **Permissions of one region:** a command that shows `<region>` permits if one of these is given: `<node>.<region>`, `<node>.own.<region>` for owners, `<node>.member.<region>` for members (owners included), or the node without a name for all regions. `*` in place of the name depends on the permission plugin.
- **`/rg flag`** needs either `soulguard.region.flag.<region>` (all flags), or both of these: `soulguard.region.flag.regions.[own.|member.]<region>` for the region **and** `soulguard.region.flag.flags.<flag>.<value>.[own.|member.]<region>` for the flag. The value stands in lower case without spaces, dots and commas; `unset` when the flag is removed. The six [extra flags](extra-flags.md) that run commands need `soulguard.region.flag.flags.<flag>`, or that with the value, in any case. A permission that ends earlier (`…flags.use`) covers everything below it if the permission plugin reads it so.
- **Changing over:** all nodes are called as in the original with `soulguard` instead of `worldguard`, except the rows marked *new* or *gone*.

| Command | Aliases | Permission | Importance | Sender | Version |
|---|---|---|---|---|---|
| `/rg define` | `create`, `def`, `d` | `soulguard.region.define` | common | world | 1 |
| `/rg redefine` | `update`, `move` | `soulguard.region.redefine.<region>` | common | world | 1 |
| `/rg claim` | | `soulguard.region.claim` | common | player | 1 |
| `/rg remove` | `rem`, `delete`, `del` | `soulguard.region.remove.<region>` | common | world | 1 |
| `/rg addmember` | `addmem`, `am` | `soulguard.region.addmember.<region>` | common | world | 1 |
| `/rg addowner` | `ao` | `soulguard.region.addowner.<region>` | common | world | 1 |
| `/rg removemember` | `remmember`, `removemem`, `remmem`, `rm` | `soulguard.region.removemember.<region>` | common | world | 1 |
| `/rg removeowner` | `remowner`, `ro` | `soulguard.region.removeowner.<region>` | common | world | 1 |
| `/rg select` | `sel`, `s` | `soulguard.region.select.<region>` | common | player | 1, needs SoulEdit |
| `/rg info` | `i` | `soulguard.region.info.<region>` | common | any | 1 |
| `/rg flags` | | `soulguard.region.info.<region>` | common | world | 1 |
| `/rg list` | | `soulguard.region.list`, `soulguard.region.list.own` | common | world | 1 |
| `/rg flag` | `f` | `soulguard.region.flag…` (above) | common | world | 1 |
| `/rg setpriority` | `priority`, `pri` | `soulguard.region.setpriority.<region>` | common | world | 1 |
| `/rg setparent` | `parent`, `par` | `soulguard.region.setparent.<region>` | common | world | 1 |
| `/rg teleport` | `tp` | `soulguard.region.teleport.<region>`, `…teleportcenter.<region>` | common | player | 1 |
| `/rg bypass` | `toggle-bypass` | `soulguard.region.toggle-bypass` | common | player | 1 |
| `/rg load`, `/rg save` | `reload`; `write` | `soulguard.region.load`, `soulguard.region.save` | common | any | 1 |
| `/rg takeback` | | `soulguard.region.takeback` | rare | any | 1 |
| `/rg migrateheights` | | `soulguard.region.migrateheights` | rare | world | 1 |
| `/rg migrateuuid` | | `soulguard.region.migrateuuid` | rare | any | 1 |
| `/rg migratedb` | | *gone* | rare | | never |
| `/god`, `/ungod` | | `soulguard.god`, `soulguard.god.other` | common | any | 1 |
| `/heal` | | `soulguard.heal`, `soulguard.heal.other` | common | any | 1 |
| `/slay` | | `soulguard.slay`, `soulguard.slay.other` | common | any | 1 |
| `/stack` | `/;` | `soulguard.stack` | common | player | 1 |
| `/locate` | | `soulguard.locate` | rare | player | there, in the version after 0.2.0 |
| `/stopfire`, `/allowfire` | | `soulguard.fire-toggle.stop` | common | any | 1 |
| `/stoplag` | `/halt-activity`, `/haltactivity` | `soulguard.halt-activity` | rare | any | there, in the version after the first |
| `/soulguard version` | | everybody with one of the nodes | common | any | 1 |
| `/soulguard reload` | | `soulguard.reload` | common | any | 1 |
| `/soulguard flushstates` | `clearstates` | `soulguard.flushstates` | rare | any | 1 |
| `/soulguard running` | `queue` | `soulguard.running` | rare | any | 1 |
| `/soulguard report` | | `soulguard.report` | rare | any | 1 |
| `/soulguard why` | `debug testbreak`, `testplace`, `testinteract`, `testdamage` | `soulguard.debug` *new* | common | player | 1 |
| `/soulguard import` | | `soulguard.import` *new* | common | any | 1 |
| `/wg profile`, `/wg stopprofile` | | *gone* | rare | | never |

| Other permission | Allows |
|---|---|
| `soulguard.notify` | messages of `notify-enter`, `notify-leave` and the blacklist |
| `soulguard.region.wand` | the region wand |
| `soulguard.region.bypass.<world>` | section 2.5 |
| `soulguard.region.unlimited` | claims without limits |
| `soulguard.region.locationoverride.<region>` | places outside the region |
| `soulguard.god.override-regions` | stay invincible where `invincible` is deny |
| `soulguard.auto-invincible` | section 8.4 |
| `soulguard.override.potions`, `soulguard.override.lighter` | use what the settings forbid |
| `soulguard.worldedit.bypass` | edit with tools where the flag `worldedit` is deny, section 18 |
| `soulguard.build.…` | section 14, later |
| *gone:* `chest-protection.override`, `override.infinite-stack`, `stack.illegitimate`, `report.pastebin`, `profile`, `region.migratedb`, `debug.event` | belong to things that do not exist here |

## 26. Sources

Read on 2026-12-23. The documentation is `worldguard.enginehub.org/en/latest/`; the letters name its pages.

| Letter | Page |
|---|---|
| F | `regions/flags/` |
| PR | `regions/priorities/` |
| G | `regions/global-region/` |
| S | `regions/scope/` and `config/` (origin of beings) |
| CL | `regions/claiming/` |
| ST, SD | `regions/storage/` |
| R | `regions/commands/`, `regions/wand/`, `regions/quick-start/`, `regions/common-scenarios/` |
| C | `commands/` |
| P | `permissions/` |
| BP | `build-perms/` |
| B | `blacklist/` |
| H | `host-keys/`, `chest-protection/`, `config/` |
| Q | `faq/`, `advanced/event-logging/` |
| D-E, D-F, D-S, SQ | `developer/regions/`: events, custom flags, spatial queries |
| RN | release notes on `modrinth.com/plugin/worldguard`, versions 5.5 to 7.0.22; also the licence |

Plugins named in section 17: their public pages on Modrinth, Hangar, SpigotMC and their own documentation. Example data: two `regions.yml` files that server owners published.
