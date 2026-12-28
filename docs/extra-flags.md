# SoulGuard: the popular extra flags

This document says what SoulGuard does with the 49 flags many servers know from an add-on for WorldGuard, what Soulshale has for them, and in which packages they are built. It belongs to the [behaviour specification](specification.md) ("the specification") and the [architecture plan](architecture.md) ("the plan", package L8).

**Built so far:** L8a to L8j (section 9), that is `villager-trade`, `enderchest-access`, `frostwalker`, `nether-portals`, `item-durability`, `lightning-damage` and `godmode`, all commands, teleports and sounds, flying, speeds, gliding and effects, who may enter by level, permission and number of players, the lists of blocks and mobs (`allow-block-place`, `allow-block-break`, `deny-block-place`, `deny-block-break`, `deny-mobspawn`), items and workstations, chunks that stay loaded, what the dead keep, what stands around chat lines, where editing tools work, hidden players, players who do not push each other, and everything that holds for all of them.

"The add-on" is WorldGuard ExtraFlags Plus 4.4.7 of 2026-12-18; it continues WorldGuard Extra Flags, whose 26 flags it all has. Names, values, defaults and behaviour follow it; every description and text here is our own. Its public pages were read (section 11) and its published build was watched from outside on a test server, with scripted players, on Paper 26.3 with WorldGuard 7.0.22 (section 8); never its source. State of Soulshale: `dev` at `a55b4b5b1`, read only. SoulGuard needs beta.40, which has all of it but what section 7 still names.

**Marks:** **[T]** was observed on the add-on; where its pages say something else, the observation counts. **[A]** is an assumption: the public pages are silent or unclear, and it was not tried. **Waits** means that Soulshale lacks something (section 7). All costs are estimates **[A]** that follow from measurements in section 9 of the plan.

## Contents

1. Rules for all of them
2. The flags
3. What Soulshale has, and what each flag costs
4. Settings
5. Bringing the add-on's data over
6. What does not come along
7. What Soulshale lacks
8. What was observed
9. Work packages
10. Differences from the add-on
11. Licence and sources

---

## 1. Rules for all of them

- **They are flags like any other:** `/rg flag`, region groups (`-g`), parents, priorities, `__global__`, permissions of single flags and the placeholder `%soulguard_flag_<flag>%` work as in the specification. The value at a place is found as in its section 4.6. The group is `all` unless told otherwise.
- **Default:** none of them does anything as long as no region sets it. Where the table names `allow` as the default, that is what the game or the other flags do anyway.
- **Whom:** players. Exceptions stand at the flag.
- **Bypass.** The add-on says that whoever has the bypass passes *most* of the flags until `/rg bypass`, without naming the others. Observed **[T]**, and we do the same:
  - **B** in the tables: does not hold with bypass. That is nearly everything that refuses, changes or moves somebody.
  - **–**: holds for everybody. These are chat prefix and suffix, sounds, keeping items and experience, `join-location`, `respawn-location`, `chambered-enderpearl` and `godmode deny`.
  - Not tried with bypass, **[A]**: `console-command-repeat`, `console-command-timer`, `hide-players`, `disable-collision`.
- **Beside another flag that asks the same question** both are asked, and one deny refuses. So nobody has to know which of the two a region uses. Each such pair is named at the flag.
- **Refusals** use the message, the pause between two messages and the `deny-message` of the specification's section 2.6. The add-on waits 2 seconds, SoulGuard half a second; `refusals.repeat-after-ms` changes that.
- **Inside when it changes:** when a flag that holds for a player inside is set, changed or removed, it counts at once, also for those who stand still, as `game-mode` does. In the add-on that is so for effects and sounds only; speeds and flight wait until the player enters or leaves **[T]**. Teleports and commands never start this way, neither there nor here.
- **Lists** are separated by commas and replaced as a whole. The word `clear` instead of a value removes the flag, but only for the flags of this document, because the add-on's pages name it. There it only empties the lists of commands and of mobs; the other flags refuse it, and `chat-prefix` takes it as its text **[T]**.
- **Names in lists** are the game's, in any case and with or without `minecraft:`: `STONE`, `stone`, `minecraft:stone`. Lists of blocks and items also take tags (`#minecraft:logs`), which the add-on refuses **[T]**.

## 2. The flags

### 2.1 Teleporting

A place is `here`, `x,y,z`, `x,y,z,yaw,pitch` or, as the add-on's pages write it, `world,x,y,z,yaw,pitch`; the add-on itself refuses the form with a world **[T]**. With a world in front it may lie in another world. `location-flags-only-inside-regions` does not count for these four, because they usually lead elsewhere **[A]**.

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `teleport-on-entry` | place | B | Whoever enters the region is teleported there. |
| `teleport-on-exit` | place | B | Whoever leaves on their own feet, riding or pushed is teleported there. Teleports and respawning do not count, unless `extra-flags.teleport-on-exit-ignores-teleports = false`. |
| `join-location` | place | – | Whoever joins the server inside the region appears there instead. |
| `respawn-location` | place | – | Whoever dies in the region respawns there. |

- **Entering** is what section 8.1 of the specification calls it, by any means, joining excluded. Walking around inside does nothing, nor does setting the flag while somebody stands there **[T]**.
- **When:** after the step, in the next tick. Farewell, greeting and commands of this step come first.
- **Chains, but no circles:** whoever is teleported into another region with `teleport-on-entry` is sent on from there **[T]**. Each region does so at most once until the player takes a step of their own. In the add-on two regions that lead into each other hang the server for good **[T]**.
- **If one step triggers both,** `teleport-on-entry` wins **[T]**.
- **Riders** get off first. The mount stays, or drives on empty **[T]**.
- **`entry` at the target** is asked as for every teleport. If it refuses, the player stays where they are, inside the region just entered, and is told **[T]**.
- **A world that does not exist (any more):** nothing happens; the console names region and flag once.
- **`respawn-location` and `spawn`:** if both have a value for the player, `spawn` counts **[T]**. It holds only for members unless told otherwise, so strangers go to `respawn-location`. Both rank above bed and anchor **[T]**.

### 2.2 Commands

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `command-on-entry`, `command-on-exit` | list of commands | B | The player runs them, with their own permissions. |
| `console-command-on-entry`, `console-command-on-exit` | list of commands | B | The console runs them. |
| `console-command-repeat` | list of `<seconds> <command>`, 1 to 60 | B | The console runs the command every so many seconds while the player is inside. **Switched off by default** (section 4). |
| `console-command-timer` | the same, 1 to 300 | B | The same, but the time starts afresh whenever the player comes in. **Switched off by default.** |

