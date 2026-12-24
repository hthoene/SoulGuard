# SoulGuard: the popular extra flags

This document says what SoulGuard does with the 49 flags many servers know from an add-on for WorldGuard, what Soulshale has for them, and in which packages they are built. It belongs to the [behaviour specification](specification.md) ("the specification") and the [architecture plan](architecture.md) ("the plan", package L8). Nothing of it is built yet.

"The add-on" is WorldGuard ExtraFlags Plus 4.4.7 of 2026-12-18; it continues WorldGuard Extra Flags, whose 26 flags it all has. Names, values, defaults and behaviour follow it; every description and text here is our own. Only its public pages were read (section 11), never its source, and it was not tried. State of Soulshale: `dev` at `a55b4b5b1`, read only. Soulshale beta.38 is older; where that matters, the text says so.

**Marks:** **[A]** is an assumption: the public pages are silent or unclear. Section 8 lists those that matter; package L8t settles them by watching the add-on. **Waits** means that Soulshale lacks something (section 7). All costs are estimates **[A]** that follow from measurements in section 9 of the plan.

## Contents

1. Rules for all of them
2. The flags
3. What Soulshale has, and what each flag costs
4. Settings
5. Bringing the add-on's data over
6. What does not come along
7. What Soulshale lacks
8. Open points
9. Work packages
10. Differences from the add-on
11. Licence and sources

---

## 1. Rules for all of them

- **They are flags like any other:** `/rg flag`, region groups (`-g`), parents, priorities, `__global__`, permissions of single flags and the placeholder `%soulguard_flag_<flag>%` work as in the specification. The value at a place is found as in its section 4.6. The group is `all` unless told otherwise.
- **Default:** none of them does anything as long as no region sets it. Where the table names `allow` as the default, that is what the game or the other flags do anyway.
- **Whom:** players. Exceptions stand at the flag.
- **Bypass.** The add-on says that whoever has the bypass passes *most* of the flags until `/rg bypass`, without naming the others. We decide **[A]**:
  - Whatever refuses, takes away, changes or moves a player does not hold with bypass. In the tables: **B**.
  - Whatever only adds something harmless holds for everybody: chat prefix and suffix, sounds, keeping items and experience. In the tables: **–**.
- **Beside another flag that asks the same question** both are asked, and one deny refuses. So nobody has to know which of the two a region uses. Each such pair is named at the flag.
- **Refusals** use the message, the pause between two messages and the `deny-message` of the specification's section 2.6. The add-on waits 2 seconds, SoulGuard half a second; `refusals.repeat-after-ms` changes that.
- **Inside when it changes:** when a flag that holds for a player inside is set, changed or removed, it counts at once, also for those who stand still, as `game-mode` does.
- **Lists** are separated by commas and replaced as a whole. The word `clear` instead of a value removes the flag, but only for the flags of this document, because the add-on's users type it. It is no value for any of them.
- **Names in lists** are the game's, in any case and with or without `minecraft:`: `STONE`, `stone`, `minecraft:stone`. Lists of blocks and items also take tags (`#minecraft:logs`), which the add-on does not document.

## 2. The flags

### 2.1 Teleporting

A place is `here`, `x,y,z`, `x,y,z,yaw,pitch` or, as the add-on writes it, `world,x,y,z,yaw,pitch`. With a world in front it may lie in another world. `location-flags-only-inside-regions` does not count for these four, because they usually lead elsewhere **[A]**.

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `teleport-on-entry` | place | B | Whoever enters the region is teleported there. |
| `teleport-on-exit` | place | B | Whoever leaves on their own feet, riding or pushed is teleported there. Teleports and respawning do not count, unless `extra-flags.teleport-on-exit-ignores-teleports = false`. |
| `join-location` | place | B | Whoever joins the server inside the region appears there instead. |
| `respawn-location` | place | B | Whoever dies in the region respawns there. |

- **Entering** is what section 8.1 of the specification calls it, by any means, joining excluded **[A]**. Walking around inside does nothing.
- **When:** after the step, in the next tick. Farewell, greeting and commands of this step come first.
- **No circles:** a teleport that one of these flags caused triggers neither `teleport-on-entry` nor `teleport-on-exit` again. If one step triggers both, `teleport-on-entry` wins **[A]**.
- **Riders** get off first **[A]**. The mount stays.
- **`entry` at the target** is asked as for every teleport. If it refuses, the player stays where they are, and is told.
- **A world that does not exist (any more):** nothing happens; the console names region and flag once.
- **`respawn-location` and `spawn`:** if both have a value for the player, `respawn-location` counts **[A]**. Both rank above bed and anchor.

