# Changelog

Versions follow [SemVer](https://semver.org); below 1.0 a breaking change raises the middle number.

## 0.7.0 (2027-01-01)

- **The pages in SoulPanel are no longer a draft:** SoulGuard and SoulPanel now talk over version 1.0 of their interface, to which later versions only add. Each can be updated on its own, and SoulPanel 0.1 still shows the pages.

## 0.6.0 (2026-12-31)

- **Needs Soulshale 0.1.0-beta.42 or newer.** On beta.41 this version does not start. The WASM build needs WebAssembly layer 0.1.7 or newer.
- **New extra flag `disable-collision`:** players in a region with `true` do not push each other, and no mob pushes them. Somebody outside still moves away from whoever stands inside at the border. Teams stay as they are, and whom another plugin keeps from being pushed stays so, too. Where the flag was set already, it begins to work with this version.
- **`chat-prefix` and `chat-suffix` also stand beside a chat plugin:** they go around its line, together with what other plugins add there. **If your chat plugin puts them into its line with `%soulguard_flag_chat-prefix%` or `%soulguard_flag_chat-suffix%`, they are there twice now:** take the placeholders out, or set the new `extra-flags.chat-texts-around-lines` to false.
- **Large explosions take less time** where regions are asked about them.

## 0.5.0 (2026-12-28)

- **Pages in SoulPanel** say for each setting and flag that needs a grant in the WASM build which one that is. The pages themselves need none.
- **Needs Soulshale 0.1.0-beta.41 or newer.** On beta.40 this version does not start. The WASM build needs WebAssembly layer 0.1.6 or newer.
- **`/soulguard import` works in the WASM build with the grant `files.read.WorldGuard`,** without copying the old folder.
- **The WASM build says at the start that other plugins get no answer** if the grant `services.provide` is missing, and names no grant it has. `/wasm info soulguard` lists all.
- The WASM build writes the log of a blacklist by the server's clock, not in UTC.
- `strict.jukeboxes` keeps a jukebox outside from swapping discs with a chest inside. It could be set before, but did nothing.
- **RCON clients read the answers of all commands,** also of those that work in the background such as `/rg save`, `/rg load` and `/soulguard reload`, and what `/stopfire`, `/allowfire` and `/stoplag` tell everybody.
- The pages in the browser can be translated like all other texts: titles, explanations, refusals and questions. They answer in the first language of the browser if there is a file for it in `lang/`. The configuration file stays English.

## 0.4.0 (2026-12-27)

- **Needs Soulshale 0.1.0-beta.40 or newer.** On beta.39 this version does not start. The WASM build needs WebAssembly layer 0.1.5 or newer, too.
- **Your own languages:** put `<language>.json` into `plugins/soulguard/lang/`, and players whose game is set to it read SoulGuard in it, with numbers and plurals as usual there. SoulGuard itself comes in English. [How to add a language](https://github.com/hthoene/SoulKit/blob/main/docs/translating.md)
- The new setting `messages.default-language` says what players read whose own language has no texts, such as `de` for `lang/de.json`.
- **`%what%` in your own `deny-message`** is in the language of the player who reads it. Your text stays as it is. If you have changed one of the words for it, `soulguard.refused.what.…`, change the one that ends in `.alone` as well. [More](docs/for-operators.md#settings-and-files)
- **`entry` and `exit` hold for riders** of horses, camels, pigs, striders, nautiluses and happy ghasts as well, and for everybody in a boat, not only for whoever steers it. Greetings, healing, game mode and the like begin while riding. Who may not go on gets off, but not over more than three blocks of air: there the mount just stops.
- The push of explosions, wind charges and maces no longer moves players and animals whoever caused it may not hurt.
- **Spears** no longer push anybody or throw them off their mount where the player may not hurt them, and `disable-completely` refuses the jab of a spear as well, with the leap of its enchantment.
- **New extra flag `hide-players`:** nobody else sees whoever is inside, not even in the list of players. It is switched off by default: take it out of `extra-flags.switched-off` first. Whoever another plugin hides, such as an admin who has vanished, stays hidden on leaving the region.
- **Flags about explosions do what they do in WorldGuard:** where one is deny at the centre of an explosion, no block breaks, but it still hurts and pushes those who stand where nothing forbids it. `tnt` and `wind-charge-burst` are about blocks alone, and players in creative mode are pushed whatever these flags say, except `breeze-charge-explosion`. The new setting `strict.explosions` brings back what SoulGuard did before.
- **Other plugins get exact answers** if they name the block or the kind of being when they ask whether a player may use or hurt something: `chest-access` holds for chests apart from `use` for doors, `ride` for mounts, and monsters are no animals. [For developers](docs/for-developers.md#asking-whether-something-may-be) shows how.
- The WASM build has the flags of other plugins right after `/wasm reload soulguard`; `/soulguard reload` is not needed any more.
- **Wind at doors, levers and buttons does what it does in WorldGuard:** `wind-charge-burst` allow lets the wind of strangers move them, deny keeps them shut also where the charge bursts beside the region. Breezes move them unless `breeze-charge-explosion`, `use` or `interact` is deny, and the gust of a mace unless `other-explosion` or `block-break` is. With `strict.explosions` breezes and maces need the right to use them, as before. `use` and `interact` say nothing about candles that wind blows out.
- TNT belongs to who lit it, also through other TNT, by arrow or inside a sulfur cube, and a creeper to who lit it, for the blocks it breaks and the animals it hurts. Lightning called with a trident turns nobody into something else in a region of others.
- The flag `chorus-fruit-teleport` and the setting `gameplay.disable-conduit-effects` work. A chorus fruit no longer leads into a region with `entry deny`, however far it takes the player.
- `mobs.block-enderdragon-portal-creation` keeps the way out of the End closed when the dragon dies.
- `strict.copper-golems` keeps copper golems from outside away from chests inside, `strict.spreading` also holds for melons and pumpkins, and the new `strict.dragon-eggs` keeps dragon eggs from jumping over a border.
- Items whose data say what a dispenser does with them (`dispense_behavior`) are asked about like any other.
- **`/locate [player]`** points your compass to where a player is at that moment, and without a name back to the spawn, until you die or change the world. Permission: `soulguard.locate`. The game's own command stays reachable as `/minecraft:locate`. In the WASM build the game keeps `/locate`; type `/soulguard locate` there.
- `@name` in `/god`, `/ungod`, `/heal` and `/slay` no longer minds upper and lower case, as in WorldGuard.
- Members put out their own fire in a cauldron of their region.
- **Tags of data packs follow `/reload`,** in lists of flags and in blacklists, without `/soulguard reload` or a restart. The console names a tag that is gone once.
- Fire charges from a dispenser outside no longer hit what is inside.
- The WASM build fills in placeholders without a player as well, such as `%soulguard_players_in_region_<region>%`.
- **SoulGuard in a browser,** with [SoulPanel](https://github.com/hthoene/SoulPanel), as a draft: a page with all regions, one with the settings, and one with what differs in single worlds. Regions can be made there, changed and removed, with the permissions of the commands. Changed settings count at once, as after `/soulguard reload`. If somebody else was faster, both values are shown, and a file that was edited by hand is not written over. Without SoulPanel nothing changes. [What each page does](docs/for-operators.md#in-a-browser).
- The page with all regions is there right after the server has started. Before, SoulPanel refused it as long as no world was open.
- **A new world under an old name can begin without regions.** With `regions.new-world-starts-empty = true`, for all worlds or for one, another world that is loaded under a known name no longer has the regions of the old one, such as after deleting a world and making it anew. They are put aside in `worlds/<world>/other-worlds/` and are back once the old world is. Nothing is deleted. By default regions stay with the name of the world, as before; the console says once that it is another world.
- **`/rg takeback`** brings back regions that were put aside, such as when it was the same world after all. It needs the permission `soulguard.region.takeback`.
- **AI agents can ask why something is protected.** With a plugin that lets agents onto the server, such as SoulMCP, they find out which regions are at a place, which flag counts there and why, and whether a player may do something. They only read. Nothing runs without such a plugin.
- **Regions follow what [SoulWorlds](https://github.com/hthoene/SoulWorlds) does with a world.** A copy gets copies of the regions. A world that is deleted takes its regions with it, whatever `regions.new-world-starts-empty` says, and has them again once it is restored, also under another name.
- Nothing has to be converted.

For authors of plugins. What other plugins use already stays as it is.

- **Events with fields:** `soulguard:region-fields`, `soulguard:cross-fields`, `soulguard:crossed-fields` and `soulguard:pvp-fields` say the same as the events without `-fields`, which have lines of text. Plugins in Java hear only these: the library they use passes on no events with lines.
- **The function `flags.test`** says whether flags permit something, for a player, for strangers, members or owners in general, or for a block that acts, such as a piston, at up to 1,000 places in one call. SoulGuard decides it exactly as it does for its own protection.
- `examples/rent/java` is a plugin in Java that hears the events, permits a fight, keeps players out of a region and calls the functions. The interface `soulguard` has version 1.2.
- **Two plugins that change the same region no longer overwrite each other unnoticed.** `region.get` and `regions.list` give each value a version if asked, and `regions.change` takes them back in `expects`. If one of them is another by now, nothing changes, and the refusal `conflict` names each value, what it is now, its version and who has changed it: a plugin, a player, the console or somebody who has edited the file. Another flag of the same region is no conflict.
- **Whether a change is on the disk:** the event `soulguard:saved` tells when the file of a world was written or could not be, and the function `regions.saved` says it of single values, also after SoulGuard was loaded anew or the server has crashed.
- **Functions for AI agents** in the interface `soulguard:tools`: `place`, `may` and `flags`. [The interface](docs/api.md#for-ai-agents) describes them.
- A refusal of `regions.change` names the field in `field`, not only the change in `index`.
- In Rust `Which`, `List` and `Changes` have the new field `versions`; `Which::of` and `Changes::of` make them without it.

## 0.3.0

One look for all messages, the same as in our other plugins. Regions, flags and commands work as in 0.2.0, on the same Soulshale 0.1.0-beta.39.

### Before you update

- **All messages look different:** `SoulGuard »` in front, grey text with white values, gold for what can be clicked or typed, and red only for refusals and mistakes. A refusal is one red sentence; the bold `Protected!` in front of it is gone.
- **`config.toml` changes once at the first start:** the section `colors` has other names now (`text`, `hint`, `value`, `heading`, `name`, `command`, `separator`, `error`), and what still had an old default gets the new one. Colours you have set stay where they still have a place; the console names the others. The file as it was is kept beside it as `config.before-2.toml`.
- Texts you have changed in `lang/` stay as they are. Two are gone, `soulguard.refused.head` and `soulguard.admin.stoplag.click`; the console names them if your files still have them.
- What you have written yourself, such as greetings, `deny-message` and the messages of blacklists, looks as before and has no name in front.

### Messages

- `messages.prefix` is the name in front, `""` for none.
- Shorter sentences, without brackets, capitals and lines of dashes. Longer answers have one title, and what belongs to it is indented.
- Commands a message names can be clicked, such as `/rg load -f`. They are put into the chat field and wait there for you. `/stoplag` no longer runs from a click on its question either.
- A name that does not exist is underlined, and what you may have meant stands behind it.
- `/rg info`: names of owners and members that copy their UUID at a click are gold. "nobody" and "none" are no longer red, because nothing is wrong with them.
- Long lists of names end with how many more there are.

### Known limit

- On Soulshale 0.1.0-beta.39 a chorus fruit can lead into a region with `entry deny` if it takes the player further than 10 blocks, which is rare. That is as in 0.2.0: this version of Soulshale does not tell plugins about these teleports beforehand.

## 0.2.0

Blacklists, build permissions, 47 extra flags and functions for other plugins. The files of 0.1.0 (`config.toml`, `regions.yml`) go on working.

### Before you update

- **Needs Soulshale 0.1.0-beta.39 or newer.** Update the server first: on beta.38 this version does not start. The WASM build needs WebAssembly layer 0.1.4, which beta.39 brings along.
- **`/worldguard` and `/wg` are gone:** type `/soulguard`, such as `/soulguard reload`. The setting `commands.familiar-names` had no other use and is gone too. The line in `config.toml` may stay: it does nothing, and the console notes that.
- **`regions.region-events` is gone:** SoulGuard follows players for `soulguard:cross` and `soulguard:crossed` by itself while a plugin listens. The line in `config.toml` may stay: it does nothing, and the console notes that at the start and on `/soulguard reload`.
- Flags that run commands need the permission `soulguard.region.flag.flags.<flag>` even from whoever may set all other flags, because they act with the rights of the console or of whoever walks in.
- Regions that have one of these flags in their file already obey it from now on; the console names them once. `/soulguard import` also takes over the settings of the add-on, `config-wgefp.yml`, and names what has no place here yet.
- The WASM build needs the grants `commands.run` for `command-on-…` and `commands.console` for `console-command-…`, `players.kick` for the action `kick`, and `server.access` as well for `ban`.

### Blacklist and build permissions

- **The blacklist:** `worlds/<world>/blacklist.txt` names blocks and items nobody may use in a world, or whose use is noted, in the format WorldGuard's users know, with all its events, actions and options. `blacklist.use-as-whitelist = true` turns it round. [How it is written](docs/blacklist.md).
- `/soulguard import` takes the blacklists over, and `/soulguard reload` reads them again. With a mistake in one all settings and blacklists stay as they are, and file, line and reason are named.
- What the blacklist notes goes to the console, to the staff with `soulguard.notify` and, with `blacklist.logging.file.enable = true`, into files. The same deed of a player is noted once in 3 seconds and counted meanwhile (`blacklist.repeat-after-ms`).
- **Build permissions:** with `build-permission-nodes.enable = true` players need a permission for each kind of block, being and item they place, break, use or hurt, such as `soulguard.build.block.place.stone` or `soulguard.build.block.stone.place`, whether a region is there or not. [Which there are](docs/reference.md#build-permissions). `deny-message` is what is told, and `/soulguard why` names the permission somebody lacks.
- What a player may is kept for 3 seconds (`build-permission-nodes.keep-answers-ms`), so a change in the plugin for permissions counts after that at the latest, and at once if that plugin tells Soulshale or after `/soulguard flushstates`.

### Extra flags

Flags many servers know from an add-on for WorldGuard. [What each of them does](docs/extra-flags.md).

- **Seven** for trading, ender chests, frost walker, portals, wear and damage: `villager-trade`, `enderchest-access`, `frostwalker`, `nether-portals`, `item-durability`, `lightning-damage` and `godmode`. The section `extra-flags` of the settings switches single ones off (`switched-off`), closes portals that stand already (`nether-portals-also-using`) and gives god mode back outside (`godmode-returns`).
- **Eleven** for commands, teleports and sounds: `command-on-entry`, `command-on-exit`, `console-command-on-entry`, `console-command-on-exit`, `console-command-repeat`, `console-command-timer`, `teleport-on-entry`, `teleport-on-exit`, `join-location`, `respawn-location` and `play-sounds`. The two that repeat commands are switched off until `extra-flags.switched-off` no longer names them.
- **Six** for what players can do inside: `fly`, `walk-speed`, `fly-speed`, `glide`, `give-effects` and `blocked-effects`. What a player had before comes back on leaving and quitting, also after a crash or a start without the plugin, and the time of earlier effects runs on meanwhile. `fly deny` leaves spectators their flight, and a changed flag counts at once for whoever is inside.
- **Five** for who may enter: `entry-min-level` and `entry-max-level` with a level of experience (`5 XP`) or the number of a placeholder (`30 %player_level%`), `entry-permission`, `entry-deny-permission` and `player-count-limit`. They hold for walking, riding and teleports; `entry-deny-message` replaces what is told. The console names a placeholder nobody answers once.
- **Five** with lists: `allow-block-place` and `allow-block-break` permit single blocks where `build` or `block-place` is deny, `deny-block-place` and `deny-block-break` refuse them, to members as well, and `deny-mobspawn` keeps beings away by name or by `ALL_HOSTILE`, `ALL_NEUTRAL`, `ALL_PEACEFUL` and `ALL`. Lists of blocks also take tags (`#minecraft:logs`), `WATER_BUCKET` and `LAVA_BUCKET`. In `extra-flags`, `check-order`, `allow-block-place-needs-membership`, `allow-block-break-needs-membership` and `waterlogged-check` say how they count; `/soulguard import` takes these over.
- **Seven** for items: `deny-item-drops` and `deny-item-pickup` with items and tags, `disable-completely` for maces, tridents, rockets, wind charges, totems, goat horns and spears, `disable-throw` for eggs, snowballs, ender pearls and bottles o' enchanting, `permit-workbenches`, which forbids workstations in spite of its name, `inventory-craft`, and `chambered-enderpearl`, with which pearls thrown before entering vanish. No item is lost or doubled. The jab of a spear still works until Soulshale tells plugins about it; it can also push protected players and beings, though it does not hurt them. In `extra-flags`, `permit-workbenches-also-placing` and `permit-all-includes-enderchest` say how far `permit-workbenches` goes; `/soulguard import` takes both over, and `permit-completely` is read as `disable-completely`.
- **Four** for dying and chat: `keep-inventory` and `keep-exp` decide apart what a dead player keeps, whatever the game rule says, and `chat-prefix` and `chat-suffix` stand around the lines players write inside, with colours and placeholders. A chat plugin's own line wins.
- **`worldedit`:** with `deny` SoulEdit and other editing tools change nothing in a region, for members either. `soulguard.worldedit.bypass` passes it.
- **`chunk-unload`:** with `deny` the chunks of a region stay loaded from the start of the server on. A world keeps at most `extra-flags.max-kept-chunks` of them, 1,024 by default; a region that would go beyond that is not kept, and the console and `/rg flag` name it. It holds for everybody and not on `__global__`.
- The places of extra flags may lie in another world: `/rg flag jail teleport-on-exit world_nether,10,64,10`. `extra-flags.teleport-on-exit-ignores-teleports = false` also brings back who is teleported out. A place in a world that is gone is named once on the console, now for `spawn` as well.
- `/rg flag <region> <flag> clear` takes an extra flag away.

### Regions, commands and settings

- **`/stoplag`** (`/halt-activity`) for an emergency: after a confirmation it removes beings that are not tame, lying items and lit TNT from all worlds, and until `/stoplag -c` or a restart fluids and redstone stand still and no beings appear. `-i` shows whether it holds, `-s` tells nobody else. Permission: `soulguard.halt-activity`.
- Fences, walls and panes no longer join while `/stoplag` holds.
- `physics.vine-like-rope-ladders = true` lets ladders hang on the topmost one that has a wall, `physics.allow-portal-anywhere = true` lets portal blocks stay without a frame. `/soulguard import` takes both over.
- `/soulguard why` for placing asks about the block in the player's hand.
- `/rg flag` refuses lists of blocks, items and beings with a name the server does not know, for `deny-spawn` as well, and the console names such names in `regions.yml`. Old names of beings such as `PIG_ZOMBIE` count.
- A flag whose value in `regions.yml` cannot be read is replaced when somebody sets it or takes it away. Until now the old value stayed in the file beside the new one.
- The placeholder `%soulguard_players_in_region_<region>%` says how many players are in a region; it replaces `%wgefp_players_in_region_<region>%`.

### Protection

- **Closed gaps:** a sticky piston outside no longer pulls blocks out of a region, strangers no longer trample turtle eggs, break brittle ice or press wooden buttons with arrows, and each fire an explosion lights is asked by itself.
- **Dispensers:** snowballs, eggs, wind and fire charges from a dispenser count as coming from its place. One inside a region now works there, one outside still does nothing inside.
- Between two hoppers, the one that moves the item is asked. Until now the item moved if either of them was allowed to. A crafter that may not fill the container in front of it does not craft, so nothing drops there.
- A refused hopper that stays (`break-hoppers-on-denied-move = false`) waits as long as after an item it has moved, instead of trying again in every tick.
- Trees, huge mushrooms and bone meal at a border grow as far as they may, instead of not at all. If nothing may grow, a player keeps the bone meal.
- A right click on a protected block refuses only the block, no longer what the hand holds, so other plugins and food go on working.
- Refused drops (`item-drop`, `deny-item-drops`, the blacklist's `on-drop`) fall if the inventory has no room for them, also what is left over when a menu closes, so nothing is lost.
- **`strict.spreading = true`** keeps grass, mycelium, vines, mushrooms and sculk from growing over a border.
- The flag `enderdragon-block-damage` and the setting `mobs.block-enderdragon-block-damage` keep the ender dragon from breaking blocks.

### With SoulEdit

- **Edits only inside regions:** with `regions.edits-only-inside-regions = "member"` or `"owner"` players change blocks with SoulEdit only in regions they belong to or own. SoulEdit's `//wea` lifts that for whoever may, `//wer` selects the region one may edit.
- Large edits with SoulEdit ask for whole boxes at once instead of each block.

### For other plugins

- **Functions for other plugins:** they ask which regions are at a place and what flags come to, read and list regions, and make, change and remove them, up to 1,000 changes in one call that all count or none. [How it works](docs/for-developers.md#regions-and-flags-the-functions), [every function](docs/api.md); in Rust the crate `soulguard-api` has them as types, and `examples/rent` is a whole plugin.
- **Flags of other plugins:** a plugin can add flags of its own, at any time, which admins set and see like all others: with `/rg flag`, groups, parents, in `regions.yml` and as placeholders. SoulGuard keeps and decides them, and the plugin asks. Their values stay in the file when the plugin is gone, and count again when it comes back. [How it works](docs/for-developers.md#flags-of-your-own).
- **Events in SoulGuard's own name:** the server lets no other plugin publish `soulguard:region`, `soulguard:cross`, `soulguard:crossed` and `soulguard:pvp` that way. With the crate `soulguard-api` a plugin hears only genuine ones; [others look at the source](docs/for-developers.md#events). Without a listener SoulGuard prepares none of them.
- `soulguard:region` names in `by` the plugin that has changed a region.
- **New settings `[api]`:** switch these functions off, shut plugins out, write their changes into the log. Plugins in the sandbox set flags that run commands only with `api.commands-from-sandbox = true`.

## 0.1.0 (2026-12-24)

The first version: region protection for Soulshale 0.1.0-beta.38 or newer, with the commands, flags and settings WorldGuard's users know. [Installation and first steps](README.md), [reference](docs/reference.md), [changing over from WorldGuard](docs/from-worldguard.md), [stricter protection and known gaps](docs/stricter.md).

- **Take the native build, `soulguard.soul`.** After a crash the WASM build protects nothing until somebody types `/wasm reload soulguard`. On a later Soulshale with WebAssembly layer 0.1.4 it starts again by itself, but protects nothing until then. On beta.38, layer 0.1.4 does not load SoulGuard at all.
- **Not there yet:** the blacklist, build permissions, `/locate` and `/stoplag`. Java plugins that need WorldGuard do not find it with SoulGuard.

### Regions and commands

- `/soulguard version` shows version, build and server, also as `/worldguard version` and `/wg version`. `commands.familiar-names = false` in `plugins/soulguard/config.toml` switches these two names off.
- Regions are read from `plugins/soulguard/worlds/<world>/regions.yml`, in the format WorldGuard's users know, and saved in the background. A broken file is never written over, the last five versions are kept, and an edit by hand while the server runs is noticed.
- `/rg load` reads the regions again, `/rg save` writes them now.
- Extra worlds go by their usual name (`extra`, not `world/dimensions/minecraft/extra`) in `-w`, permissions, messages and folders, so `worlds/extra/regions.yml` brought along from WorldGuard protects. What a build before this one has saved in `worlds/world_dimensions_minecraft_extra/` moves there by itself.
- `/rg define`, `redefine`, `remove`, `addowner`, `addmember`, `removeowner`, `removemember`, `flag`, `flags`, `info`, `list`, `setpriority` and `setparent` with the aliases, switches and permissions WorldGuard's users know. A region comes from the selection in SoulEdit or, with `-b x1,y1,z1,x2,y2,z2`, from two corners.
- `/rg claim` lets players make regions of their own from their selection, within `max-claim-volume` and `max-region-count-per-player` and not over regions of others. `claim-only-inside-existing-regions` and `set-parent-on-claim` as WorldGuard's users know them.
- `/rg select` makes a region the selection in SoulEdit, `/rg teleport` leads to its flag `teleport`, `spawn` (`-s`) or its middle (`-c`, for spectators).
- `/rg migrateheights` stretches regions from the time before higher worlds, `/rg migrateuuid` turns names of owners and members into UUIDs; both keep a copy of the file first.
- `/rg bypass` (`toggle-bypass`) switches off and on for oneself that regions do not hold one up, so that operators can feel the protection as well. `regions.disable-bypass-by-default = true` lets everybody begin without it, and `regions.announce-bypass-status = true` tells on joining whether it is on.
- The region wand: a right click with leather on a block tells which regions are there and whether you can build. `regions.wand` sets another item; the permission is `soulguard.region.wand`.
- `/god`, `/ungod`, `/heal` and `/slay` for oneself or for others: by the beginning of a name, `@name`, `*`, `#world` or `#near`; the answer names everybody who was reached. `/stack` (`/;`) puts equal items in the inventory together. Each also exists below `/soulguard`.
- `/stopfire` keeps fire from spreading in a world until `/allowfire` or a restart.
- `/soulguard reload` takes over settings, texts and regions while the server runs. With a mistake in a file all settings stay as they are, and file, line and reason are named.
- `/soulguard why` explains for the block or being in the crosshairs what a player may do and which region, flag and priority decide it. `/soulguard flushstates` looks afresh what holds around players, `running` shows work in the background, `report` writes a file for whoever helps you, with the last errors and without names or addresses.
- The colours of messages are WorldGuard's; the section `colors` in `config.toml` changes them. Whoever points at something clickable reads what a click does.

### Changing over from WorldGuard

- `/soulguard import` takes over regions, flags and settings from the folder of WorldGuard, which stays as it is. `-n` only shows what would happen, `-w <old>=<new>` names a world that is called otherwise here, `-f` adds the missing regions to worlds that have some. What cannot be taken over is named with world, region and reason, in full in `import-report.txt`.
- A flag that permits something to a group SoulGuard does not know no longer permits it to everybody; it stays in the file without effect.

### Protection

- Regions protect against breaking and placing blocks: strangers cannot, members and owners can, by name, UUID or permission group. The flags `build`, `block-break`, `block-place` and `passthrough` count. `soulguard.region.bypass.<world>` lifts it.
- Whoever is refused is told why and sees a little smoke. The flag `deny-message` replaces the text; `refusals.show`, `refusals.repeat-after-ms` and `use-particle-effects` change where, how often and whether.
- Regions protect whatever players click: doors, buttons, chests, beds, signs, anvils, tools on blocks, bone meal, buckets, frames, armour stands, animals, boats and more, with the flags `use`, `interact`, `chest-access`, `ride`, `sleep`, `lighter` and the others. Both halves of doors, beds and tall plants count.
- `event-handling.interaction-whitelist` names blocks and beings everybody may use. The section `strict` closes four gaps WorldGuard leaves open, among them chests placed beside one in a region.
- Regions protect against fighting: players, animals, villagers, armour stands, frames, cushions, boats and minecarts follow `pvp`, `damage-animals`, `vehicle-destroy`, `firework-damage` and `potion-splash`, whoever shot the arrow, threw the potion or lit the TNT. Nobody shoots out of a place where `pvp` is deny, and there operators do not fight either.
- Explosions break only what whoever is behind them may break, and harm no being, boat or minecart beyond a border. Doors, beds and tall plants over a border stay whole. `creeper-explosion`, `tnt`, `ghast-fireball`, `wither-damage`, `breeze-charge-explosion`, `wind-charge-burst` and `other-explosion` forbid them.
- Mobs: `mob-spawning`, `deny-spawn`, `mob-damage`, `enderman-grief`, `ravager-grief`, `lightning`, `entity-painting-destroy` and `entity-item-frame-destroy`, and the settings of the section `mobs`. `regions.use-entity-origin = true` lets mobs belong to where they were created.
- Pistons, hoppers, droppers, crafters, dispensers and falling blocks belong to the place they stand on or fell from, and reach over a border only where that place may. A refused hopper breaks (`event-handling.break-hoppers-on-denied-move`), a falling block that may not land becomes an item. Arrows and potions belong to the dispenser that shot them. The flag `pistons` stops pistons altogether. A piston that draws back is asked for the place of its head as well, so one that an edit has left without a head removes nothing in a region.
- Nature follows the flags for fluids, fire, snow, ice, plants, leaves, farmland, coral and copper. As in WorldGuard, fluids and fire are asked only with `regions.high-frequency-flags`, and water and lava from outside are kept out with `regions.protect-against-liquid-flow`.
- Trees, and bone meal on the ground, do not grow where they could reach over a border. What a sticky piston outside pulls out of a region cannot be refused yet. Both wait for Soulshale to name the blocks.
- `strict.pushing-vehicles` lets only those push boats and minecarts who may ride them.
- `strict.sponges` and `strict.hoppers-taking-items` close two more gaps WorldGuard leaves open. `strict.copper-golems`, `strict.jukeboxes` and `strict.spreading` can be set, but wait for Soulshale; the console says so.

### Entering, effects, chat

- `entry` and `exit` refuse steps, teleports, vehicles and beds, with `exit-via-teleport`, `exit-override` and `enderpearl` as WorldGuard's users know them. `refusals.repeat-entry-after-ms` says how often the message comes.
- `greeting`, `farewell`, their titles, `notify-enter` and `notify-leave`; `game-mode`, `time-lock`, `weather-lock`, healing and feeding while a player is in a region. The earlier game mode comes back on leaving, on logging out and after a crash.
- `blocked-cmds`, `allowed-cmds`, `send-chat`, `receive-chat`, `spawn`, `item-pickup`, `item-drop`, `exp-drops`, `natural-health-regen` and `natural-hunger-drain` count. The WASM build needs the grant `commands.watch` for the flags about commands.
- `exp-drops` and the setting `disable-xp-orb-drops` cover beings, blocks, ore in explosions, furnaces, grindstones, fishing, bottles, breeding and trading. Villagers gain their levels all the same, and a grindstone still takes the enchantment. Turtles, frogs and sniffers give experience until Soulshale tells plugins about it.
- The flags `invincible` and `fall-damage` and the section `player-damage`: which harm players do not take, and teleports out of walls and the void. `auto-invincible` and `auto-invincible-group` give god mode on joining.

### Settings for worlds

- Each world can have a `config.toml` of its own with what differs there. `protection.use-max-priority-association = true` lets only the regions with the highest priority at a place say who is a member.
- The settings of `fire`, `ignition`, `physics` and `dynamics` and `mobs.disable-snowman-trails` hold for a whole world.
- Settings for whole worlds: potions with effects nobody may use (`gameplay.block-potions`), breathing with a pumpkin on the head, no healing, tools that do not wear out, fields and eggs nobody tramples, and the section `weather` for rain, thunder and lightning.
- `host-keys` lets a player join only with a certain address. `security.deop-everyone-on-join` and `security.block-in-game-op-command` guard the rights of operators, `op-permissions = false` takes SoulGuard's permissions from them.
- `regions.enable = false` leaves a world without regions; its file stays as it is. `strict.limit-added-owners = true` holds `/rg addowner` to the number of regions a player can claim.

### Other plugins

- Other plugins get SoulGuard's answer when they ask Soulshale whether a player may build, use, hurt or enter somewhere. So SoulEdit's edits, brushes and undo leave out what lies in regions of others. The WASM build needs the grant `services.provide` for it.
- Placeholders `%soulguard_region%`, `regions`, `owners`, `members`, `can_build`, `region_count` and `flag_<flag>`.
- Events for other plugins: changed regions, refused fights, which they can permit, and with `regions.region-events = true` players who come into regions and leave them. `docs/for-developers.md` describes all of this.
- The WASM build names on the console each grant that a flag or setting in use needs.