- **Writing them:** with or without `/`. Several are separated by commas; one that contains a comma stands in double quotes. A quotation mark between `{` and `}` or `[` and `]` does not end it, so a command with JSON inside needs no further signs. The add-on cuts such a command at each comma inside of the JSON and then runs neither half **[T]**. Upper and lower case stay.
- **Placeholders:** `%player%`, `%username%`, `{player}`, `{username}` are the name, `%uuid%`, `{uuid}` the UUID. No others, because a command of the console must not contain text players can choose.
- **A name with characters other than letters, digits, `_`, `.` and `-`** is replaced by the UUID. Without online mode somebody could otherwise call themselves `@a`.
- **What counts as entering:** these flags count per region, not per place. When a player comes into one or more regions, the lists of all of them run, highest priority first, then by id; on leaving likewise. A list that held already at the old place, or still holds at the new one, does not run again; what counts is the text of the list, also between two regions and between parent and child. So whoever walks from a shop back into the town around it does not trigger the town's commands again. All of this **[T]**.
- **Joining** inside runs none, nor does **leaving the server**. Teleporting and respawning count as entering and leaving; whoever dies in a region and respawns in it has not left it **[T]**.
- **Who may set them:** a list of commands needs the permission `soulguard.region.flag.flags.<flag>`, or the one with the value behind it, also from whoever may set all other flags with `soulguard.region.flag.<region>`. Otherwise owners of a region who may set flags could do whatever the console can, and operators who walk in would run the commands of others with their own rights. Taking such a flag away needs nothing more than for other flags.
- **Commands run as given:** the flags `blocked-cmds` and `allowed-cmds` do not hold for them, and a mistake in one does not stop the next.
- **`console-command-repeat`:** the first run comes after the full time. The time goes on while the player is outside or offline, so coming back quickly earns nothing sooner; a run that became due outside comes on returning, one only. A restart of the server forgets it **[T]**. It is kept at most for 10,000 pairs of player and command.
- **`console-command-timer`:** nothing is kept; leaving, dying or quitting starts again from zero **[T]**.
- Teleport commands in these flags work here, but `teleport-on-…` is better: it cannot go round in circles.

### 2.3 Moving

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `walk-speed` | decimal | B | Walking speed inside. The game's own is **0.2**. |
| `fly-speed` | decimal | B | Flying speed inside. The game's own is **0.1**. |
| `fly` | state | B | allow: players may fly inside. deny: they may not, also in creative mode **[T]**. |
| `glide` | `allow`, `deny`, `force` | B | deny: elytra do not work; whoever comes in gliding stops. force: whoever is in the air glides, without elytra too. allow: the game's rules, to lift a deny of a region below. |
| `frostwalker` | state | B | deny: the enchantment makes no ice. Beside it `frosted-ice-form` is asked. |

- **On leaving** the earlier speed and the earlier right to fly come back, also on quitting, when the flag goes and when SoulGuard is switched off. They are written to disk first, together with the earlier game mode (plan, section 5.3), because the server saves speed and flight with the player: a crash would otherwise let somebody fly for good.
- **Values outside -1 to 1** can be set and count as -1 or 1. The scale is the one of the add-on, twice the number the game stores **[T]**.
- **`fly deny`** takes flight granted by a command or another plugin as well; it comes back on leaving. Whoever loses flight in the air falls and is hurt as usual, with either value: also whoever flies out of a region with `fly allow` **[T]**.
- **Spectators** keep their flight. The add-on takes it from them as well **[T]**; without it they fall through the ground into the void.
- **A command inside,** such as one that gives another speed, holds until the player comes to another region or changes the game mode.
- **`glide force`** begins as soon as a player moves in the air, and ends on the ground, in water and in a vehicle, and while they fly.
- **Together with `game-mode`:** first the mode, then flight. If the mode changes inside or the player changes worlds, flight and speeds are set again.

### 2.4 Protection and survival

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `godmode` | state | – | allow: as `invincible allow`, as the add-on's page says; on a server without EssentialsX its flag protects nobody **[T]**. deny: switches `/god` off on entering; it stays off after leaving, unless `extra-flags.godmode-returns = true`. |
| `keep-inventory` | true/false | – | true: whoever dies here keeps all items. false: they drop, whatever the game rule says. |
| `keep-exp` | true/false | – | The same for experience, independently of `keep-inventory`. |
| `item-durability` | state | B | deny: tools, weapons and armour do not wear out. |
| `lightning-damage` | state | – | deny: lightning strikes, but does not hurt players. The fire it lights and the damage of that are not part of it. |

- `godmode` and `invincible`: a deny in either one counts first, then an allow in either one. `soulguard.god.override-regions` holds against both.
- **Keeping one without the other:** with `keep-inventory true` alone no item drops, but experience does, as in the game. With `keep-exp true` alone it is the other way round **[T]**. An item with the curse of vanishing stays, too, as with the game rule. Spectators keep everything, whatever the flags say, as in the game. The choice holds as well for whoever quits while they are dead (but see X7).
- **false with the game rule on:** in the add-on the items and the experience are gone, neither kept nor dropped **[T]**. Here they drop as without the rule. With the rule off, false changes nothing.
- `lightning-damage` stands beside `lightning`, which stops the bolt itself, and the setting `player-damage.disable-lightning-damage`, which holds for a world.

### 2.5 Chat, effects, sounds

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `chat-prefix`, `chat-suffix` | text | – | Stands before the whole line, the name included, or behind the whole line, of messages somebody sends from inside **[T]**. |
| `give-effects` | list of `<effect> [strength] [particles]` | B | The effects hold while the player is inside. Strength 0 is level I and the default, particles are `false` by default **[T]**. |
| `blocked-effects` | list of effects | B | These effects do not work inside. |
| `play-sounds` | list of `<sound> <interval in ticks> [source] [volume] [pitch]` | – | Played to the player on entering and then again after each interval; with -1 only once. Stops on leaving **[T]**. |