### 2.2 Commands

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `command-on-entry`, `command-on-exit` | list of commands | B | The player runs them, with their own permissions. |
| `console-command-on-entry`, `console-command-on-exit` | list of commands | B | The console runs them. |
| `console-command-repeat` | list of `<seconds> <command>`, 1 to 60 | B | The console runs the command every so many seconds while the player is inside. **Switched off by default** (section 4). |
| `console-command-timer` | the same, 1 to 300 | B | The same, but the time starts afresh whenever the player comes in. **Switched off by default.** |

- **Writing them:** with or without `/`. Several are separated by commas; one that contains a comma stands in double quotes. A quotation mark between `{` and `}` or `[` and `]` does not end it, so a command with JSON inside needs no further signs, as the add-on's example with `title` shows. Upper and lower case stay.
- **Placeholders:** `%player%`, `%username%`, `{player}`, `{username}` are the name, `%uuid%`, `{uuid}` the UUID. No others, because a command of the console must not contain text players can choose.
- **A name with characters other than letters, digits, `_`, `.` and `-`** is replaced by the UUID. Without online mode somebody could otherwise call themselves `@a`.
- **What counts as entering:** these flags count per region, not per place. When a player comes into one or more regions, the lists of all of them run, highest priority first, then by id; on leaving likewise. A list that held already at the old place, or still holds at the new one, does not run again. So whoever walks from a shop back into the town around it does not trigger the town's commands again **[A]**.
- **Joining** inside runs the commands for entering. **Leaving the server** runs none **[A]**. Teleporting and respawning count as entering and leaving.
- **Commands run as given:** the flags `blocked-cmds` and `allowed-cmds` do not hold for them, and a mistake in one does not stop the next.
- **`console-command-repeat`:** the first run comes after the full time. The time goes on while the player is outside, so coming back quickly earns nothing sooner; a run that became due outside comes on returning. It is kept until the server stops **[A]**, and at most for 10,000 pairs of player and command.
- **`console-command-timer`:** nothing is kept; leaving, dying or quitting starts again from zero.
- Teleport commands in these flags work here, but `teleport-on-…` is better: it cannot go round in circles.

### 2.3 Moving

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `walk-speed` | decimal, -1 to 1 | B | Walking speed inside. The game's own is **0.2**. |
| `fly-speed` | decimal, -1 to 1 | B | Flying speed inside. The game's own is **0.1**. |
| `fly` | state | B | allow: players may fly inside. deny: they may not, also in creative mode. |
| `glide` | `allow`, `deny`, `force` | B | deny: elytra do not work; whoever comes in gliding stops. force: whoever is in the air glides, without elytra too. allow: the game's rules, to lift a deny of a region below. |
| `frostwalker` | state | B | deny: the enchantment makes no ice. Beside it `frosted-ice-form` is asked. |

- **On leaving** the earlier speed and the earlier right to fly come back, also on quitting, when the flag goes and when SoulGuard is switched off. They are written to disk first, like the earlier game mode (plan, section 5.3), because the server saves speed and flight with the player: a crash would otherwise let somebody fly for good.
- **Values outside -1 to 1** are refused when typed. The scale is the one of the add-on, twice the number the game stores.
- **`fly deny`** takes flight granted by a command or another plugin as well; it comes back on leaving. Whoever loses flight in the air falls and is hurt as usual **[A]**.
- **Together with `game-mode`:** first the mode, then flight. If the mode changes inside or the player changes worlds, flight and speeds are set again.

### 2.4 Protection and survival

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `godmode` | state | – | allow: as `invincible allow`. deny: switches `/god` off on entering; it stays off after leaving, unless `extra-flags.godmode-returns = true`. |
| `keep-inventory` | true/false | – | true: whoever dies here keeps all items. false: loses them, whatever the game rule says **[A]**. |
| `keep-exp` | true/false | – | The same for experience, independently of `keep-inventory`. |
| `item-durability` | state | B | deny: tools, weapons and armour do not wear out. |
| `lightning-damage` | state | – | deny: lightning strikes, but does not hurt players. The fire it lights and the damage of that are not part of it. |

