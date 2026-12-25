# Changing over from WorldGuard

SoulGuard takes over regions, flags, settings and blacklists from WorldGuard's folder. The commands, flags and settings have the names you know; permissions begin with `soulguard` instead of `worldguard`.

**Stay with WorldGuard for now if** you

- have Java plugins that need it, such as ProtectionStones or AreaShop: **they do not find WorldGuard with SoulGuard**, because it is not a Java plugin and does not imitate one. WorldGuard itself goes on running on Soulshale's layer for Java plugins,
- depend on `/locate`: [not there yet](#not-there-yet).

## Step by step

1. Make a backup of the server.
2. If your regions are in MySQL, let WorldGuard write them into files first: `/rg migratedb mysql yaml`, then set `regions.sql.use` to `false` in its `config.yml`. SoulGuard reads files only.
3. Stop the server. Take `WorldGuard.jar` out of `plugins/`, but **leave the folder `plugins/WorldGuard`**. Add SoulGuard, and best SoulEdit for selecting regions.
4. Start it and type `/soulguard import -n`. This only shows what would come over and what would not.
5. Type `/soulguard import`. The old folder is never changed. What is lost is named with world, region and reason, in full in `plugins/soulguard/import-report.txt`.
6. Restart, for the settings that hold for the whole server.
7. Give the [permissions](#permissions). Then walk around as a player without them, or type `/rg bypass` as an operator, and try some places. `/soulguard why` explains each answer.

| Situation | What to do |
|---|---|
| A world has another name here | `-w old=new`, several with commas; `-w old=` leaves one out |
| There are regions in SoulGuard already | the import refuses; `-f` adds the missing ones and replaces none |
| The old folder is somewhere else | name it: `/soulguard import <folder>` |
| WASM build | it sees only its own folder, so copy the old one into `plugins/soulguard` first |
| Regions from the time before UUIDs | they come over with names; `/rg migrateuuid` turns these into UUIDs |

## What is not taken over

| What | Why |
|---|---|
| A blacklist for a world that has one here | the one here stays |
| Lines of a blacklist SoulGuard does not understand | they are commented out with `#` and named; otherwise the whole file would not count |
| Regions in MySQL | see step 2 |
| A region with the same name as one here | the one here stays |
| Settings you have changed in SoulGuard already | yours stay |
| Settings without a meaning on Soulshale | [below](#settings) |

Flags SoulGuard does not know, such as those other plugins have added, stay in the file and do nothing.

## Permissions

SoulGuard does not read `worldguard.*`. **Put `soulguard` in place of `worldguard`; the rest stays as it was,** `.own.<region>` and `.member.<region>` included:

| WorldGuard | SoulGuard |
|---|---|
| `worldguard.region.<command>.<region>`, `….own.<region>`, `….member.<region>` for `addmember`, `addowner`, `flag`, `info`, `redefine`, `remove`, `removemember`, `removeowner`, `select`, `setparent`, `setpriority`, `teleport` | `soulguard.region.<command>…` |
| `worldguard.region.define`, `claim`, `load`, `save`, `migrateheights`, `migrateuuid`, `wand`, `unlimited`, `toggle-bypass` | `soulguard.region.define` and so on |
| `worldguard.region.list`, `worldguard.region.list.own` | `soulguard.region.list`, `soulguard.region.list.own` |
| `worldguard.region.flag.regions.<region>` with `worldguard.region.flag.flags.<flag>.<value>.<region>` | `soulguard.region.flag.regions.<region>` with `soulguard.region.flag.flags.<flag>.<value>.<region>` |
| `worldguard.region.bypass.<world>` | `soulguard.region.bypass.<world>` |
| `worldguardextraflagsplus.worldedit.bypass` | `soulguard.worldedit.bypass` |
| `worldguard.region.teleportcenter.<region>`, `worldguard.region.locationoverride.<region>` | `soulguard.region.teleportcenter.<region>`, `soulguard.region.locationoverride.<region>` |
| `worldguard.god`, `heal`, `slay`, each also with `.other`; `worldguard.stack` | `soulguard.god` and so on |
| `worldguard.god.override-regions`, `worldguard.auto-invincible` | `soulguard.god.override-regions`, `soulguard.auto-invincible` |
| `worldguard.fire-toggle.stop`, `notify`, `reload`, `report`, `running`, `flushstates` | `soulguard.fire-toggle.stop` and so on |
| `worldguard.override.potions`, `worldguard.override.lighter` | `soulguard.override.potions`, `soulguard.override.lighter` |
| `worldguard.debug.event` | `soulguard.debug`, for `/soulguard why` |
| none | `soulguard.import` |
| `worldguard.build.block.…`, `worldguard.build.entity.…`, `worldguard.build.item.use.…` | `soulguard.build.block.…` and so on, in both orders: [list](reference.md#build-permissions) |
| `worldguard.halt-activity` | `soulguard.halt-activity` |
| `worldguard.locate` | not there yet |
| `worldguard.chest-protection.override`, `override.infinite-stack`, `stack.illegitimate`, `report.pastebin`, `profile`, `region.migratedb` | none: what they were for does not exist here |

The groups `wg-invincible` and `wg-amphibious` keep their names. All permissions with what they allow: [reference](reference.md#permissions).

## Settings

They have the same sections and names, but stand in `config.toml` instead of `config.yml`: `plugins/soulguard/config.toml` for the server and `plugins/soulguard/worlds/<world>/config.toml` for what differs in one world. The import converts them.

| WorldGuard | SoulGuard |
|---|---|
| `regions.use-paper-entity-origin` | `regions.use-entity-origin`; the old name is understood as well |
| `summary-on-start`, `custom-metrics-charts` | none: one line on the console, no statistics are sent |
| `disable-permission-cache`, `regions.use-creature-spawn-event`, `regions.use-pre-creature-spawn-event` | none: they change how WorldGuard works inside |
| `event-handling.block-entity-spawns-with-untraceable-cause` | none: Soulshale always says why something appears. For spawn eggs on water: `strict.spawn-eggs-on-fluids` |
| `event-handling.emit-block-use-at-feet`, `regions.fake-player-build-override`, `security.host-keys-allow-forge-clients` | none: they are for mods Soulshale does not have |
| `protection.remove-infinite-stacks` | none: there are no such stacks |
| `regions.sql.*`, `blacklist.logging.database.*` | none: SoulGuard writes into no database |
| `simulation.sponge.*`, `chest-protection.*` | none: WorldGuard is about to remove both |
| `blacklist.logging.file.open-files` | none: a file is open only while something is written into it |
| `blacklist.logging.file.path` | the same name, but counted from `plugins/soulguard` on; by default `logs/%Y-%m-%d.log` |

New here are `blacklist.repeat-after-ms`, `blacklist.logging.file.max-size-mb`, `build-permission-nodes.keep-answers-ms`, `refusals`, `messages`, `colors` and `strict`: [reference](reference.md#settings).

## What is different

Everything else is meant to work as you know it. If something does not, please [tell us](https://github.com/hthoene/SoulGuard/issues).

| Difference | Reason |
|---|---|
| `/soulguard` instead of `/worldguard` and `/wg`: `/soulguard reload`, `/soulguard god` | SoulGuard goes by its own name |
| Messages have their own colours, and `SoulGuard »` in front | all our plugins look the same; both are settings |
| Permissions are called `soulguard.*` | it is a plugin of its own |
| Settings in TOML instead of YAML | a mistake is named with its line, and all our plugins share one way |
| No MySQL and no `/rg migratedb` | WorldGuard advises against it itself; danger of losing data |
| A damaged region file is never written over; `/rg load` drops changes that are not in the file only with `-f` | loss of data |
| While a region file cannot be read, everything regions could forbid is refused in its world | otherwise nothing would be protected |
| The game mode from before a region is kept on disk | after a crash players would stay in creative mode |
| Changes of regions count with the next action, not after a second or two | there is no store of answers |
| Runs without SoulEdit, with `-b` for the corners | two plugins should not depend on each other |
| `/soulguard why` instead of `/wg debug test…`. It explains SoulGuard's own decision and sets nothing off | Soulshale cannot play out an event without doing it |
| No `/wg profile`; `/soulguard report` uploads nothing | data of your server stays on it |
| `blocked-cmds` also catches `/ tp` with a space, and never blocks `/soulguard` and `/rg bypass` for those who may use them | a gap, and admins could lock themselves out |
| Teleports out of walls and the void respect `entry` | players got past barriers that way |
| `-e` or `-w` inside the value of `/rg flag` is text | a greeting may contain it |
| Claims with a polygon count exactly | otherwise they could overlap other people's regions |
| Where regions with the same priority have different texts, always the same one wins | the order in memory should not decide |
| The blacklist notes the same deed of a player once in 3 seconds and counts the others | a full log and chat; `blacklist.repeat-after-ms` |
| With build permissions on, a change in your plugin for permissions counts after 3 seconds at the latest, at once after `/soulguard flushstates` | speed: breaking blocks asks often. `build-permission-nodes.keep-answers-ms` |
| `on-acquire` refuses an item where it comes from, and takes away none a player has already | loss of data |
| At most 255 characters in a name, 4,096 entries in a list, 1,024 people in a region and 100,000 regions in a world | memory |
| `physics.vine-like-rope-ladders` and `physics.allow-portal-anywhere` work again. With WorldGuard 7.0.22 they change nothing on Minecraft 26.3 | look whether they are on in your old `config.yml`: the import takes them over |
| `strict`: switches for gaps WorldGuard leaves open, all off | [stricter protection](stricter.md) |

The [specification](specification.md#20-differences-from-the-original) has all of it in detail.

## Not there yet

| What | State |
|---|---|
| `/locate` | waits for Soulshale: a compass for a single player |
| Some flags of the add-on Extra Flags | [planned](extra-flags.md); they stay in the file until then. `villager-trade`, `enderchest-access`, `frostwalker`, `nether-portals`, `item-durability`, `lightning-damage`, `godmode`, `chunk-unload`, `worldedit`, all flags for commands, teleports and sounds, those for flying, speeds, gliding and effects (`fly`, `walk-speed`, `fly-speed`, `glide`, `give-effects`, `blocked-effects`), those for who may enter (`entry-min-level`, `entry-max-level`, `entry-permission`, `entry-deny-permission`, `player-count-limit`), the lists of blocks and mobs (`allow-block-place`, `allow-block-break`, `deny-block-place`, `deny-block-break`, `deny-mobspawn`), and those for items and crafting (`deny-item-drops`, `deny-item-pickup`, `disable-completely`, `disable-throw`, `permit-workbenches`, `inventory-craft`, `chambered-enderpearl`) are there, and `/soulguard import` reads `config-wgefp.yml` |
| Some flags and settings that wait for Soulshale | [known gaps](stricter.md#known-gaps). You can set them already; the console and `/rg flag` say that they do nothing yet |