- **Colour:** that of the prefix goes on over name and message until another one comes, as in the add-on **[T]**. Whoever does not want that ends the prefix with `&r` or `&f`.
- **Whose place counts:** the speaker's, not the reader's **[T]**.
- **The name** in such a line is the one another plugin gives the player, or theirs in the format of their team, as in the server's own line.
- **Chat texts** take colours and placeholders like every text of a flag, also those of other plugins. They stand around the line, whoever writes it, and beside what other plugins add there, sorted by the plugins' names. The placeholders `%soulguard_flag_chat-prefix%` and `%soulguard_flag_chat-suffix%` are there as well, for a chat plugin that puts them elsewhere; then `extra-flags.chat-texts-around-lines` has to be false, or they are there twice. With Soulshale's profile `vanilla` such a line reaches the players as a message of the server, because that profile has no type of chat for it.
- **Colour beside a chat plugin:** the prefix colours only the server's own line. The line of a chat plugin, and one whose words a plugin has changed, keeps its own colours.
- **`give-effects`:** milk, a totem and commands do not take the effect away inside. On leaving it ends, and an effect of the same kind the player had before, stronger or weaker, comes back with the time it has left. That time runs on inside; milk and commands end the earlier effect **[T]**.
- **Typing it:** the pages of the add-on write `strength:1:false`, the add-on takes only spaces **[T]**. We read both. It writes `minecraft:strength 1 false` to the file.
- **`blocked-effects`:** an effect the player brings along is taken away and comes back on leaving, with the time left; that runs on inside. One that is given inside does not take hold, wherever it comes from, but comes on leaving if there is time left **[T]**. An effect that is both given and blocked is blocked. Milk that is drunk inside does not end a blocked effect, because the game only tells of effects that are there.
- **Several regions with the same priority** give and block together; of one effect that is given twice the stronger one holds.
- **A name the game does not have** is refused. In the file such a value stays, does not count and is named with its line.
- **Names of effects:** the game's and the old ones: `slow`, `fast_digging` (haste), `slow_digging` (mining fatigue), `increase_damage` (strength), `heal`, `harm`, `jump`, `confusion` (nausea), `damage_resistance`. Spaces count as `_`.
- **After a crash** no given effect stays and no taken one is lost; it is written down as in 2.3. That holds for quitting as well, where the add-on loses the taken effect and leaves the given one for up to 16 seconds **[T]**.
- **Sounds** are all that `/playsound` knows, also those of resource packs. The source is one of the game's (`master` is the default, `records`, `ambient` …), the pitch 1. The volume is by default so high that the sound does not fade while the player walks through the region. An interval of 0 or 1 plays in every tick **[T]**.
- **A name that can be no sound,** such as `BLOCK_NOTE_BLOCK_PLING`, is refused. The add-on takes it, plays nothing, and from then on its handling of this player fails until they join again **[T]**.

### 2.6 The world

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `worldedit` | state | B | deny: SoulEdit and other editing tools change nothing here, for members either. allow: as not set, to lift a deny of a region below. |
| `nether-portals` | state | B | deny: nobody lights a nether portal here. Those that stand here still take players and beings through **[T]**, although the add-on's page speaks of using them, too; `extra-flags.nether-portals-also-using = true` stops that as well. A portal that somebody who travels would make here is refused as well, whether they may build or not **[A]**. Beside it `build` and `regions.nether-portal-protection` count as before. |
| `chunk-unload` | state | – | deny: the chunks of the region stay loaded and go on working as long as the server runs. |
| `villager-trade` | state | B | deny: no trading with villagers and wandering traders. Beside it `strict.trading` counts. |
| `enderchest-access` | state | B | deny: ender chests do not open. |
| `inventory-craft` | state | B | deny: what one crafts in the four fields of the inventory cannot be taken out. A crafting table is not meant. |

- **`worldedit deny` on `__global__`** and `allow` on one region: edits only in that region. `allow` gives nobody a right they lack: SoulGuard always asks for each edit whether the player may build, which the original does not.
- **Bypass for `worldedit`** also comes with the permission `soulguard.worldedit.bypass`, by default for nobody but operators. `/rg bypass` switches it off as well, so that an operator can try the flag.
- **`chunk-unload`** has no player and no group; `/rg flag … -g` is refused. A child without a value of its own takes that of its parent, so a template can hold the flag. Whether the regions overlap does not matter: a chunk stays as soon as one region with `deny` has a block in it, whatever others with a higher priority say, and counts once.
- **The limit:** a world keeps at most `extra-flags.max-kept-chunks` chunks. The regions with the highest priority come first, equal ones by their names. One that would go beyond the limit is not kept at all, smaller ones behind it still are; the console and `/rg flag` name it with the chunks of the box around it. The order depends on nothing else, so a restart changes nothing. Even with 0 no world keeps more than 1,000,000.
- On `__global__` it is refused; if it stands there in the file, the console says that it does nothing.
- `chunk-unload` keeps the chunks from the start of the server on, which costs time and memory whether somebody is there or not. `/rg flag` names their number, of the region and of the world.
- **A server that pauses without players** (`pause-when-empty-seconds` in `server.properties`, 60 by default) keeps these chunks loaded, but nothing works in them until somebody joins. -1 or 0 lets them go on.

### 2.7 Blocks and items

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `allow-block-place`, `allow-block-break` | list of blocks | B | These blocks may be placed or broken, even if `build`, `block-place` or `block-break` say no. |
| `deny-block-place`, `deny-block-break` | list of blocks | B | These may not, for members either. |
| `deny-item-drops`, `deny-item-pickup` | list of items | B | These cannot be dropped or picked up. Beside them `item-drop` and `item-pickup` count. Tags such as `#minecraft:swords` and old names count, too. |
| `disable-completely` | list of `MACE`, `FIREWORK_ROCKET`, `WIND_CHARGE`, `TOTEM_OF_UNDYING`, `TRIDENT`, `GOAT_HORN`, `SPEAR` (all) or a single one such as `IRON_SPEAR` | B | These items do nothing: no use, no hit, no throw, no boost, no saving from death. |
| `disable-throw` | list of `EGG`, `SNOWBALL`, `ENDER_PEARL`, `EXPERIENCE_BOTTLE` | B | These cannot be thrown. The item stays. |
| `permit-workbenches` | list of `ALL`, `ANVIL`, `CARTOGRAPHY`, `CRAFT`, `ENDER`, `GRINDSTONE`, `LOOM`, `SMITHING`, `STONECUTTER` | B | **Forbids** these, in spite of its name. `ALL` leaves out ender chests, unless `extra-flags.permit-all-includes-enderchest = true`. |

- **In both lists:** `allow-…` counts, or `deny-…` with `extra-flags.check-order = "deny-first"`. **In neither:** the other flags decide as always; so a list of allowed blocks forbids no others **[T]**.
- **Only for members:** with `extra-flags.allow-block-place-needs-membership` (and `…-break-…`) an allowed list helps only owners and members. Together with `block-place deny` members can then place signs and nothing else.
- **Buckets:** emptying one places `water` or `lava`, filling one breaks it. `WATER_BUCKET` and `LAVA_BUCKET` in a list mean the same; the add-on refuses these two names **[T]**. If the block stands in water or takes it up, `extra-flags.waterlogged-check` says which is asked: the block (`host`), the water (`liquid`) or `both`, the default. With `both` a list applies if it names either one, on breaking and on placing **[T]**. Only blocks that can hold water as a part of them count, not kelp or seagrass.
- **Names:** blocks as Minecraft calls them, in capitals or not, and tags such as `#minecraft:logs`. Old names count as the ones of today. `TORCH` also means the one at a wall, and so with signs, banners, heads and corals. A fire somebody lights is the block `FIRE`.
- **A name the server does not know** is refused when it is typed, and all of them are named. In a file it stays, does nothing, and the console names it at loading. Both also hold for the lists of beings, `deny-spawn` included.
- **Whom:** players only. A piston moves a block that `deny-block-…` names **[T]**. Water, mobs and explosions go by the flags they always went by, too **[A]**. Editing tools do not count either: their question names no block (specification, section 20).
- **`permit-workbenches`** also stops the menus when a command opens them. Which menu is meant is decided by its kind, not by the block. `extra-flags.permit-workbenches-also-placing = true` forbids placing those blocks as well. If a block opens the menu, its region counts, otherwise that of the player. Menus other plugins open are theirs.
- **`disable-completely`:** `FIREWORK_ROCKET` stops the rocket itself, not one shot with a crossbow **[T]**. Dispensers are not affected **[A]**. A click that opens or switches a block is about the block, whatever is in the hand. Whoever comes in with a drawn trident or a charged spear stops using it. A refused trident with Riptide neither wears nor launches its owner. A refused jab of a spear hits nobody, the leap of its enchantment stays out, and the spear does not wear; the player still sees their own swing.
- **Nothing is lost or doubled:** dropping, picking up, throwing and crafting are refused before the game moves an item. Two drops cannot be held back by any plugin: what has no room any more, such as an item at the cursor above a full inventory, falls to the ground; and so does what somebody has on them when they die.
- **`deny-item-pickup`** says nothing, because it would do so in every tick for whoever stands on the item.
- `permit-completely`, an old name of `disable-completely`, is read and written back under the new one. Version 4.4.7 does not know it and leaves it in the file unread **[T]**.