- `godmode` and `invincible`: a deny in either one counts first, then an allow in either one. `soulguard.god.override-regions` holds against both.
- **Keeping one without the other:** with `keep-inventory true` alone no item drops, but experience does, as in the game. With `keep-exp true` alone it is the other way round. An item with the curse of vanishing stays, too, as with the game rule.
- `lightning-damage` stands beside `lightning`, which stops the bolt itself, and the setting `player-damage.disable-lightning-damage`, which holds for a world.

### 2.5 Chat, effects, sounds

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `chat-prefix`, `chat-suffix` | text | – | Stands before the whole line, or behind the player's name **[A]**, of messages somebody sends from inside. |
| `give-effects` | list of `<effect>[:<strength>[:<particles>]]` | B | The effects hold while the player is inside. Strength 0 is level I and the default, particles are `true` by default. |
| `blocked-effects` | list of effects | B | These effects do not work inside. |
| `play-sounds` | list of `<sound> [volume] [pitch] [every seconds]` **[A]** | – | Played to the player on entering, or again and again. Stops on leaving. |

- **Chat texts** take colours and placeholders like every text of a flag, also those of other plugins. They hold where the chat line is the server's own. A chat plugin that writes its own line wins; it gets both texts from the placeholders `%soulguard_flag_chat-prefix%` and `%soulguard_flag_chat-suffix%`.
- **`give-effects`:** milk, a totem and commands do not take the effect away inside. On leaving it ends, and an effect of the same kind the player had before comes back with the time it has left. That time runs on inside **[A]**.
- **`blocked-effects`:** an effect the player brings along is taken away and comes back on leaving, with the time left. New ones do not take hold, wherever they come from. An effect that is both given and blocked is blocked.
- **Names of effects:** the game's and the old ones: `slow`, `fast_digging` (haste), `slow_digging` (mining fatigue), `increase_damage` (strength), `heal`, `harm`, `jump`, `confusion` (nausea), `damage_resistance`. Spaces count as `_`.
- **After a crash** no given effect stays and no taken one is lost; it is written down as in 2.3.
- **Sounds** are all that `/playsound` knows, also those of resource packs. Volume and pitch are 1 by default. An interval is 1 second or more.

### 2.6 The world

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `worldedit` | state | B | deny: SoulEdit and other editing tools change nothing here, for members either. allow: as not set, to lift a deny of a region below. |
| `nether-portals` | state | B | deny: no nether portal comes into being here, and those that stand here take nobody through, players and beings **[A]**. Beside it `build` and `regions.nether-portal-protection` count as before. |
| `chunk-unload` | state | – | deny: the chunks of the region stay loaded and go on working as long as the server runs. |
| `villager-trade` | state | B | deny: no trading with villagers and wandering traders. Beside it `strict.trading` counts. |
| `enderchest-access` | state | B | deny: ender chests do not open. |
| `inventory-craft` | state | B | deny: the four fields for crafting in the inventory give nothing. |

- **`worldedit deny` on `__global__`** and `allow` on one region: edits only in that region. `allow` gives nobody a right they lack: SoulGuard always asks for each edit whether the player may build, which the original does not.
- **Bypass for `worldedit`** also comes with the permission `soulguard.worldedit.bypass`, by default for nobody but operators.
- **`chunk-unload`** has no player and no group. It keeps at most `extra-flags.max-kept-chunks` chunks per world. A region that would go beyond that is not kept at all, and the console and `/rg flag` say so. On `__global__` it is refused.
- `chunk-unload` keeps the chunks from the start of the server on, which costs time and memory whether somebody is there or not. `/rg flag` names their number.