### 2.8 Mobs

`deny-mobspawn`: a list of categories and entity types that do not appear in the region. It stands beside `deny-spawn` and `mob-spawning`; one refusal is enough. It has no subject, so the groups for members and owners do nothing (specification, 4.6).

| Category | Beings |
|---|---|
| `ALL_HOSTILE` | all monsters, bosses included; also enderman, piglin, zombified piglin and hoglin, which only attack sometimes |
| `ALL_NEUTRAL` | bee, dolphin, fox, goat, iron golem, llama, panda, polar bear, snow golem, trader llama, wolf |
| `ALL_PEACEFUL` | everything else that lives, villagers, bats, allays, fish and armour stands included |
| `ALL` | all three |

`ALL_PEACEFUL` therefore also keeps players from putting up armour stands. The table is our own list beside the catalog of beings; a being the table does not know counts as peaceful, as in the add-on. An old name such as `PIG_ZOMBIE` counts as the one of today.

### 2.9 Who may enter

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `entry-min-level`, `entry-max-level` | `<number> XP` or `<number> %placeholder%` | B | Only players with at least, or at most, this level of experience enter. With a placeholder its whole number counts instead. A number alone means `XP`; the add-on's page has it, the add-on refuses it **[T]**. |
| `entry-permission` | permission | B | Only who has it enters. |
| `entry-deny-permission` | permission | B | Who has it does not enter. If both are set for a player, only `entry-permission` counts. |
| `player-count-limit` | whole number | B | No more than so many players in the region. 0: no limit **[T]**. |
| `chambered-enderpearl` | state | – | deny: pearls the player has thrown before entering vanish on entering, so that they cannot pull somebody back out or in later. Those in other worlds and from before a restart count, too. Joining inside is no entering. |

- **Level and permission are asked like `entry`:** on coming in by any means, and inside at every step onto another block. Whoever drops below the level inside stays, but each step deeper in is refused **[T]**; the way out as with `entry` **[A]**. The answer of a placeholder counts for one second, so that walking does not ask it at every step.
- **`player-count-limit`** is asked only on coming in, also by teleport **[T]**.
- **Refused** as with `entry` (specification, 8.1), with a message that names what is wanted and what the player has. `entry-deny-message` replaces it. The messages come at most every 2 seconds.
- **A placeholder nobody answers,** or whose answer is no whole number, refuses, and the console says so once. The value has room for one placeholder, whole and with nothing around it: `30 %player_level%`.
- **It counts** the players online whose place lies in the region where the flag is set, whoever they are: members, spectators and those with bypass included. Joining inside always works **[T]**. Where a parent elsewhere or a template sets it, each region that takes it from there counts its own players.
- **Two at once** do not get the last place: whoever is let in has it from that moment. If another plugin stops the step after all, the place is free again a tick later.
- **Members** are held up, too **[T]**, unless a group is given: `-g nonmembers`. The add-on ignores the group at `player-count-limit` **[T]**.
- **Placeholder** `%soulguard_players_in_region_<region>%`: players in the region at this moment, over all worlds that have one of this name; 0 if there is none. `__global__` counts everybody in worlds with such a region.

### 2.10 Seeing and pushing each other

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `hide-players` | true/false | B | Players inside are invisible to all others, also in the list of players. **Switched off by default** (section 4). |
| `disable-collision` | true/false | B | Players inside do not push each other. |

**`hide-players`:**

- **All others** are the players of all worlds: those outside, those who are inside themselves, members and admins **[A]**. Players inside do not see each other either. Everybody goes on seeing themselves.
- **It follows the player:** entering and leaving by any means, joining, dying and coming back to life, changing worlds. Whoever joins inside is hidden before others in the same world hear of them; players in other worlds are told right after it, so the name could be in their list for a moment.
- **It counts at once** for those who stand inside when the flag, the region or the setting changes, as in section 1.
- **Other plugins:** the server keeps apart what each plugin hides. Whoever is hidden by another plugin, such as an admin who has vanished, stays hidden on leaving the region, and is hidden inside even if that plugin shows them again.
- **Only sight:** messages about joining, leaving and dying, chat, sounds and commands name them as ever.
- **Without SoulGuard,** such as when it is switched off or reloaded, everybody is seen, until it runs again.

**`disable-collision`:**

- **Whoever is inside** pushes nobody and is not pushed: not by players, and not by mobs either, as with the rule `never` of a team, which the add-on uses.
- **Whoever is outside** still moves away from somebody who stands inside, because each client moves its own player. Where everybody inside has the flag, nobody pushes anybody; with a group or bypass only those it holds for are left alone.
- **It follows the player and counts at once,** as `hide-players` does. It ends on leaving, when the flag or the region goes, and when SoulGuard is switched off.
- **Teams** stay as they are, with their colours, prefixes and rules (section 6).
- **Other plugins:** the server has one switch for all of them. Whom another plugin keeps from being pushed already stays so on leaving the region; one that switches pushing on again for somebody inside wins until they come into the next region. The rule of a team that a plugin sends to the client by itself counts there.

## 3. What Soulshale has, and what each flag costs

A handler rests until a region in some world sets one of its flags. An event whose handlers all rest costs about 15 ns. Flags have numbers and take no memory as long as no region sets them: with these there are 152 of 256.

**While used** means: on a server where at least one region sets the flag, for everybody the event concerns, also outside of the region. "Answer" is the decision itself, 0.06 µs without a region at the place and about 0.3 µs with up to four.

| Flags | What serves them | In beta.39 | While used |
|---|---|---|---|
| `teleport-on-entry`, `-exit` | `PLAYERS_MOVED` as for greetings, `PLAYER_TELEPORT`; a teleport in a task | yes | per step onto another block one comparison, 0.15 to 0.5 µs, shared with greetings and effects |
| `join-location` | `PLAYER_SPAWN_LOCATION` | yes | once per join |
| `respawn-location` | `PLAYER_RESPAWN_LOCATION`, the handler `spawn` has | yes | once per death |
| `command-on-…`, `console-command-on-…` | the same step; `commands.run`, `run_console` | yes | the same comparison; the command itself only on entering |
| `console-command-repeat`, `-timer`, repeated sounds | the one task per second that heals and feeds; sounds repeat in ticks and get a task at the tick the next one is due | yes | per second or sound and player inside; no task without one |
| `walk-speed`, `fly-speed`, `fly` | `PLAYER_WALK_SPEED`, `PLAYER_FLY_SPEED`, `PLAYER_MAY_FLY`, `PLAYER_FLYING`; again after `PLAYER_GAME_MODE_CHANGE`, `PLAYER_CHANGE_WORLD` | yes | the same comparison |
| `glide` deny | `ENTITY_TOGGLE` with `GLIDE` | yes | per start |
| `glide` force | `GLIDING`, and `ENTITY_TOGGLE` refused when the game wants to end it | yes, tried (E14) | one event per tick for each player who glides without elytra |
| `frostwalker` | `ENTITY_BLOCK_FORM`, has a handler | yes | one more flag in an answer |
| `godmode` | the handlers of `invincible` and `/god` | yes | one more flag |
| `keep-inventory`, `keep-exp` | `PLAYER_DEATH`: `keep_inventory`, `level_fate`, `experience` | yes, since events 1.50 | once per death |
| `item-durability` | `ITEM_DAMAGE`, has a handler | yes | an answer per worn item |
| `lightning-damage` | `ENTITY_DAMAGE`, has a handler | yes | only for damage by lightning |
| `chat-prefix`, `-suffix` | `PLAYER_CHAT` with `add_before` and `add_after` (events 1.105); the server's own line is replaced only where the prefix colours it | no, needs a later Soulshale | once per message |
| `give-effects`, `blocked-effects` | `ENTITY_POTION_EFFECT`, `add_effect`, `remove_effect`; the effects somebody has: `effects` | yes | an answer per change of an effect on a player, and one look at the effects on entering |
| `play-sounds` | `players.sound`, `stop_sound` | yes | on entering |
| `worldedit` | `may_area` of the protection contract, which may be stricter for tools | yes, since services 1.2 | one more flag per set of regions in a box; asked off the tick |
| `nether-portals` | `PORTAL_CREATE`; with `nether-portals-also-using` `ENTITY_PORTAL_ENTER` | yes | once per portal lit; with the setting an answer per tick for each being in a portal |
| `chunk-unload` | `chunks.set_ticket` | yes | nothing per event. After a change of regions one look at all of them, in the background, and at most 256 tickets per tick; the loaded chunks cost what they cost |
| `villager-trade` | `PLAYER_INTERACT_ENTITY`, as `Action::Trade` | yes | one more flag |
| `enderchest-access` | `PLAYER_INTERACT`; needs an action of its own in SoulKit, today it is one with crafting tables | yes | an answer per click on one |
| `inventory-craft` | `CRAFT_ITEM` with the player's own menu, which the event names since beta.40 | yes | an answer per crafting there |
| `allow-…`, `deny-block-…` | `BLOCK_BREAK`, `BLOCK_PLACE`, `PLAYER_BUCKET`, have handlers | yes | one bit looked up per list and place, some ns |
| `deny-item-drops`, `-pickup` | `PLAYER_DROP_ITEM`, `ENTITY_PICKUP_ITEM`, `PLAYER_PICKUP_ARROW` with the item, as for the blacklist | yes | one bit per list |
| `disable-completely` | `PLAYER_INTERACT`, with which every use begins, a boost with a rocket as well; `PIERCING_ATTACK` for the whole jab of a spear, `PLAYER_ATTACK_ENTITY`, `PLAYER_LAUNCH_PROJECTILE`, `ENTITY_RESURRECT`; `ITEM_USE_END` on entering | yes | one bit per list, and one look at the player on entering |
| `disable-throw` | `PLAYER_LAUNCH_PROJECTILE` | yes | per throw |
| `permit-workbenches` | `INVENTORY_OPEN` with the kind of menu; ender chests as above | yes | per opened menu |
| `deny-mobspawn` | `PRE_CREATURE_SPAWN`, `ENTITY_SPAWN`, have handlers | yes | one bit per list |
| `entry-…`, `player-count-limit` | `PLAYER_MOVE`, `PLAYER_TELEPORT`, vehicles, as `entry` | yes | as `entry`; permission 0.07 µs, placeholder some µs, at most once per second and player, counting 200 players about 10 µs and only on coming in |
| `chambered-enderpearl` | the step onto another block; removing the entity | yes | on entering a region with it one look at the pearls of each world, whose owner is in their NBT; nothing is kept |
| `hide-players` | `set_entity_hidden` and `clear_entity_hidden`, since players 1.33 with a say of its own for each plugin; `PLAYER_JOIN` | no, needs a later Soulshale | the comparison per step that all flags about entering share. On entering, leaving and joining one call per player online, for those in other worlds in a task of their own; nothing while somebody stays inside |
| `disable-collision` | `COLLIDABLE` for the server's part and `PUSHED_ON_CLIENT` (entities 1.39) for the client's | no, needs a later Soulshale | the comparison per step that all flags about entering share. On entering a region that has it two properties are read and set, on leaving two are set; nothing while somebody stays inside |

**Lists** are turned into one bit per block, item or entity type when the state of the regions is made, once for each distinct list: about 150 bytes for a list of blocks. A handler never compares names.

**WASM build:** all of it is the same code. Commands of the console need the grant `commands.console`, those of players `commands.run`; without them these flags do nothing and the console says so, as with `commands.watch` (plan, 7.4). The layer lets a plugin keep 4,096 chunks in all worlds together; what `chunk-unload` wants beyond that is not kept, and the console says so. `worldedit` needs `services.provide`, like the whole protection contract.

## 4. Settings

Section `extra-flags` in `config.toml`. All hold for the whole server, as in the add-on; none costs anything while no region uses the flag.

| Setting | Default | Effect |
|---|---|---|
| `switched-off` | `["hide-players", "console-command-repeat", "console-command-timer"]` | These flags do nothing. They can be set; the answer says that they are switched off. Takes any flag of this document. |
| `teleport-on-exit-ignores-teleports` | true | Section 2.1. |
| `check-order` | `"allow-first"` | `"deny-first"`: section 2.7. |
| `allow-block-place-needs-membership`, `allow-block-break-needs-membership` | false | Section 2.7. |
| `waterlogged-check` | `"both"` | `"host"`, `"liquid"`: section 2.7. |
| `nether-portals-also-using` | false | Ours, section 2.6. |
| `permit-workbenches-also-placing` | false | Section 2.7. |
| `permit-all-includes-enderchest` | false | Section 2.7. |
| `chat-texts-around-lines` | `true` | Whether `chat-prefix` and `chat-suffix` stand around the chat lines by themselves. False for a chat plugin that puts them into its line with the placeholders. |
| `chat-texts-around-lines` | true | Whether `chat-prefix` and `chat-suffix` stand around the chat lines by themselves. False for a chat plugin that puts them into its line with the placeholders (section 2.5). |
| `godmode-returns` | false | Section 2.4. |
| `max-kept-chunks` | 1024 | Ours, section 2.6; 0 for no limit but 1,000,000. |