### 2.7 Blocks and items

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `allow-block-place`, `allow-block-break` | list of blocks | B | These blocks may be placed or broken, even if `build`, `block-place` or `block-break` say no. |
| `deny-block-place`, `deny-block-break` | list of blocks | B | These may not, for members either. |
| `deny-item-drops`, `deny-item-pickup` | list of items | B | These cannot be dropped or picked up. Beside them `item-drop` and `item-pickup` count. |
| `disable-completely` | list of `MACE`, `FIREWORK_ROCKET`, `WIND_CHARGE`, `TOTEM_OF_UNDYING`, `TRIDENT`, `GOAT_HORN`, `SPEAR` (all) or a single one such as `IRON_SPEAR` | B | These items do nothing: no use, no hit, no throw, no boost, no saving from death. *The jab of a spear waits (section 7).* |
| `disable-throw` | list of `EGG`, `SNOWBALL`, `ENDER_PEARL`, `EXPERIENCE_BOTTLE` | B | These cannot be thrown. The item stays. |
| `permit-workbenches` | list of `ALL`, `ANVIL`, `CARTOGRAPHY`, `CRAFT`, `ENDER`, `GRINDSTONE`, `LOOM`, `SMITHING`, `STONECUTTER` | B | **Forbids** these, in spite of its name. `ALL` leaves out ender chests, unless `extra-flags.permit-all-includes-enderchest = true`. |

- **In both lists:** `allow-…` counts, or `deny-…` with `extra-flags.check-order = "deny-first"`. **In neither:** the other flags decide as always; so a list of allowed blocks forbids no others **[A]**.
- **Only for members:** with `extra-flags.allow-block-place-needs-membership` (and `…-break-…`) an allowed list helps only owners and members. Together with `block-place deny` members can then place signs and nothing else.
- **Buckets:** emptying one places `water` or `lava`, filling one breaks it. `WATER_BUCKET` and `LAVA_BUCKET` in a list mean the same. If the block stands in water or takes it up, `extra-flags.waterlogged-check` says which is asked: the block (`host`), the water (`liquid`) or `both`, the default. With `both` a list applies if it names either one **[A]**.
- **Whom:** players only. Pistons, water, mobs and explosions go by the flags they always went by **[A]**. Editing tools do not count either: their question names no block (specification, section 20).
- **`permit-workbenches`** also stops the menus when a command opens them. Which menu is meant is decided by its kind, not by the block. `extra-flags.permit-workbenches-also-placing = true` forbids placing those blocks as well.
- **`disable-completely`:** a firework in a crossbow does not shoot either **[A]**. Dispensers are not affected.
- `permit-completely`, an old name of `disable-completely`, is read and written back under the new one.

### 2.8 Mobs

`deny-mobspawn`: a list of categories and entity types that do not appear in the region. It stands beside `deny-spawn` and `mob-spawning`; one refusal is enough. It has no subject, so the groups for members and owners do nothing (specification, 4.6).

| Category | Beings |
|---|---|
| `ALL_HOSTILE` | all monsters, bosses included; also enderman, piglin, zombified piglin and hoglin, which only attack sometimes |
| `ALL_NEUTRAL` | bee, dolphin, fox, goat, iron golem, llama, panda, polar bear, snow golem, trader llama, wolf |
| `ALL_PEACEFUL` | everything else that lives, villagers, bats, allays, fish and armour stands included |
| `ALL` | all three |

`ALL_PEACEFUL` therefore also keeps players from putting up armour stands. The table is our own list beside the catalog of beings; a being the table does not know counts as peaceful, as in the add-on.

### 2.9 Who may enter

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `entry-min-level`, `entry-max-level` | `<number>`, `<number> XP` or `<number> %placeholder%` | B | Only players with at least, or at most, this level of experience enter. With a placeholder its whole number counts instead. |
| `entry-permission` | permission | B | Only who has it enters. |
| `entry-deny-permission` | permission | B | Who has it does not enter. If both are set for a player, only `entry-permission` counts. |
| `player-count-limit` | whole number | B | No more than so many players in the region. |
| `chambered-enderpearl` | state | B | deny: pearls the player has thrown before entering vanish on entering, so that they cannot pull somebody back out or in later. |

- **Asked only on coming into the region,** by any means; nobody inside is held or thrown out when level, permission or number change. That differs from `entry`, which is asked at every step.
- **Refused** as with `entry` (specification, 8.1), with a message that names what is wanted and what the player has. `entry-deny-message` replaces it. The messages come at most every 2 seconds.
- **A placeholder nobody answers,** or whose answer is no whole number, refuses, and the console says so once.
- **`player-count-limit`** counts the players online whose place lies in the region where the flag is set, whoever they are, those with bypass included **[A]**. Joining inside always works.
- **Members** are held up, too, unless a group is given: `-g nonmembers`.
- **Placeholder** `%soulguard_players_in_region_<region>%`: players in the region at this moment, over all worlds that have one of this name; 0 if there is none.

### 2.10 Seeing and pushing each other

| Flag | Value | Bypass | What it does |
|---|---|---|---|
| `hide-players` | true/false | B | Players inside are invisible to all others, also in the list of players. **Switched off by default; waits** (section 7). |
| `disable-collision` | true/false | B | Players inside do not push each other. **Waits** (section 7). |

Both can be set already; `/rg flag` and the console say that they do nothing yet.

## 3. What Soulshale has, and what each flag costs

A handler rests until a region in some world sets one of its flags. An event whose handlers all rest costs about 15 ns. Flags have numbers and take no memory as long as no region sets them: with these there are 152 of 256.

**While used** means: on a server where at least one region sets the flag, for everybody the event concerns, also outside of the region. "Answer" is the decision itself, 0.06 µs without a region at the place and about 0.3 µs with up to four.

| Flags | What serves them | In beta.38 | While used |
|---|---|---|---|
| `teleport-on-entry`, `-exit` | `PLAYERS_MOVED` as for greetings, `PLAYER_TELEPORT`; a teleport in a task | yes | per step onto another block one comparison, 0.15 to 0.5 µs, shared with greetings and effects |
| `join-location` | `PLAYER_SPAWN_LOCATION` | yes | once per join |
| `respawn-location` | `PLAYER_RESPAWN_LOCATION`, the handler `spawn` has | yes | once per death |
| `command-on-…`, `console-command-on-…` | the same step; `commands.run`, `run_console` | yes | the same comparison; the command itself only on entering |
| `console-command-repeat`, `-timer`, repeated sounds | the one task per second that heals and feeds | yes | per second and player inside; no task without one |
| `walk-speed`, `fly-speed`, `fly` | `PLAYER_WALK_SPEED`, `PLAYER_FLY_SPEED`, `PLAYER_MAY_FLY`, `PLAYER_FLYING`; again after `PLAYER_GAME_MODE_CHANGE`, `PLAYER_CHANGE_WORLD` | yes | the same comparison |
| `glide` deny | `ENTITY_TOGGLE` with `GLIDE` | yes | per start |
| `glide` force | `GLIDING`, and `ENTITY_TOGGLE` refused when the game wants to end it | yes; whether the client glides without elytra **[A]** | one event per tick for each player who glides without elytra |
| `frostwalker` | `ENTITY_BLOCK_FORM`, has a handler | yes | one more flag in an answer |
| `godmode` | the handlers of `invincible` and `/god` | yes | one more flag |
| `keep-inventory`, `keep-exp` | `PLAYER_DEATH`: `keep_inventory`, `level_fate`, `experience` | **no,** needs events 1.50 for keeping one without the other | once per death |
| `item-durability` | `ITEM_DAMAGE`, has a handler | yes | an answer per worn item |
| `lightning-damage` | `ENTITY_DAMAGE`, has a handler | yes | only for damage by lightning |
| `chat-prefix`, `-suffix` | `PLAYER_CHAT` with a renderer | yes | once per message and reader |
| `give-effects`, `blocked-effects` | `ENTITY_POTION_EFFECT`, `add_effect`, `remove_effect`; the effects somebody has: their NBT | yes | an answer per change of an effect on a player; 3 to 7 µs once on entering |
| `play-sounds` | `players.sound`, `stop_sound` | yes | on entering |
| `worldedit` | `may_area` of the protection contract, which may be stricter for tools | **no,** services 1.2 | one more flag per question; asked off the tick |
| `nether-portals` | `PORTAL_CREATE`, `ENTITY_PORTAL_ENTER` | yes | an answer per tick for each being in a portal |
| `chunk-unload` | `chunks.set_ticket` | yes | nothing per event; the loaded chunks cost what they cost |
| `villager-trade` | `PLAYER_INTERACT_ENTITY`, as `Action::Trade` | yes | one more flag |
| `enderchest-access` | `PLAYER_INTERACT`; needs an action of its own in SoulKit, today it is one with crafting tables | yes | an answer per click on one |
| `inventory-craft` | `CRAFT_PREPARE`, `CRAFT_ITEM` | yes | an answer per change in a crafting field |
| `allow-…`, `deny-block-…` | `BLOCK_BREAK`, `BLOCK_PLACE`, `PLAYER_BUCKET`, have handlers | yes | one bit looked up per list and place, some ns |
| `deny-item-drops`, `-pickup` | `PLAYER_DROP_ITEM`, `ENTITY_PICKUP_ITEM`, have handlers; need the item, as the blacklist does | yes | one bit per list |
| `disable-completely` | `PLAYER_INTERACT`, `PLAYER_INTERACT_ENTITY`, `PLAYER_ATTACK_ENTITY`, `PLAYER_LAUNCH_PROJECTILE`, `ELYTRA_BOOST`, `ENTITY_SHOOT_BOW`, `ENTITY_RESURRECT` | yes; spear's jab: section 7 | first one comparison of the item, an answer only if it fits |
| `disable-throw` | `PLAYER_LAUNCH_PROJECTILE` | yes | per throw |
| `permit-workbenches` | `INVENTORY_OPEN` with the kind of menu; ender chests as above | yes | per opened menu |
| `deny-mobspawn` | `PRE_CREATURE_SPAWN`, `ENTITY_SPAWN`, have handlers | yes | one bit per list |
| `entry-…`, `player-count-limit` | `PLAYER_MOVE`, `PLAYER_TELEPORT`, vehicles, as `entry` | yes | as `entry`; permission 0.07 µs, placeholder some µs, counting 200 players about 10 µs, each only on coming in |
| `chambered-enderpearl` | `PROJECTILE_LAUNCH`; removing the entity | yes | per pearl; at most 16 pearls kept per player |
| `hide-players` | hiding exists, but only one switch for all plugins | waits | on entering |
| `disable-collision` | `COLLIDABLE` holds only for the server's part, not for the client's | waits | on entering |