`godmode-returns` and `godmode deny` need `use-player-move-event`: without it `/god` does not work inside, but comes back outside.

Messages are in the language files like all others; an empty text means silence.

## 5. Bringing the add-on's data over

**Regions.** The add-on keeps its flags in WorldGuard's `regions.yml`, beside all others. SoulGuard already reads and keeps flags it does not know. So:

- **A server that has imported before** needs nothing: with the version that knows a flag, its value counts from the next start on. Flags that begin to do something this way are named on the console once, because commands and teleports could surprise after a year. `known-flags.txt` in the plugin's folder holds those of the last start for that.
- **`/soulguard import`** takes them over with the regions. The report no longer lists them as unknown.
- **Forms of values,** as version 4.4.7 writes them **[T]**:

| Flags | In `regions.yml` |
|---|---|
| `command-on-…`, `console-command-on-…` | YAML list; each command with a `/` in front, also those of the console |
| `console-command-repeat`, `-timer` | YAML list of `<seconds> <command>`, without `/` |
| places | map with `world`, `x`, `y`, `z`, `pitch`, `yaw`, like `spawn` |
| `give-effects` | YAML list of `minecraft:strength 1 false`, always with strength and particles |
| `blocked-effects` | YAML list of `minecraft:slowness` |
| `play-sounds` | YAML list of `<sound> <ticks> <SOURCE> <volume> <pitch>`; the default volume is `3.4028235E38` |
| blocks, items, workbenches, mobs | YAML list of names in capitals, without `minecraft:` |
| levels | text: `5 XP`, `30 %player_level%` |
| `player-count-limit` | text in quotes: `'20'` |
| speeds | decimal number, also outside of -1 to 1 |
| states, `glide` | `allow`, `deny`; `FORCE` in capitals |
| `keep-…`, `hide-players`, `disable-collision` | `true`, `false` |
| chat texts | text with `§` |
| groups | `<flag>-group` beside it, as for the original's flags |

- **We read more than that:** a list also as one text with commas, a number also as text and the other way round. The add-on drops such values on loading, and the next saving deletes them **[T]**. What does not fit here either stays in the file, does not count and is named with its line. SoulGuard writes the forms of the table.
- **Empty lists** (`[]`), which `clear` leaves behind there, count as not set.
- **A command cut in two** by the add-on (section 2.2) cannot be told from two commands. The report names entries that begin with `/"`.
- **Flags switched off** in the add-on are unknown to it and stay in the file **[T]**. They come over like all others and stay switched off by the setting.
- **Names:** `permit-completely` becomes `disable-completely`. Old names of effects are translated.
- **Worlds in places** get their new names as those in `spawn` do.

**Settings.** The import also reads `config-wgefp.yml` in WorldGuard's folder:

| There | Here |
|---|---|
| `all-flags-control.<flag>: false` (or `true` for one that is off by default); two flags have another name there: `chambered-ender-pearl` and `deny-mob-spawn` **[T]** | `extra-flags.switched-off` |
| `all-flags-control.teleport-on-exit-ignore-teleports`, `.check-order` | `teleport-on-exit-ignores-teleports`, `check-order` |
| `permit-workbenches.permit-workbench-block-placement-too`, `.permit-all-includes-enderchest` | `permit-workbenches-also-placing`, `permit-all-includes-enderchest` |
| `godmode.auto-give-godmode-region-left` | `godmode-returns` |
| `allow-block-place-settings.require-membership`, `allow-block-break-settings.require-membership`, `allow-block-break-settings.waterlogged-material-check` | the settings of 2.7 |
| `all-flags-control.papi-placeholders`, `keep-inventory-settings.combat-log-restore`, `worldedit-settings.*`, `logging.*` | nothing; named if changed, with the reason (section 6) |

These are the names in the file of version 4.4.7 **[T]**. The public pages also name the sections without `-settings` (`allow-block-place`, `keep-inventory`); both are read. `messages-wgefp.yml` is not taken over: its texts are the add-on's unless changed, and nobody could tell. The report says so if the file exists. What belongs to a flag that is not built yet is named as lost if somebody has changed it.

**Permissions:** `worldguardextraflagsplus.worldedit.bypass` becomes `soulguard.worldedit.bypass`. The other two have no counterpart.

**Placeholder:** `%wgefp_players_in_region_<id>%` becomes `%soulguard_players_in_region_<id>%`.

## 6. What does not come along

Every flag makes sense on Soulshale. These parts of the add-on do not:

| Part | Reason |
|---|---|
| Hooks into PacketEvents and ProtocolLib | Soulshale tells plugins about these actions itself. |
| EssentialsX: ending its god mode and flight | It is a Java plugin with a state of its own that native plugins do not see. `fly deny` takes the flight itself, whoever gave it, and `godmode deny` SoulGuard's own `/god`. |
| TAB, and the juggling with teams for `disable-collision` | It changes teams that belong to other plugins; the add-on's own page lists the conflicts. Soulshale has a real switch (X2). |
| DeluxeCombat: giving items back after quitting in a fight | The same; a matter of that plugin. |
| Special cases for Folia; `join-location` missing there | Soulshale has one way for all. |
| `/wgefp reload`, `worldguardextraflagsplus.reload` | `/soulguard reload` does it. |
| `worldedit.silent-deny` | The message comes from the editing tool. |
| `papi-placeholders` | The placeholder costs nothing until somebody asks. |
| `logging.verbose-startup-logs`, update checker, statistics | SoulGuard's log is quiet; it asks no server on the internet. |
| Repairing or moving away settings that are too large or damaged | A faulty file is named with its line, and the old settings stay in force. |

## 7. What Soulshale lacks