**Lists** are turned into one bit per block, item or entity type when the state of the regions is made, once for each distinct list: about 150 bytes for a list of blocks. A handler never compares names.

**WASM build:** all of it is the same code. Commands of the console need the grant `commands.console`, those of players `commands.run`; without them these flags do nothing and the console says so, as with `commands.watch` (plan, 7.4). `worldedit` needs `services.provide`, like the whole protection contract.

## 4. Settings

Section `extra-flags` in `config.toml`. All hold for the whole server, as in the add-on; none costs anything while no region uses the flag.

| Setting | Default | Effect |
|---|---|---|
| `switched-off` | `["hide-players", "console-command-repeat", "console-command-timer"]` | These flags do nothing. They can be set; the answer says that they are switched off. Takes any flag of this document. |
| `teleport-on-exit-ignores-teleports` | true | Section 2.1. |
| `check-order` | `"allow-first"` | `"deny-first"`: section 2.7. |
| `allow-block-place-needs-membership`, `allow-block-break-needs-membership` | false | Section 2.7. |
| `waterlogged-check` | `"both"` | `"host"`, `"liquid"`: section 2.7. |
| `permit-workbenches-also-placing` | false | Section 2.7. |
| `permit-all-includes-enderchest` | false | Section 2.7. |
| `godmode-returns` | false | Section 2.4. |
| `max-kept-chunks` | 1024 | Ours, section 2.6; 0 for no limit. |

Messages are in the language files like all others; an empty text means silence.

## 5. Bringing the add-on's data over

**Regions.** The add-on keeps its flags in WorldGuard's `regions.yml`, beside all others. SoulGuard already reads and keeps flags it does not know. So:

- **A server that has imported before** needs nothing: with the version that knows a flag, its value counts from the next start on. Flags that begin to do something this way are named on the console once, because commands and teleports could surprise after a year.
- **`/soulguard import`** takes them over with the regions. The report no longer lists them as unknown.
- **Forms of values.** A list is read as a YAML list and as one text with commas; a place as a map like that of `spawn`, a level as number or text **[A]**. What does not fit stays in the file, does not count and is named with its line. SoulGuard writes lists and places in the form the original uses for its own flags.
- **Names:** `permit-completely` becomes `disable-completely`. Old names of effects are translated.
- **Worlds in places** get their new names as those in `spawn` do.

**Settings.** The import also reads `config-wgefp.yml` in WorldGuard's folder:

| There | Here |
|---|---|
| `all-flags-control.<flag>: false` (or `true` for one that is off by default) | `extra-flags.switched-off` |
| `all-flags-control.teleport-on-exit-ignore-teleports`, `.check-order` | `teleport-on-exit-ignores-teleports`, `check-order` |
| `permit-workbenches.permit-workbench-block-placement-too`, `.permit-all-includes-enderchest` | `permit-workbenches-also-placing`, `permit-all-includes-enderchest` |
| `godmode.auto-give-godmode-region-left` | `godmode-returns` |
| `require-membership` of `allow-block-place` and `allow-block-break`, `waterlogged-material-check` | the settings of 2.7 |
| `all-flags-control.papi-placeholders`, `keep-inventory.combat-log-restore`, `logging.*` | nothing; named if changed, with the reason (section 6) |

The public pages name the sections of the membership settings in two ways (`allow-block-place` and `allow-block-place-settings`); both are read. `messages-wgefp.yml` is not taken over: its texts are the add-on's unless changed, and nobody could tell. The report says so if the file exists.

**Permissions:** `worldguardextraflagsplus.worldedit.bypass` becomes `soulguard.worldedit.bypass`. The other two have no counterpart.

**Placeholder:** `%wgefp_players_in_region_<id>%` becomes `%soulguard_players_in_region_<id>%`.

## 6. What does not come along

Every flag makes sense on Soulshale. These parts of the add-on do not:

| Part | Reason |
|---|---|
| Hooks into PacketEvents and ProtocolLib | Soulshale tells plugins about these actions itself. |
| EssentialsX: ending its god mode and flight | It is a Java plugin with a state of its own that native plugins do not see. `fly deny` takes the flight itself, whoever gave it, and `godmode deny` SoulGuard's own `/god`. |
| TAB, and the juggling with teams for `disable-collision` | It changes teams that belong to other plugins; the add-on's own page lists the conflicts. We wait for a real switch (section 7). |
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
| **X1 Jab of a spear** | The jab reaches the game without any event that can be refused; only the damage to each being can. The lunge of the enchantment moves the player all the same. | `disable-completely` | Hits do no harm, throwing and charging do not work; the lunge does. `/rg flag` says so. |
| **X2 Players who do not push each other** | `COLLIDABLE` stops only the server's part. Players push each other on their own clients, which go by the collision rule of teams. | `disable-collision` | The flag waits. |
| **X3 Hiding per plugin** | One switch per pair of players, or per player, that all plugins share. Whoever shows a player again also shows one an admin plugin hides. | `hide-players` | The flag waits, because it would uncover hidden admins. |
| **X4 Reading the effects of a player** | Only from the NBT of the whole player. | `give-effects`, `blocked-effects` | Works, only slower: some µs on entering. |
| **X5 Adding to a chat line** | A plugin replaces the whole line or nothing. | `chat-prefix`, `chat-suffix` | Works without a chat plugin; with one through placeholders. |

None of them blocks a package. Two things come with a newer Soulshale than beta.38: keeping items and experience apart (events 1.50), and the question for whole areas (services 1.2).

## 8. Open points

Settled by watching the add-on on the test server, as was done with the original (package L8t). None changes the structure.

| # | Question | Assumed |
|---|---|---|
| E1 | In which form does `regions.yml` hold each kind of value: commands with commas, `<seconds> <command>`, places, levels, effects, sounds? | section 5 |
| E2 | Which flags does somebody with bypass not pass? | section 1 |
| E3 | Commands: walking from an inner region back to the outer one, two overlapping ones, joining, quitting, respawning; does `console-command-repeat` survive a restart? | section 2.2 |
| E4 | Which values does `play-sounds` take? How is something repeated? | section 2.5 |
| E5 | Where exactly do prefix and suffix stand? | before the line, behind the name |
| E6 | `teleport-on-entry` on joining, while riding, and into a region with `teleport-on-entry` or `entry deny`; both flags on one step | section 2.1 |
| E7 | `keep-inventory true` without `keep-exp`, and each `false` with the game rule on | section 2.4 |
| E8 | `allow-block-place` with a list, a member and a block not in it; a piston and a listed block; a waterlogged block with `both` | section 2.7 |
| E9 | `blocked-effects` and `give-effects`: does the time of earlier effects run on inside? What about milk? | it runs on; milk does nothing |
| E10 | `fly deny` in creative mode; losing flight high up | flight ends; the fall hurts |
| E11 | `nether-portals deny`: does an existing portal still work, for players and for beings? | for nobody |
| E12 | `player-count-limit`: do members and players with bypass count? | all count |
| E13 | `respawn-location` together with `spawn` | `respawn-location` wins |
| E14 | `glide force` on Soulshale: does the client glide without elytra, and is it not taken for floating? | yes; tried on Soulshale, not on the add-on |

## 9. Work packages

Each can be built, tested and landed on its own and brings its flags, texts, reference, tests and lines in the import with it. A flag that is not built yet stays an unknown flag and is kept. "Shared" names what goes to SoulKit.

| Package | Flags | Goal | Needs |
|---|---|---|---|
| **L8t** Watch the add-on | | Section 8 answered with scripted players; the results go into this document. No code. | nothing |
| **L8a** Frame and switches | `villager-trade`, `enderchest-access`, `frostwalker`, `nether-portals`, `item-durability`, `lightning-damage`, `godmode` (7) | The section `extra-flags` with `switched-off`; `clear`; the import of `config-wgefp.yml`; the notice about flags that begin to work. Seven flags that only join questions which exist. *Shared: actions of their own for ender chests and for going through a portal.* | first release; E2, E11 |
| **L8b** Commands, teleports, sounds | `command-on-…` (2), `console-command-…` (4), `teleport-on-…` (2), `join-location`, `respawn-location`, `play-sounds` (11) | What is entered and left per region; lists of lines with quotes; places in other worlds; what repeats runs in the task that exists | L8a, E1, E3, E4, E6, E13 |
| **L8c** Effects on players | `fly`, `walk-speed`, `fly-speed`, `glide`, `give-effects`, `blocked-effects` (6) | Applied and taken back, safe against crashes. *Shared: flight, speeds and effects in `effect` and its notes on disk; SoulPlots needs flight, too, and whoever comes first builds it.* | L8a, E1, E9, E10, E14 |
| **L8d** Dying and chat | `keep-inventory`, `keep-exp`, `chat-prefix`, `chat-suffix` (4) | Items are tested for loss and doubling on a server: dying with each combination, with the game rule on and off, quitting while dead | L8a, a Soulshale with events 1.50, E5, E7 |
| **L8e** Who may enter | `entry-min-level`, `entry-max-level`, `entry-permission`, `entry-deny-permission`, `player-count-limit` (5) | Asked on coming in, beside `entry`; the placeholder for the number of players | L8a, E1, E12 |
| **L8f** Blocks and mobs by list | `allow-block-…` (2), `deny-block-…` (2), `deny-mobspawn` (5) | Lists as bits; a list as part of a rule, as `deny-spawn` is today; buckets | L8a, E8; after L2 |
| **L8g** Items | `deny-item-drops`, `deny-item-pickup`, `disable-completely`, `disable-throw`, `permit-workbenches`, `inventory-craft`, `chambered-enderpearl` (7) | The item as part of the question, from the blacklist; all ways to use one | L1b, L8f for the lists |
| **L8h** Chunks that stay loaded | `chunk-unload` (1) | Tickets that follow each change of regions and worlds, with the limit | L8a |
| **L8i** Editing tools | `worldedit` (1) | One more condition where SoulGuard answers `may_area` | L8a; `may_area` connected, as L3 |
| **L8j** Seeing and pushing | `hide-players`, `disable-collision` (2), the jab of a spear | | L8a, L8g; X1, X2, X3 |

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
    S["Soulshale: X1, X2, X3"] --> J
    M["may_area"] --> I
```

**Order:** L8t and L8a, then L8b, L8c and L8d, which hold what servers ask for most, then L8e, L8f and L8g, then the rest.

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
| Commands repeat with the server's one clock per second | Speed; the times are whole seconds anyway. |
| A chat plugin's own line wins over prefix and suffix | Soulshale lets one plugin write the line; ours must not destroy another one's (X5). |
| Integrations with other Java plugins are missing | Section 6. |
| Tags in lists of blocks and items | Addition. |
| `disable-collision`, `hide-players`, the lunge of spears | Wait for Soulshale (section 7). |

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