| | Today | Needed for | Until then |
|---|---|---|---|
| **X1 Jab of a spear** | Up to beta.39 the jab reached the game without any event that could be refused. | `disable-completely` | Solved since beta.40 with `PIERCING_ATTACK` for the whole jab and `PLAYER_ATTACK_ENTITY` for each target; `scripts/trial_extra.py` tries it. |
| **X2 Players who do not push each other** | `COLLIDABLE` stops only the server's part. Players push each other on their own clients, which go by the collision rule of teams. | `disable-collision` | Solved with `PUSHED_ON_CLIENT` (`soulshale.entities` 1.39), after beta.41; `scripts/trial_pushing.py` tries it. Neither property has a say of its own for each plugin, as hiding has. |
| **X3 Hiding per plugin** | Up to beta.39 one switch per pair of players that all plugins shared: whoever showed a player again also showed one an admin plugin hides. | `hide-players` | Solved since beta.40 with `soulshale.players` 1.30; `scripts/trial_hiding.py` tries it. A server without it does not start this version. |
| **X4 Reading the effects of a player** | Up to beta.39 only from the NBT of the whole player, 3 to 7 µs on entering. | `give-effects`, `blocked-effects` | Solved since beta.40 with `effects` (`soulshale.entities` 1.34). |
| **X5 Adding to a chat line** | Up to beta.41 a plugin replaced the whole line or nothing, and the text of a later handler that of an earlier one. | `chat-prefix`, `chat-suffix` | Solved with `add_before` and `add_after` (`soulshale.events` 1.105), after beta.41; `scripts/trial_dying.py` tries it. |
| **X7 Quitting while dead** | Up to beta.38 the file of a player kept what an earlier death chose, and it counted for whoever quit while they were dead and came back. | `keep-inventory`, `keep-exp` | Fixed in beta.39; `scripts/trial_dying.py` tries it. |
| **X8 Hiding whom another plugin hides from everybody** | Up to beta.39 the server forgot what all plugins had said about a player when one of them changed `VISIBLE_BY_DEFAULT`, and ending our own say could only show the player. | `hide-players` | Solved since beta.40 with `clear_entity_hidden` (`soulshale.players` 1.33); `scripts/trial_hiding.py` tries it. |

None of them blocks a package.

## 8. What was observed

E1 to E13 on 2026-12-24 with the published build 4.4.7 on Paper 26.3, WorldGuard 7.0.22 and players without EssentialsX, PlaceholderAPI, PacketEvents or ProtocolLib; bypass was the permission `worldguard.region.bypass.<world>`, checked against `entry deny`. E14 on Soulshale beta.38.

| # | Question | Seen |
|---|---|---|
| E1 | In which form does `regions.yml` hold each kind of value? | The table in section 5. Four values the add-on's pages show are refused when typed: a place with a world, `strength:1:false`, a sound without an interval, a level without `XP`. |
| E2 | Which flags does somebody with bypass not pass? | `keep-inventory`, `keep-exp`, `play-sounds`, chat prefix and suffix, `join-location`, `respawn-location`, `chambered-enderpearl`, `godmode deny`. All others that were tried they pass. |
| E3 | Commands and overlapping regions; joining, quitting, respawning; the clock of `console-command-repeat` | As assumed, except that joining runs nothing. The clock goes on while the player is outside or offline and is lost with a restart. |
| E4 | Which values does `play-sounds` take? | `<sound> <interval in ticks> [source] [volume] [pitch]`; -1 once, 0 in every tick. |
| E5 | Where do prefix and suffix stand? | Before the whole line and behind the whole line, not behind the name. A `%` in one of them makes the add-on fail, and the line comes without both. |
| E6 | `teleport-on-entry` on joining, riding, into other regions; both flags at once | Joining: nothing. Riders get off. A region at the target sends the player on; two that lead into each other hang the server (seen twice). `entry deny` at the target: the player stays. Both at once: `teleport-on-entry`. |
| E7 | `keep-inventory`, `keep-exp` | Independent of each other. `false` with the game rule on destroys items and experience. |
| E8 | Lists of blocks | An allowed list forbids nothing else, helps strangers and also counts against `block-place`, `block-break` and `build` deny. In both lists: allowed. Pistons do not care. Waterlogged with `both`: either name is enough. |
| E9 | Effects | The time of earlier ones runs on. Milk does not end a given effect, but the earlier one under it. |
| E10 | `fly deny` in creative mode, losing flight high up | Flight ends, also for spectators, and comes back on leaving. Falling 20 blocks cost 17 of 20 health. |
| E11 | `nether-portals deny` and a portal that stands already | It still takes players and beings through. Only lighting one is refused. |
| E12 | Who counts for `player-count-limit`? | All: members, spectators, players with bypass. Held up are all but those with bypass; a group is ignored. |
| E13 | `respawn-location` together with `spawn` | `spawn` wins for whom it holds, by default members. |
| E14 | `glide force` on Soulshale | Setting `GLIDING` in the air and refusing `ENTITY_TOGGLE` keeps a player without elytra gliding: the state held for 6 seconds in the air, the client was told that it glides, and nobody was thrown out, while the same way through the air without it ended after 4 seconds with a kick for flying. The refused event comes once per tick. A player who stands on the ground does not glide. Not seen, because the player was a script: how it looks and steers on a real client. |

**Not tried:** what comes through a portal from the nether into a region with `nether-portals deny`; `waterlogged-check` with `host` and `liquid`; the flags of L8h and L8j. So for `hide-players` it is assumed that bypass counts and that no viewer is an exception.

## 9. Work packages

Each can be built, tested and landed on its own and brings its flags, texts, reference, tests and lines in the import with it. A flag that is not built yet stays an unknown flag and is kept.

**A new flag** is one entry in `flag/extra.rs`, where its name is taken out of the list `LATER`, and its rule: for something that is asked a line in `rule/mod.rs`, for something that holds inside a line in `rule/movement.rs`. `chunk-unload` is about neither; its rule is `kept.rs`. The setting `switched-off`, the word `clear`, the notice about flags that begin to work, the import of `all-flags-control` and the reference follow from the entry. A setting of the add-on that gets its place here moves from the list `OTHERS` in `import/extra.rs` into the code below it. `scripts/trial_extra.py` tries each flag on a server, `scripts/trial_dying.py` those for dying and chat, `scripts/trial_chunks.py` this one, `scripts/trial_hiding.py` `hide-players`. "Shared" names what goes to SoulKit.

| Package | Flags | Goal | Needs |
|---|---|---|---|
| **L8t** Watch the add-on | | Done: section 8. | nothing |
| **L8a** Frame and switches (done) | `villager-trade`, `enderchest-access`, `frostwalker`, `nether-portals`, `item-durability`, `lightning-damage`, `godmode` (7) | The section `extra-flags` with `switched-off`; `clear`; the import of `config-wgefp.yml`; the notice about flags that begin to work. Seven flags that only join questions which exist. *Shared: actions of their own for ender chests and, for `nether-portals-also-using`, for going through a portal.* | first release |
| **L8b** Commands, teleports, sounds (done) | `command-on-…` (2), `console-command-…` (4), `teleport-on-…` (2), `join-location`, `respawn-location`, `play-sounds` (11) | What is entered and left per region; lists of lines with quotes; places in other worlds; chains of teleports that end; commands repeat in the task that exists, sounds in ticks | L8a |
| **L8c** Effects on players (done) | `fly`, `walk-speed`, `fly-speed`, `glide`, `give-effects`, `blocked-effects` (6) | Applied and taken back, safe against crashes. *Shared: flight, speeds and effects in `effect` and its notes on disk; SoulPlots uses the same for flight.* | L8a |
| **L8d** Dying and chat (done) | `keep-inventory`, `keep-exp`, `chat-prefix`, `chat-suffix` (4) | Items are tested for loss and doubling on a server: dying with each combination, with the game rule on and off, quitting while dead | L8a, a Soulshale with events 1.50 |
| **L8e** Who may enter (done) | `entry-min-level`, `entry-max-level`, `entry-permission`, `entry-deny-permission`, `player-count-limit` (5) | Level and permission asked with `entry`, at every step; the number of players on coming in; the placeholder for that number | L8a |
| **L8f** Blocks and mobs by list (done) | `allow-block-…` (2), `deny-block-…` (2), `deny-mobspawn` (5) | Lists as bits; a list as part of a rule, as `deny-spawn` is today; buckets | L8a; after L2 |
| **L8g** Items (done) | `deny-item-drops`, `deny-item-pickup`, `disable-completely`, `disable-throw`, `permit-workbenches`, `inventory-craft`, `chambered-enderpearl` (7) | The item as part of the question, from the blacklist; all ways to use one | L1b, L8f for the lists |
| **L8h** Chunks that stay loaded (done) | `chunk-unload` (1) | Tickets that follow each change of regions and worlds, with the limit | L8a |
| **L8i** Editing tools (done) | `worldedit` (1) | One more condition where SoulGuard answers `may_area` | L8a, a Soulshale with services 1.2 |
| **L8j** Seeing and pushing | `hide-players`, `disable-collision` (2); the jab of a spear (all done) | Hidden from the first moment on, and never shown against the will of another plugin | L8a, L8g; X2 for `disable-collision` |

```mermaid
flowchart LR
    T["L8t Watch"] --> A["L8a Frame, switches"]
    A --> B["L8b Commands, teleports"]
    A --> C["L8c Effects"]
    A --> D["L8d Dying, chat"]
    A --> E["L8e Entering"]
    A --> F["L8f Blocks, mobs"]
    A --> H["L8h Chunks"]
    A --> I["L8i Editing tools"]
    L2["L2 Build permissions"] --> F
    L1["L1b Blacklist"] --> G["L8g Items"]
    F --> G
    G --> J["L8j Seeing, pushing"]
    S["Soulshale: X2"] --> J
    M["may_area"] --> I
```

**Order:** L8a, then L8b, L8c and L8d, which hold what servers ask for most, then L8e, L8f and L8g, then the rest.

**Without collisions**

- **L1 and L2** work on the same shared handlers for blocks, items and clicks as L8f and L8g. L1 brings the item into the question, L2 one more step after the regions' answer; so both come first. What L8a changes there is one action more in the shared list and can land at any time.
- **Order of the answers** stays: regions with all their flags, then blacklist, then build permissions. A block that `allow-block-place` permits can still be refused by the other two.
- **L8b and L8c** both extend what happens on a step; L8b owns what is told and run (`crossed`), L8c what holds (`wants`). **L8e** owns the question before the step.

## 10. Differences from the add-on

| Difference | Reason |
|---|---|
| Settings in TOML, in a section of `config.toml`, with one list `switched-off` | The same rule as for WorldGuard's settings (specification, section 20). |
| A player's name that contains special characters is replaced by the UUID in commands | A name like `@a` would make the console act on everybody. |
| `chunk-unload` keeps at most 1,024 chunks per world unless told otherwise, and does not work on `__global__` | One large region would fill the memory of the server. |
| `worldedit allow` gives no right to edit | SoulGuard asks for building rights at each edit; the original leaves edits free, so there `allow` lifts nothing either. |
| The earlier speed, flight and effects are kept on disk | A crash would leave players flying or with an effect for good. |
| Sounds need their interval, and a name that can be no sound is refused | In the add-on such a name breaks its handling of the player until they join again. |
| A circle of `teleport-on-entry` ends after each region was used once | In the add-on it hangs the server. |
| Changed speeds and flight count at once for players inside | As `game-mode` does; the add-on waits until they enter again. |
| `fly deny` leaves spectators their flight | They would fall into the void. |
| `keep-inventory false`, `keep-exp false` with the game rule on: things drop | The add-on destroys them: data loss. |
| `godmode allow` protects | The add-on's page says so; without EssentialsX its flag does nothing. |
| Effects taken or given survive quitting correctly | The add-on loses the taken one and leaves the given one. |
| A group at `player-count-limit` counts | It does at every other flag. A region that has one there lets members in after the import. |
| Flags that run commands need a permission of their own, also from whoever may set all others | Otherwise whoever may set flags in a region of theirs could do what the console can. |
| JSON with commas inside a command stays whole; a `%` in a chat text does no harm | The add-on breaks both. |
| Forms the add-on's pages show but the add-on refuses are read: places with a world, `effect:strength:particles`, a level without `XP`; `clear` for all these flags | What its users expect. |
| Values in `regions.yml` in an unexpected form are read or kept | The add-on deletes them. |
| Placeholders in chat texts, `WATER_BUCKET` in lists of blocks, `nether-portals-also-using` | Additions. |
| Commands repeat with the server's one clock per second | Speed; the times are whole seconds anyway. |
| What `deny-item-drops` refuses falls if the player has no room for it | Soulshale and Paper delete it otherwise: data loss. |
| Prefix and suffix also stand around the line of a chat plugin, and the prefix does not colour it | Otherwise one of both would be missing; the colours of that line are the other plugin's. |
| Integrations with other Java plugins are missing | Section 6. |
| Tags in lists of blocks and items | Addition. |
| `TORCH` in a list also means the torch at a wall, and so with every block that has a form for walls | Whoever forbids torches means both; the item has only the one name. |
| A list with an unknown name is refused when it is typed | A slip would leave the region open without a word. |

## 11. Licence and sources

- **WorldGuard ExtraFlags Plus** is under the **MIT** licence, by its pages on Modrinth and Hangar. **WorldGuard Extra Flags**, which it continues: **MIT** as well, by the licence entry of its project page on GitHub.
- **What follows** is stricter than these licences ask: as with WorldGuard, no code, texts, messages or default files are taken over and the source is not opened. Names of flags, settings and values and the form of the data are used as facts.
- The names of both add-ons appear only where it is needed to say what is imported.

Read on 2026-12-24:

| Page | For |
|---|---|
| `tinsware.github.io/wiki/docs/games/minecraft/plugins/worldguard-extraflags-plus/`: overview, `flags-reference`, `flag-usage`, `configuration`, `deny-mobspawn` (state 4.4.5) | flags, values, settings, categories |
| `modrinth.com/plugin/worldguard-extraflags-plus`: description and release notes 4.3.3 to 4.4.7 | defaults, behaviour on joining, repeating and leaving, licence |
| `hangar.papermc.io/tins/WorldGuardExtraFlagsPlus` | licence |
| `spigotmc.org/resources/worldguard-extra-flags.4823/` | the 26 older flags, bypass, commas in commands, scale of the speeds |

Where these pages contradict each other, the newest release note counts: `permit-workbenches` with `CRAFT` stops only the crafting table, not the inventory (4.3.8), and messages pause for 2 seconds, not 3 (4.4.3).
