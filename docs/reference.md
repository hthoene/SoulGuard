<!-- Written from the code by a test, see its end for how. Do not edit. -->

# Reference

Every command, permission, flag and setting of SoulGuard. How they work together is in the
[specification](specification.md).

`<name>` has to be typed, `[name]` can be left out, `[name=2]` counts as 2 then, and of `[name…]`
there can be several. Switches such as `-w` can stand anywhere, several together as `-ab`.

## Regions

`-w <world>` names another world than one's own.

`/region` can also be typed as `/rg`.

### `/region define <id> [owners…] [-w <world>] [-g] [-n] [-b <corners>]`

Makes a region from your selection, with these owners.

- Also: `/region create`, `/region def`, `/region d`
- `id` – a new name: letters, digits and _ , ' - + /
- `owners` – a player by name or UUID, or g: and a permission group
- `-w` – The world; without it yours. (a loaded world)
- `-g` – Without a place, as a template for other regions.
- `-n` – Stores owners by name instead of UUID.
- `-b` – The box with these corners instead of a selection. (two corners: x1,y1,z1,x2,y2,z2)
- Permission: `soulguard.region.define`

### `/region redefine <id> [-w <world>] [-g] [-b <corners>]`

Gives a region the place you have selected. Everything else about it stays.

- Also: `/region update`, `/region move`
- `id` – the name of a region
- `-w` – The world; without it yours. (a loaded world)
- `-g` – Takes its place away.
- `-b` – The box with these corners instead of a selection. (two corners: x1,y1,z1,x2,y2,z2)
- Permission: `soulguard.region.redefine`, depends on the arguments

### `/region claim <id>`

Makes a region of your own from your selection.

- `id` – a new name: letters, digits and _ , ' - + /
- Permission: `soulguard.region.claim`

### `/region remove <id> [-w <world>] [-f] [-u]`

Removes a region.

- Also: `/region rem`, `/region delete`, `/region del`
- `id` – the name of a region
- `-w` – The world; without it yours. (a loaded world)
- `-f` – Removes its children as well.
- `-u` – Its children stay without a parent.
- Permission: `soulguard.region.remove`, depends on the arguments

### `/region addowner <id> [who…] [-w <world>] [-n]`

Makes players or permission groups owners of a region.

- Also: `/region ao`
- `id` – the name of a region
- `who` – a player by name or UUID, or g: and a permission group
- `-w` – The world; without it yours. (a loaded world)
- `-n` – Stores the names themselves instead of UUIDs.
- Permission: `soulguard.region.addowner`, depends on the arguments

### `/region addmember <id> [who…] [-w <world>] [-n]`

Makes players or permission groups members of a region.

- Also: `/region addmem`, `/region am`
- `id` – the name of a region
- `who` – a player by name or UUID, or g: and a permission group
- `-w` – The world; without it yours. (a loaded world)
- `-n` – Stores the names themselves instead of UUIDs.
- Permission: `soulguard.region.addmember`, depends on the arguments

### `/region removeowner <id> [who…] [-w <world>] [-a] [-n]`

Takes owners away from a region.

- Also: `/region remowner`, `/region ro`
- `id` – the name of a region
- `who` – a player by name or UUID, or g: and a permission group
- `-w` – The world; without it yours. (a loaded world)
- `-a` – All of them.
- `-n` – Only those stored by name.
- Permission: `soulguard.region.removeowner`, depends on the arguments

### `/region removemember <id> [who…] [-w <world>] [-a] [-n]`

Takes members away from a region.

- Also: `/region remmember`, `/region removemem`, `/region remmem`, `/region rm`
- `id` – the name of a region
- `who` – a player by name or UUID, or g: and a permission group
- `-w` – The world; without it yours. (a loaded world)
- `-a` – All of them.
- `-n` – Only those stored by name.
- Permission: `soulguard.region.removemember`, depends on the arguments

### `/region flag <id> <flag> [value] [-w <world>] [-g <group>] [-e]`

Sets a flag of a region, or takes it away if there is no value.

- Also: `/region f`
- `id` – the name of a region
- `flag` – the name of a flag
- `value` – a value that fits the flag, up to the end of the line
- `-w` – The world; without it yours. (a loaded world)
- `-g` – For whom the value holds. (one of: all, members, owners, nonmembers, nonowners)
- `-e` – Sets an empty text or list.
- Permission: `soulguard.region.flag`, depends on the arguments

### `/region flags [id] [-w <world>] [-p <page>]`

Lists all flags of a region with their values; a click changes one.

- `id` – the name of a region
- `-w` – The world; without it yours. (a loaded world)
- `-p` – The page. (a whole number from 1 to 100000)
- Permission: `soulguard.region.info`, depends on the arguments

### `/region info [id] [-w <world>] [-u] [-s]`

Shows everything about a region; without a name, the one you are in.

- Also: `/region i`
- `id` – the name of a region
- `-w` – The world; without it yours. (a loaded world)
- `-u` – Shows players by UUID.
- `-s` – Selects it as well.
- Permission: `soulguard.region.info`, depends on the arguments

### `/region list [page] [-w <world>] [-p <player>] [-i <text>] [-s]`

Lists the regions of a world.

- `page` – a whole number from 1 to 100000
- `-w` – The world; without it yours. (a loaded world)
- `-p` – Only regions of this player. (a player by name or UUID, or g: and a permission group)
- `-i` – Only names with this text. (a text; put it in quotes if it contains spaces)
- `-s` – Only regions that touch your selection.
- Permission: `soulguard.region.list`, depends on the arguments

### `/region setpriority <id> <priority> [-w <world>]`

Sets the rank of a region: where several overlap, the highest decides.

- Also: `/region priority`, `/region pri`
- `id` – the name of a region
- `priority` – a whole number from -2147483648 to 2147483647
- `-w` – The world; without it yours. (a loaded world)
- Permission: `soulguard.region.setpriority`, depends on the arguments

### `/region setparent <id> [parent] [-w <world>]`

Lets a region take over people and flags from another one; without that it has no parent.

- Also: `/region parent`, `/region par`
- `id` – the name of a region
- `parent` – the name of a region
- `-w` – The world; without it yours. (a loaded world)
- Permission: `soulguard.region.setparent`, depends on the arguments

### `/region select [id] [-w <world>]`

Selects a region, as if you had marked its corners; without a name, the one you are in.

- Also: `/region sel`, `/region s`
- `id` – the name of a region
- `-w` – The world; without it yours. (a loaded world)
- Permission: `soulguard.region.select`, depends on the arguments

### `/region teleport <id> [-w <world>] [-s] [-c]`

Takes you to the place a region has for that.

- Also: `/region tp`
- `id` – the name of a region
- `-w` – The world; without it yours. (a loaded world)
- `-s` – To its flag spawn instead of teleport.
- `-c` – To its middle, in spectator mode.
- Permission: `soulguard.region.teleport`, depends on the arguments

### `/region bypass [state]`

Switches off and on until you leave that regions do not hold you up.

- Also: `/region toggle-bypass`
- `state` – one of: on, off
- Permission: `soulguard.region.toggle-bypass`

### `/region load [-w <world>] [-f]`

Reads the regions of a world from their file, for example after an edit by hand.

- Also: `/region reload`
- `-w` – The world; without it yours, from the console all. (a loaded world)
- `-f` – Drops changes that are not in the file.
- Permission: `soulguard.region.load`

### `/region save [-w <world>]`

Writes the regions of a world to their file now. Changes are written by themselves after a moment.

- Also: `/region write`
- `-w` – The world; without it yours, from the console all. (a loaded world)
- Permission: `soulguard.region.save`

### `/region takeback [folder] [-w <world>]`

Brings back the regions that were put aside because another world with the same name had come: the last ones, or those in the folder the console has named. Those the world has now are put aside in turn.

- `folder` – a text; put it in quotes if it contains spaces
- `-w` – The world; without it yours. (a loaded world)
- Permission: `soulguard.region.takeback`

### `/region migrateheights [-w <world>]`

Lets regions from height 0 to 255 reach the borders of the world again.

- `-w` – The world; without it yours. (a loaded world)
- Permission: `soulguard.region.migrateheights`

### `/region migrateuuid`

Turns names of owners and members into UUIDs, in all worlds.

- Permission: `soulguard.region.migrateuuid`

## Players

Each of them exists below `/soulguard` as well, such as `/soulguard heal`, in case another plugin has the word.

### `/god [player] [-s]`

Makes you or others invincible until logout or /ungod.

- `player` – players: the beginning of a name, @ and the exact name, \* for all, #world or #near
- `-s` – Says nothing to the others
- Permission: `soulguard.god`, depends on the arguments

### `/ungod [player] [-s]`

Ends what /god has begun.

- `player` – players: the beginning of a name, @ and the exact name, \* for all, #world or #near
- `-s` – Says nothing to the others
- Permission: `soulguard.god`, depends on the arguments

### `/heal [player] [-s]`

Fills health, food and saturation.

- `player` – players: the beginning of a name, @ and the exact name, \* for all, #world or #near
- `-s` – Says nothing to the others
- Permission: `soulguard.heal`, depends on the arguments

### `/slay [player] [-s]`

Kills you or others, also whoever is invincible.

- `player` – players: the beginning of a name, @ and the exact name, \* for all, #world or #near
- `-s` – Says nothing to the others
- Permission: `soulguard.slay`, depends on the arguments

### `/stack`

Puts equal items in your inventory together.

- Also: `/;`
- Permission: `soulguard.stack`
- Only for players in the game

### `/locate [player]`

Points your compass to where a player is now, without a name to the spawn.

- `player` – a player: the beginning of a name or @ and the exact name
- Permission: `soulguard.locate`
- Only for players in the game

## Fire

These, too, exist below `/soulguard`.

### `/stopfire [world]`

Stops fire from spreading in a world, until /allowfire or a restart.

- `world` – a loaded world
- Permission: `soulguard.fire-toggle.stop`

### `/allowfire [world]`

Lets fire spread again.

- `world` – a loaded world
- Permission: `soulguard.fire-toggle.stop`

## Lag

It exists below `/soulguard`, too.

### `/stoplag [confirm] [-c] [-i] [-s]`

In an emergency: removes beings and lying items from all worlds and stops fluids and redstone, until /stoplag -c or a restart.

- Also: `/halt-activity`, `/haltactivity`
- `confirm` – one of: confirm
- `-c` – Lets everything go on
- `-i` – Only tells whether activity is stopped
- `-s` – Says nothing to the others
- Permission: `soulguard.halt-activity`

## SoulGuard itself

### `/soulguard version`

Shows version, build and server.

- Permission: `soulguard.version`, depends on the arguments

### `/soulguard reload`

Reads settings, blacklists, texts and regions again.

- Permission: `soulguard.reload`

### `/soulguard flushstates [player]`

Forgets what is remembered of players and looks afresh what holds around them.

- Also: `/soulguard clearstates`
- `player` – players: the beginning of a name, @ and the exact name, \* for all, #world or #near
- Permission: `soulguard.flushstates`

### `/soulguard running`

Shows what works in the background.

- Also: `/soulguard queue`
- Permission: `soulguard.running`

### `/soulguard report`

Writes a file with versions, plugins, settings and numbers of regions for whoever helps you.

- Permission: `soulguard.report`

### `/soulguard why [player] [action] [-t]`

Explains whether a player may break, use or hurt what is in the crosshairs, and which region decides that.

- `player` – players: the beginning of a name, @ and the exact name, \* for all, #world or #near
- `action` – one of: break, place, use, hurt
- `-t` – Takes the crosshairs of the player named
- Permission: `soulguard.debug`

### `/soulguard debug <action> [player] [-t]`

The earlier names of /soulguard why.

- `action` – one of: testbreak, testplace, testinteract, testdamage
- `player` – players: the beginning of a name, @ and the exact name, \* for all, #world or #near
- `-t` – Takes the crosshairs of the player named
- Permission: `soulguard.debug`

### `/soulguard import [folder] [-w <worlds>] [-n] [-f]`

Takes over regions, flags, settings and blacklists from the folder of WorldGuard, which stays as it is.

- `folder` – a text; put it in quotes if it contains spaces
- `-w` – Which old world is which one here, such as -w old=world (old=new, several with commas; old= leaves a world out)
- `-n` – Only shows what would happen
- `-f` – Adds the missing regions to worlds that have some, and never replaces one
- Permission: `soulguard.import`

## Permissions

Operators have all of them, unless `op-permissions` is false; nobody else has any.

A permission for a command that is about one region holds for all regions. For a single one, put its
name behind it: `soulguard.region.info.inn`, `soulguard.region.info.own.inn` if it shall hold only
for owners of the region, `soulguard.region.info.member.inn` for its members and owners. Whether
`soulguard.*` or `soulguard.region.info.own.*` give everything below depends on the plugin for
permissions.

### Build permissions

With `build-permission-nodes.enable = true` players need a permission for each kind of block, being
and item, whether a region is there or not. Names are those of the game, without `minecraft:`.

| Permission | For |
|---|---|
| `soulguard.build.block.place.<block>` | Placing it. Lava, water and fire are blocks, too: `lava`, `water`, `fire`. |
| `soulguard.build.block.remove.<block>` | Breaking it, or taking it away with a bucket. |
| `soulguard.build.block.interact.<block>` | Clicking a block that reacts, changing it with an item, such as a hoe or bone meal, and stepping on plates and the like. |
| `soulguard.build.entity.place.<type>` | Placing boats, minecarts, armour stands, frames, paintings and the like, and letting a being out of a spawn egg. |
| `soulguard.build.entity.remove.<type>` | Breaking frames, paintings and leash knots. |
| `soulguard.build.entity.interact.<type>` | A right click on it that does something, also getting on. |
| `soulguard.build.entity.damage.<type>` | Hurting it, also with arrows and potions, and hitting boats, minecarts and armour stands. Other players are `player`. |
| `soulguard.build.item.use.<item>` | A right click with an item that is no block, unless it opens or switches what was clicked. |

The last two words can change places: `soulguard.build.block.stone.place` is the same as
`soulguard.build.block.place.stone`. Some deeds are two: lighting a fire needs `item.use.flint_and_steel`
and `block.place.fire`, placing a boat `item.use.oak_boat` and `entity.place.oak_boat`.
`/soulguard why` names the permission that is missing.

| Permission | Default | Allows |
|---|---|---|
| `soulguard.auto-invincible` | operators | God mode from joining on, with the setting `auto-invincible`. |
| `soulguard.build` | operators | With `.block.place.<block>` and the like behind it: placing, breaking, using and hurting where `build-permission-nodes.enable` is true. See [below](#build-permissions). |
| `soulguard.debug` | operators | `/soulguard why`, `/soulguard debug` |
| `soulguard.fire-toggle.stop` | operators | `/stopfire`, `/soulguard stopfire`, `/allowfire`, `/soulguard allowfire` |
| `soulguard.flushstates` | operators | `/soulguard flushstates` |
| `soulguard.god` | operators | `/god`, `/soulguard god`, `/ungod`, `/soulguard ungod` |
| `soulguard.god.other` | operators | `/god` and `/ungod` for other players. |
| `soulguard.god.override-regions` | operators | Keeping god mode where the flag `invincible` or `godmode` is deny. |
| `soulguard.halt-activity` | operators | `/stoplag`, `/soulguard stoplag` |
| `soulguard.heal` | operators | `/heal`, `/soulguard heal` |
| `soulguard.heal.other` | operators | `/heal` for other players. |
| `soulguard.import` | operators | `/soulguard import` |
| `soulguard.locate` | operators | `/locate`, `/soulguard locate` |
| `soulguard.notify` | operators | Hearing who enters and leaves regions with `notify-enter` and `notify-leave`, and what blacklists note with `notify`. |
| `soulguard.override.lighter` | operators | Lighting fires in spite of `ignition.block-lighter`. |
| `soulguard.override.potions` | operators | The potions of `gameplay.block-potions`. |
| `soulguard.region.addmember` | operators | `/region addmember` |
| `soulguard.region.addowner` | operators | `/region addowner` |
| `soulguard.region.bypass.<world>` | operators | Not being held up by the regions of this world. `/rg bypass` switches it off and on. |
| `soulguard.region.claim` | operators | `/region claim` |
| `soulguard.region.define` | operators | `/region define` |
| `soulguard.region.flag` | operators | `/region flag` |
| `soulguard.region.flag.flags` | operators | With `.<flag>.<value>` behind it, such as `soulguard.region.flag.flags.use.deny`, and together with the next one: giving regions only this value of this flag. The value is in lower case, without spaces, dots and commas, and `unset` for taking the flag away. A region's name can follow. Flags that run commands always need it, also for whoever may change all flags of the region; for them `.<flag>` is enough. |
| `soulguard.region.flag.regions` | operators | Changing the flags for which one has the permission above. |
| `soulguard.region.info` | operators | `/region flags`, `/region info` |
| `soulguard.region.list` | operators | `/region list` |
| `soulguard.region.list.own` | operators | `/rg list` for one's own regions. |
| `soulguard.region.load` | operators | `/region load` |
| `soulguard.region.locationoverride` | operators | Places outside of the region for the flags `spawn` and `teleport`, in spite of `regions.location-flags-only-inside-regions`. |
| `soulguard.region.migrateheights` | operators | `/region migrateheights` |
| `soulguard.region.migrateuuid` | operators | `/region migrateuuid` |
| `soulguard.region.redefine` | operators | `/region redefine` |
| `soulguard.region.remove` | operators | `/region remove` |
| `soulguard.region.removemember` | operators | `/region removemember` |
| `soulguard.region.removeowner` | operators | `/region removeowner` |
| `soulguard.region.save` | operators | `/region save` |
| `soulguard.region.select` | operators | `/region select` |
| `soulguard.region.setparent` | operators | `/region setparent` |
| `soulguard.region.setpriority` | operators | `/region setpriority` |
| `soulguard.region.takeback` | operators | `/region takeback` |
| `soulguard.region.teleport` | operators | `/region teleport` |
| `soulguard.region.teleportcenter` | operators | `/rg teleport -c`. |
| `soulguard.region.toggle-bypass` | operators | `/region bypass` |
| `soulguard.region.unlimited` | operators | Claims of any size and number. |
| `soulguard.region.wand` | operators | Asking with the region wand which regions are at a block. |
| `soulguard.reload` | operators | `/soulguard reload` |
| `soulguard.report` | operators | `/soulguard report` |
| `soulguard.running` | operators | `/soulguard running` |
| `soulguard.slay` | operators | `/slay`, `/soulguard slay` |
| `soulguard.slay.other` | operators | `/slay` for other players. |
| `soulguard.stack` | operators | `/stack`, `/soulguard stack` |
| `soulguard.version` | operators | `/soulguard version` |
| `soulguard.worldedit.bypass` | operators | Changing blocks with SoulEdit and other editing tools where the flag `worldedit` is deny. `/rg bypass` switches it off and on as well. |

## Flags

`/rg flag <region> <flag> <value>` sets one, without a value it is taken away. `-g` says for whom it
holds: `all`, `members`, `owners`, `nonmembers` or `nonowners`.

"Members" as the default means: members and owners may do it in a region, everybody outside of
regions.

| Flag | Values | Default | What it is about |
|---|---|---|---|
| `passthrough` | `allow`, `deny` | `deny` | Allow: the region protects nothing, its other flags still work. |
| `nonplayer-protection-domains` | names, with commas | none | Regions with a common name share their things: pistons and water work across their border. |
| `build` | `allow`, `deny` | members | Everything that changes something, at once. |
| `interact` | `allow`, `deny` | members | Using blocks and beings, but not their contents. |
| `block-break` | `allow`, `deny` | members | Breaking blocks. |
| `block-place` | `allow`, `deny` | members | Placing blocks. |
| `use` | `allow`, `deny` | members | Doors, buttons, tables and the like. |
| `damage-animals` | `allow`, `deny` | members | Hurting peaceful beings. |
| `chest-access` | `allow`, `deny` | members | Contents of blocks and vehicles. |
| `ride` | `allow`, `deny` | members | Mounting. |
| `pvp` | `allow`, `deny` | members | Hurting players. |
| `sleep` | `allow`, `deny` | members | Beds, also where they explode. |
| `respawn-anchors` | `allow`, `deny` | members | Respawn anchors, also where they explode. |
| `tnt` | `allow`, `deny` | members | Lighting TNT and what its explosion breaks. |
| `vehicle-place` | `allow`, `deny` | members | Placing boats and minecarts. |
| `vehicle-destroy` | `allow`, `deny` | members | Damaging and breaking boats and minecarts. |
| `lighter` | `allow`, `deny` | members | Flint and steel, fire charge. |
| `block-trampling` | `allow`, `deny` | members | Farmland, turtle and sniffer eggs. |
| `frosted-ice-form` | `allow`, `deny` | members | Ice of the frost walker enchantment. |
| `item-frame-rotation` | `allow`, `deny` | members | Turning items in frames. |
| `firework-damage` | `allow`, `deny` | members | Damage by fireworks. |
| `use-anvil` | `allow`, `deny` | members | Anvils. |
| `use-dripleaf` | `allow`, `deny` | members | Tilting big dripleaves. |
| `wind-charge-burst` | `allow`, `deny` | members | What the burst of a thrown wind charge moves. |
| `creeper-explosion` | `allow`, `deny` | `allow` | Explosions of creepers. |
| `enderdragon-block-damage` | `allow`, `deny` | `allow` | The dragon breaking blocks. |
| `ghast-fireball` | `allow`, `deny` | `allow` | Fireballs of ghasts and wither skulls. |
| `wither-damage` | `allow`, `deny` | `allow` | The explosion of the wither itself and the blocks it breaks. |
| `breeze-charge-explosion` | `allow`, `deny` | `allow` | Wind charges of breezes. |
| `other-explosion` | `allow`, `deny` | `allow` | All other explosions, those of plugins too. |
| `fire-spread` | `allow`, `deny` | `allow` | Fire spreading and burning blocks away. Only with `regions.high-frequency-flags`. |
| `enderman-grief` | `allow`, `deny` | `allow` | Endermen taking and placing blocks. |
| `snowman-trails` | `allow`, `deny` | `allow` | The snow behind snow golems. |
| `ravager-grief` | `allow`, `deny` | `allow` | Ravagers breaking blocks. |
| `mob-damage` | `allow`, `deny` | `allow` | Mobs hurting players. |
| `mob-spawning` | `allow`, `deny` | `allow` | Any new mob. |
| `deny-spawn` | types of beings, with commas | none | Types of beings that do not appear. |
| `entity-painting-destroy` | `allow`, `deny` | `allow` | Mobs and things breaking paintings. |
| `entity-item-frame-destroy` | `allow`, `deny` | `allow` | Mobs and things breaking item frames. |
| `lava-fire` | `allow`, `deny` | `allow` | Lava lighting fires. Only with `regions.high-frequency-flags`. |
| `lightning` | `allow`, `deny` | `allow` | Lightning. |
| `water-flow` | `allow`, `deny` | `allow` | Water flowing here. Only with `regions.high-frequency-flags`. |
| `lava-flow` | `allow`, `deny` | `allow` | Lava flowing here. Only with `regions.high-frequency-flags`. |
| `lava-harden` | `allow`, `deny` | `allow` | Stone that lava becomes. |
| `snow-fall` | `allow`, `deny` | `allow` | Layers of snow forming. |
| `snow-melt` | `allow`, `deny` | `allow` | Layers of snow melting. |
| `ice-form` | `allow`, `deny` | `allow` | Ice forming. |
| `ice-melt` | `allow`, `deny` | `allow` | Ice melting. |
| `frosted-ice-melt` | `allow`, `deny` | `allow` | Ice of the frost walker enchantment melting. |
| `mushroom-growth` | `allow`, `deny` | `allow` | Mushrooms spreading. |
| `leaf-decay` | `allow`, `deny` | `allow` | Leaves without a tree. |
| `grass-growth` | `allow`, `deny` | `allow` | Grass spreading. |
| `mycelium-spread` | `allow`, `deny` | `allow` | Mycelium spreading. |
| `vine-growth` | `allow`, `deny` | `allow` | Vines of all kinds and kelp. |
| `rock-growth` | `allow`, `deny` | `allow` | Dripstone and budding amethyst. |
| `sculk-growth` | `allow`, `deny` | `allow` | Sculk and what grows from it. |
| `crop-growth` | `allow`, `deny` | `allow` | Crops, stems, sugar cane, cactus, bamboo, berries, cocoa, nether wart. |
| `soil-dry` | `allow`, `deny` | `allow` | Farmland turning to dirt because it is dry. |
| `moisture-change` | `allow`, `deny` | `allow` | Any change of farmland's moisture. |
| `coral-fade` | `allow`, `deny` | `allow` | Coral dying without water. |
| `copper-fade` | `allow`, `deny` | `allow` | Copper weathering. |
| `entry` | `allow`, `deny` | `allow` | Coming in by any means. Holds for `nonmembers` unless `-g` says otherwise. |
| `exit` | `allow`, `deny` | `allow` | Going out by any means. Holds for `nonmembers` unless `-g` says otherwise. |
| `exit-via-teleport` | `allow`, `deny` | `allow` | Whether a teleport out works although `exit` says no. |
| `exit-override` | `true`, `false` | `false` | Whether one may come here from a region that lets nobody out. |
| `entry-deny-message` | a text | SoulGuard's text | What is said to whoever may not enter. |
| `exit-deny-message` | a text | SoulGuard's text | What is said to whoever may not leave. |
| `notify-enter` | `true`, `false` | `false` | Tells the staff who enters. |
| `notify-leave` | `true`, `false` | `false` | Tells the staff who leaves. |
| `greeting` | a text | none | Chat line on entering. |
| `farewell` | a text | none | Chat line on leaving. |
| `greeting-title` | a text | none | Title on entering. |
| `farewell-title` | a text | none | Title on leaving. |
| `enderpearl` | `allow`, `deny` | `allow` | Ender pearls, asked at both ends. |
| `chorus-fruit-teleport` | `allow`, `deny` | `allow` | Chorus fruit, asked at both ends. |
| `teleport` | `here`, or `x,y,z` | none | Where `/rg teleport` leads. |
| `spawn` | `here`, or `x,y,z` | none | Where players reappear after dying here. Holds for `members` unless `-g` says otherwise. |
| `teleport-message` | a text | SoulGuard's text | What is said after `/rg teleport`. |
| `item-pickup` | `allow`, `deny` | `allow` | Picking items up. |
| `item-drop` | `allow`, `deny` | `allow` | Dropping items. |
| `exp-drops` | `allow`, `deny` | `allow` | Experience from anything. With `deny` a grindstone still takes the enchantment, without experience for it. |
| `deny-message` | a text | SoulGuard's text | What is said when something is refused. `%what%` in it is what, in the reader's language. |
| `invincible` | `allow`, `deny` | none | Allow: no damage of any kind. Deny: takes `/god` away. |
| `fall-damage` | `allow`, `deny` | `allow` | Damage by falling. |
| `game-mode` | a game mode | none | The game mode while inside. |
| `time-lock` | `0` to `24000`, or `+n` and `-n` from the world's time | none | The time players see, fixed or relative to the world's. |
| `weather-lock` | `clear`, `rain` | none | The weather players see. |
| `natural-health-regen` | `allow`, `deny` | `allow` | Healing by a full food bar. |
| `natural-hunger-drain` | `allow`, `deny` | `allow` | Getting hungry. |
| `heal-delay` | a whole number | `0` | Seconds between two steps of healing, 0 for none. |
| `heal-amount` | a whole number | `0` | Half hearts per step; negative hurts. |
| `heal-min-health` | a number | `0` | A step hurts down to this health. |
| `heal-max-health` | a number | none | A step heals up to this health, by default the player's maximum. |
| `feed-delay` | a whole number | `0` | Seconds between two steps of feeding, 0 for none. |
| `feed-amount` | a whole number | `0` | Food per step; negative makes hungry. |
| `feed-min-hunger` | a whole number | `0` | A step takes food down to this. |
| `feed-max-hunger` | a whole number | `20` | A step feeds up to this. |
| `blocked-cmds` | commands, with commas | none | Commands that do not work here. |
| `allowed-cmds` | commands, with commas | none | The only commands that work here. |
| `pistons` | `allow`, `deny` | `allow` | Pistons that work in the region or into it. |
| `send-chat` | `allow`, `deny` | `allow` | Sending chat messages. |
| `receive-chat` | `allow`, `deny` | `allow` | Getting chat messages. |
| `potion-splash` | `allow`, `deny` | `allow` | Splash and lingering potions. |
| `villager-trade` | `allow`, `deny` | `allow` | Trading with villagers and wandering traders. |
| `enderchest-access` | `allow`, `deny` | `allow` | Opening ender chests. |
| `frostwalker` | `allow`, `deny` | `allow` | Ice below boots with frost walker. |
| `nether-portals` | `allow`, `deny` | `allow` | Lighting nether portals. |
| `chunk-unload` | `allow`, `deny` | `allow` | Whether the chunks of the region may be unloaded; deny keeps them loaded as long as the server runs. |
| `item-durability` | `allow`, `deny` | `allow` | Wear of tools, weapons and armour. |
| `lightning-damage` | `allow`, `deny` | `allow` | Damage to players by lightning. |
| `keep-inventory` | `true`, `false` | none | True: whoever dies here keeps their items. False: they drop, whatever the game rule says. |
| `keep-exp` | `true`, `false` | none | The same for experience. |
| `godmode` | `allow`, `deny` | none | Allow: no damage of any kind. Deny: takes `/god` away. |
| `teleport-on-entry` | `here`, `x,y,z` or `world,x,y,z` | none | Where whoever enters is teleported. |
| `teleport-on-exit` | `here`, `x,y,z` or `world,x,y,z` | none | Where whoever leaves is teleported. |
| `join-location` | `here`, `x,y,z` or `world,x,y,z` | none | Where whoever joins the server in here appears. |
| `respawn-location` | `here`, `x,y,z` or `world,x,y,z` | none | Where whoever dies here comes back to life, unless `spawn` holds for them. |
| `command-on-entry` | commands, with commas; one with a comma in it in double quotes | none | Commands whoever enters runs, with their own permissions. |
| `command-on-exit` | commands, with commas; one with a comma in it in double quotes | none | Commands whoever leaves runs, with their own permissions. |
| `console-command-on-entry` | commands, with commas; one with a comma in it in double quotes | none | Commands the console runs when somebody enters. |
| `console-command-on-exit` | commands, with commas; one with a comma in it in double quotes | none | Commands the console runs when somebody leaves. |
| `console-command-repeat` | `<seconds> <command>`, several with commas between them | none | Commands the console runs every so many seconds for whoever is inside. |
| `console-command-timer` | `<seconds> <command>`, several with commas between them | none | The same, but the time starts afresh whenever somebody comes in. |
| `entry-min-level` | `<number> XP`, or `<number> %placeholder%` | none | The level of experience one needs to enter, or the number a placeholder has to have. |
| `entry-max-level` | `<number> XP`, or `<number> %placeholder%` | none | The highest level of experience with which one may enter, or the highest number of a placeholder. |
| `entry-permission` | a permission | none | The permission one needs to enter. |
| `entry-deny-permission` | a permission | none | The permission that keeps one out, unless `entry-permission` is set as well. |
| `player-count-limit` | a whole number from 0 on | none | How many players may be inside before nobody else gets in; 0 for any number. |
| `play-sounds` | `<sound> <ticks> [source] [volume] [pitch]`, several with commas between them; `-1` plays it once | none | Sounds for whoever is inside. |
| `fly` | `allow`, `deny` | none | Allow: whoever is inside can fly. Deny: they cannot, whoever lets them otherwise. |
| `walk-speed` | a number | none | How fast one walks inside; the game's own speed is 0.2. |
| `fly-speed` | a number | none | How fast one flies inside; the game's own speed is 0.1. |
| `glide` | `allow`, `deny`, `force` | none | Deny: elytra do not work. Force: whoever is in the air glides, without elytra too. |
| `chat-prefix` | a text | none | Stands before the chat lines of whoever is inside, before their name. |
| `chat-suffix` | a text | none | Stands behind them. |
| `give-effects` | `<effect> [strength] [particles]`, several with commas between them; strength 0 is level I | none | Status effects one has while inside. |
| `blocked-effects` | status effects, with commas | none | Status effects that do not work inside. |
| `allow-block-place` | blocks and tags such as `#logs`, with commas | none | Blocks players may place although `build` or `block-place` say no. |
| `deny-block-place` | blocks and tags such as `#logs`, with commas | none | Blocks nobody may place, members included. |
| `allow-block-break` | blocks and tags such as `#logs`, with commas | none | Blocks players may break although `build` or `block-break` say no. |
| `deny-block-break` | blocks and tags such as `#logs`, with commas | none | Blocks nobody may break, members included. |
| `deny-mobspawn` | types of beings, `ALL`, `ALL_HOSTILE`, `ALL_NEUTRAL` or `ALL_PEACEFUL`, with commas | none | Beings that do not appear. |
| `deny-item-drops` | items and tags such as `#swords`, with commas | none | Items that cannot be dropped. |
| `deny-item-pickup` | items and tags such as `#swords`, with commas | none | Items that cannot be picked up. |
| `disable-completely` | `MACE`, `FIREWORK_ROCKET`, `WIND_CHARGE`, `TOTEM_OF_UNDYING`, `TRIDENT`, `GOAT_HORN`, `SPEAR` for all spears or a single one such as `IRON_SPEAR`, with commas | none | Items that do nothing: no use, no hit, no throw, no saving from death. |
| `disable-throw` | `EGG`, `SNOWBALL`, `ENDER_PEARL`, `EXPERIENCE_BOTTLE`, with commas | none | Items that cannot be thrown. |
| `permit-workbenches` | `ALL`, `ANVIL`, `CARTOGRAPHY`, `CRAFT`, `ENDER`, `GRINDSTONE`, `LOOM`, `SMITHING`, `STONECUTTER`, with commas | none | Workstations that do **not** open, in spite of its name. |
| `inventory-craft` | `allow`, `deny` | `allow` | Crafting in the inventory. |
| `chambered-enderpearl` | `allow`, `deny` | `allow` | Deny: ender pearls thrown before entering vanish on entering. |
| `worldedit` | `allow`, `deny` | `allow` | Deny: SoulEdit and other editing tools change nothing here, for members either. |
| `hide-players` | `true`, `false` | none | True: nobody else sees whoever is inside, not even in the list of players. |
| `disable-collision` | `true`, `false` | none | True: players inside do not push each other, and nothing else pushes them. |

## Settings

They are in `plugins/soulguard/config.toml`; `/soulguard reload` reads them again. What differs in
one world goes into `plugins/soulguard/worlds/<world>/config.toml`, under the same names.

SoulGuard's settings. A wrong value is reported with its line, and its default stays in force. They hold for all worlds. What differs in one world goes into worlds/\<world>/config.toml below this folder, under the same names; everything that is not there stays as it is here.

| Setting | Default | What it does |
|---|---|---|
| `op-permissions` | `true` | Whether operators have all permissions of SoulGuard as long as a plugin for permissions says nothing about them. Only here, not for single worlds. **Counts after a restart.** |
| `use-particle-effects` | `true` | Whether a player sees a little smoke at the block or being that was refused to them. |
| `auto-invincible` | `false` | Only here, not for single worlds. Whether everybody with the permission soulguard.auto-invincible has god mode from joining on. |
| `auto-invincible-group` | `false` | Only here, not for single worlds. The same for everybody in the group wg-invincible. |
| `use-player-move-event` | `true` | Whether SoulGuard follows players at all. false: no entry and exit, no greetings, titles, game modes, healing, time or weather of regions. Only here, not for single worlds. |
| `use-player-teleports` | `true` | Whether the flags entry and exit, and those for ender pearls and chorus fruits, also hold for teleports to this world. |
| `auto-no-drowning-group` | `false` | Whether everybody in the group wg-amphibious breathes under water. Only here, not for single worlds. |
| `host-keys` | `{}` | Which address somebody has to join with, by name or UUID; from any other one they are sent away. For admins, so that nobody gets far with a stolen account: host-keys = { "069a79f4-44e9-4726-a5be-fca90e38aaf5" = "secret.example.com" } UUIDs are safer, since names change hands. The port does not count. Behind a proxy it is the address the proxy passes on, with an SRV record the one it leads to. Only here, not for single worlds. |

### `[security]`

Only here, not for single worlds.

| Setting | Default | What it does |
|---|---|---|
| `deop-everyone-on-join` | `false` | Whether everybody who joins loses the rights of an operator. In the WASM build only with /wasm grant soulguard server.access. |
| `block-in-game-op-command` | `false` | Whether players cannot make anybody an operator with /op. The console still can. In the WASM build only with /wasm grant soulguard commands.watch. |

### `[refusals]`

How a player learns that something was refused. The text itself is in the language files, for single regions in the flag deny-message.

| Setting | Default | What it does |
|---|---|---|
| `show` | `"chat"` | Where the text stands: "chat", "action-bar" (above the hotbar) or "nowhere". |
| `repeat-after-ms` | `500` | After how many thousandths of a second a player is told again at the earliest. 0: every time. Unit: ms. |
| `repeat-entry-after-ms` | `2000` | The same for whoever keeps walking against a region they may not enter or leave. Unit: ms. |

### `[protection]`

| Setting | Default | What it does |
|---|---|---|
| `item-durability` | `true` | Whether tools, weapons and armour of players wear out. |
| `disable-xp-orb-drops` | `false` | Whether nothing gives experience any more: no being, block, furnace, grindstone, bottle, catch, breeding or trade. A grindstone takes the enchantment all the same. |
| `use-max-priority-association` | `false` | Where regions overlap, only those with the highest priority there say who is a member. Advisable for plots in a town, whose people shall not count as members of the plots. |

### `[event-handling]`

| Setting | Default | What it does |
|---|---|---|
| `interaction-whitelist` | `[]` | Blocks and beings everybody may use everywhere, such as ["ender_chest", "oak_boat"]. Breaking and placing them stays protected, and so does changing them with a tool. |
| `ignore-hopper-item-move-events` | `false` | Whether hoppers, hopper minecarts, droppers and crafters may move items over the border of a region. Not asking for each item saves time on servers with very many hoppers. |
| `break-hoppers-on-denied-move` | `true` | Whether a hopper that may not move an item breaks and drops what it holds. Otherwise it goes on trying, 2.5 times a second. |

### `[gameplay]`

| Setting | Default | What it does |
|---|---|---|
| `block-potions` | `[]` | Effects nobody can drink, throw or shoot, such as ["invisibility", "instant_damage"]. Potions and arrows that have one of them do not work. Whoever has soulguard.override.potions may use them all the same. |
| `block-potions-overly-reliably` | `false` | Whether somebody who holds a potion with such an effect cannot use one of the same kind in the other hand either. |
| `disable-conduit-effects` | `false` | Whether conduits have no effect. |

### `[default]`

| Setting | Default | What it does |
|---|---|---|
| `pumpkin-scuba` | `false` | Whether a carved pumpkin on the head lets breathe under water. |
| `disable-health-regain` | `false` | Whether players do not heal by themselves, neither with a full stomach nor in peaceful worlds. |

### `[physics]`

| Setting | Default | What it does |
|---|---|---|
| `no-physics-gravel` | `false` | Whether gravel stays where it is instead of falling. |
| `no-physics-sand` | `false` | The same for sand and red sand. |
| `vine-like-rope-ladders` | `false` | Whether ladders hold without a wall as long as the topmost of them has one. |
| `allow-portal-anywhere` | `false` | Whether the blocks of a nether portal stay where they have no frame. |
| `disable-water-damage-blocks` | `[]` | Blocks water does not wash away, such as ["redstone_wire", "torch"]. |

### `[ignition]`

| Setting | Default | What it does |
|---|---|---|
| `block-lighter` | `false` | Whether flint and steel and fire charges light nothing. Whoever has soulguard.override.lighter may use them all the same. |
| `block-tnt` | `false` | Whether TNT, also in minecarts, vanishes without exploding. |
| `block-tnt-block-damage` | `false` | Whether TNT explodes without breaking blocks. |

### `[fire]`

| Setting | Default | What it does |
|---|---|---|
| `disable-lava-fire-spread` | `false` | Whether lava lights nothing. |
| `disable-all-fire-spread` | `false` | Whether fire neither spreads nor burns blocks away. |
| `disable-fire-spread-blocks` | `[]` | Blocks that do not burn away, such as ["oak_planks", "bookshelf"]. |
| `lava-spread-blocks` | `[]` | If a block is named here, lava flows only over the ones named here. |

### `[mobs]`

What mobs do in the whole world. In single regions flags do the same.

| Setting | Default | What it does |
|---|---|---|
| `block-creeper-explosions` | `false` | Whether creepers do not explode. |
| `block-creeper-block-damage` | `false` | Whether creepers explode without breaking blocks. |
| `block-wither-explosions` | `false` | Whether a wither does not explode when it appears. |
| `block-wither-block-damage` | `false` | Whether a wither breaks no blocks, neither when it explodes nor when it flies through them. |
| `block-wither-skull-explosions` | `false` | Whether the skulls of a wither do not explode. |
| `block-wither-skull-block-damage` | `false` | Whether they explode without breaking blocks. |
| `block-fireball-explosions` | `false` | Whether the fireballs of ghasts do not explode. |
| `block-fireball-block-damage` | `false` | Whether they explode without breaking blocks. |
| `block-enderdragon-block-damage` | `false` | Whether the ender dragon breaks no blocks where it flies. |
| `block-enderdragon-portal-creation` | `false` | Whether the way out of the End stays closed when the ender dragon dies. |
| `block-windcharge-explosions` | `false` | Whether wind charges do not burst. |
| `block-other-explosions` | `false` | Whether nothing else explodes either: beds, respawn anchors, end crystals and what other plugins let explode. |
| `disable-enderman-griefing` | `false` | Whether endermen neither take blocks nor put them down. |
| `disable-snowman-trails` | `false` | Whether snow golems leave no snow behind. |
| `block-painting-destroy` | `false` | Whether mobs and explosions leave paintings alone. |
| `block-item-frame-destroy` | `false` | The same for item frames and what is in them. |
| `block-armor-stand-destroy` | `false` | The same for armour stands. |
| `block-zombie-door-destruction` | `false` | Whether zombies and others do not break doors. |
| `block-vehicle-entry` | `false` | Whether mobs do not get into boats and minecarts. |
| `block-creature-spawn` | `[]` | Types of beings that do not appear, such as ["phantom", "wandering_trader"]. |
| `block-plugin-spawning` | `true` | Whether this list and the flags mob-spawning and deny-spawn also hold for beings that commands and other plugins make. |
| `allow-tamed-spawns` | `true` | Whether tame beings may appear all the same. |
| `block-above-ground-slimes` | `false` | Whether slimes appear by themselves only below a height of 60. |
| `anti-wolf-dumbness` | `false` | Whether lava, fire, falling, cactus and being stuck in blocks do not hurt tame wolves. |

### `[player-damage]`

What does not hurt players in the whole world, and what follows.

| Setting | Default | What it does |
|---|---|---|
| `disable-fall-damage` | `false` | Whether falling does not hurt. |
| `disable-lava-damage` | `false` | Whether lava does not hurt. |
| `disable-fire-damage` | `false` | Whether fire, campfires and burning do not hurt. |
| `disable-lightning-damage` | `false` | Whether lightning does not hurt. |
| `disable-drowning-damage` | `false` | Whether players do not drown. |
| `disable-suffocation-damage` | `false` | Whether being stuck in blocks does not hurt. |
| `disable-contact-damage` | `false` | Whether cactus, berry bushes and dripstone do not hurt. |
| `disable-void-damage` | `false` | Whether the void does not hurt. |
| `disable-explosion-damage` | `false` | Whether explosions do not hurt. |
| `disable-mob-damage` | `false` | Whether mobs do not hurt. |
| `disable-death-messages` | `false` | Whether nobody reads in the chat how somebody died. |
| `teleport-on-suffocation` | `false` | Whether somebody who is stuck in blocks is put on the nearest free place above. |
| `teleport-on-void-falling` | `false` | Whether somebody who falls into the void is put on the highest safe place above it, or at the spawn of the world if there is none. |
| `reset-fall-on-void-teleport` | `false` | Whether their fall ends with that, so that the next step does not hurt. |

### `[crops]`

Farmland that becomes dirt, or eggs that break, when somebody walks or falls on them.

| Setting | Default | What it does |
|---|---|---|
| `disable-creature-trampling` | `false` | Whether animals and monsters do no harm to it. |
| `disable-player-trampling` | `false` | Whether players do no harm to it. |

### `[turtle-egg]`

Farmland that becomes dirt, or eggs that break, when somebody walks or falls on them.

| Setting | Default | What it does |
|---|---|---|
| `disable-creature-trampling` | `false` | Whether animals and monsters do no harm to it. |
| `disable-player-trampling` | `false` | Whether players do no harm to it. |

### `[sniffer-egg]`

Farmland that becomes dirt, or eggs that break, when somebody walks or falls on them.

| Setting | Default | What it does |
|---|---|---|
| `disable-creature-trampling` | `false` | Whether animals and monsters do no harm to it. |
| `disable-player-trampling` | `false` | Whether players do no harm to it. |

### `[weather]`

| Setting | Default | What it does |
|---|---|---|
| `prevent-lightning-strike-blocks` | `[]` | Blocks lightning does not strike, such as ["oak_log", "lightning_rod"]. |
| `disable-lightning-strike-fire` | `false` | Whether lightning lights no fire. |
| `disable-thunderstorm` | `false` | Whether there are no thunderstorms. It can still rain. |
| `disable-weather` | `false` | Whether it neither rains nor thunders. |
| `disable-pig-zombification` | `false` | Whether pigs struck by lightning stay pigs. |
| `disable-villager-witchification` | `false` | Whether villagers struck by lightning stay villagers. |
| `disable-powered-creepers` | `false` | Whether creepers struck by lightning are not charged. |
| `always-raining` | `false` | Whether it always rains. Where there is no weather, this does nothing. |
| `always-thundering` | `false` | Whether there is always a thunderstorm. Where there are none, this does nothing. |

### `[dynamics]`

What does not happen by itself in the whole world. In single regions flags do the same.

| Setting | Default | What it does |
|---|---|---|
| `disable-mushroom-spread` | `false` | Whether mushrooms do not spread. |
| `disable-ice-melting` | `false` | Whether ice does not melt. |
| `disable-snow-melting` | `false` | Whether layers of snow do not melt. |
| `disable-snow-formation` | `false` | Whether no snow settles when it snows. |
| `disable-ice-formation` | `false` | Whether water does not freeze. |
| `disable-leaf-decay` | `false` | Whether leaves without a tree stay. |
| `disable-grass-growth` | `false` | Whether grass does not spread. |
| `disable-mycelium-spread` | `false` | Whether mycelium does not spread. |
| `disable-vine-growth` | `false` | Whether vines of all kinds and kelp do not grow. |
| `disable-rock-growth` | `false` | Whether dripstone, icicles and amethyst do not grow. |
| `disable-sculk-growth` | `false` | Whether sculk does not spread. |
| `disable-crop-growth` | `false` | Whether crops, stems, sugar cane, cactus, bamboo, berries, cocoa, nether wart and chorus do not grow. |
| `disable-soil-dehydration` | `false` | Whether dry farmland does not become dirt. |
| `disable-lava-harden` | `false` | Whether water and lava make no stone. |
| `disable-soil-moisture-change` | `false` | Whether farmland becomes neither wetter nor drier. |
| `disable-coral-block-fade` | `false` | Whether coral survives without water. |
| `disable-copper-block-fade` | `false` | Whether copper does not weather. |
| `snow-fall-blocks` | `[]` | If a block is named here, snow settles only on the ones named here. |

### `[blacklist]`

The file blacklist.txt in worlds/\<world> names blocks and items nobody may use there, or whose use is noted. Without the file nothing here does anything.

| Setting | Default | What it does |
|---|---|---|
| `use-as-whitelist` | `false` | Whether the file is a whitelist: whatever has no action "allow" there is refused. |
| `repeat-after-ms` | `3000` | After how many thousandths of a second the actions log and notify name the same deed of a player again at the earliest. What happens in between is counted. 0: every time. Unit: ms. |

### `[blacklist.logging.console]`

| Setting | Default | What it does |
|---|---|---|
| `enable` | `true` | Whether to the console. |

### `[blacklist.logging.file]`

| Setting | Default | What it does |
|---|---|---|
| `enable` | `false` | Whether to files. |
| `path` | `"logs/%Y-%m-%d.log"` | Which file, from this folder on. %Y is the year, %m the month, %d the day, %W the week, %H the hour, %h the same up to 12, %i the minute, %s the second, %u the player and %% the sign %. |
| `max-size-mb` | `100` | How large a file can get, in MB. A full one is kept as \<file>.old in place of an earlier one. 0: any size. Unit: MB. |

### `[build-permission-nodes]`

Permissions for everything players place, break, use and hurt, whether a region is there or not, such as soulguard.build.block.place.stone. Which there are is in docs/reference.md.

| Setting | Default | What it does |
|---|---|---|
| `enable` | `false` | Whether players need them. Operators have all of them. |
| `deny-message` | `""` | What somebody reads who lacks one. It can have colours such as &e, and %what%, %name% and %world%. "": SoulGuard's own text, which names the block, being or item. |
| `keep-answers-ms` | `3000` | For how many thousandths of a second the answer for a player is kept. A change in a plugin for permissions counts at once if the plugin tells of it, otherwise after this at the latest. 0: it is asked for every time. Unit: ms. |

### `[regions]`

| Setting | Default | What it does |
|---|---|---|
| `enable` | `true` | Whether there are regions. false: none are read and everything they could forbid is permitted. The files stay as they are. |
| `wand` | `"minecraft:leather"` | The item with which a right click on a block tells which regions are there. It needs the permission soulguard.region.wand. "air": none. |
| `disable-bypass-by-default` | `false` | Whether regions also hold up those who have the permission to pass them, such as operators, until they type /rg bypass. Only here, not for single worlds. |
| `announce-bypass-status` | `false` | Whether those who may pass regions are told on joining if regions hold them up. Only here, not for single worlds. |
| `high-frequency-flags` | `false` | Whether the flags fire-spread, lava-fire, water-flow and lava-flow work. Asking for them at each step of fire and fluids costs time as soon as a region has one of them. |
| `protect-against-liquid-flow` | `false` | Whether water and lava flow into a region only from places that belong to it, as with pistons. Works only together with high-frequency-flags. |
| `explosion-flags-block-entity-damage` | `true` | Whether the flag of an explosion also protects beings and things, such as minecarts and armour stands, where it is deny. |
| `invincibility-removes-mobs` | `false` | Whether a mob that attacks somebody who cannot be hurt because of the flag invincible disappears. |
| `use-entity-origin` | `false` | Whether mobs belong to the regions of the place where they came into the world. Otherwise it is the place where they are, so one that walks into a region counts as a member. |
| `nether-portal-protection` | `true` | Whether nobody comes through a nether portal who would make a new one where they may not build. |
| `edits-only-inside-regions` | `"off"` | Whether players change blocks with SoulEdit and other editing tools only inside regions: "off" (also where no region is), "member" (only in regions they are a member or an owner of) or "owner" (only in their own). What they do by hand stays as it is. |
| `location-flags-only-inside-regions` | `false` | Whether the places of the flags spawn and teleport must lie in their region. Whoever has soulguard.region.locationoverride may set others all the same. |
| `cancel-chat-without-recipients` | `true` | Whether a chat message that nobody is left to receive, because of the flag receive-chat, is not sent at all. Otherwise the console and other plugins still get it. |
| `titles-always-use-default-times` | `true` | Whether the titles of regions stay as long as the game shows titles by itself. Otherwise they keep the times another plugin has set last. |
| `max-claim-volume` | `30000` | How many blocks a region can have that a player makes with /rg claim. Whoever has soulguard.region.unlimited needs to heed neither this nor the number of regions. Unit: blocks. |
| `claim-only-inside-existing-regions` | `false` | Whether /rg claim works only where it touches a region the player owns already. |
| `max-region-count-per-player` | `{ default = 7 }` | How many regions a player can own in a world and still claim another one, by permission group. Of several groups the largest number counts, "default" for those in none of them. |
| `set-parent-on-claim` | `""` | The region that becomes the parent of each claimed one, "" for none. If it does not exist, nobody can claim. |
| `new-world-starts-empty` | `false` | Whether another world that is loaded under a known name begins without regions, such as one that was deleted and made anew. Those of the old one are put aside then, and are back once it is; /rg takeback brings them back, too. Otherwise regions go by the name of the world. |

### `[regions.uuid-migration]`

Only here, not for single worlds. Owners and members that regions name by name instead of UUID, such as those from old files.

| Setting | Default | What it does |
|---|---|---|
| `perform-on-next-start` | `false` | Whether the next start replaces the names by UUIDs, as /rg migrateuuid does. Is false again afterwards. |
| `keep-names-that-lack-uuids` | `true` | Whether names stay that no player has. Otherwise they are removed. |

### `[strict]`

What is allowed by default, as admins know it from elsewhere, although it gets around regions.

| Setting | Default | What it does |
|---|---|---|
| `double-chests` | `false` | Whether a chest beside one in a region is asked there as well, since both become a double chest. Whoever breaks the half outside takes what is in it. The same for breaking a half. |
| `spawn-eggs-on-fluids` | `false` | Whether a spawn egg aimed at water or lava needs the right to build there, as elsewhere. |
| `trading` | `false` | Whether trading with villagers asks the flag interact. |
| `sponges` | `false` | Whether a sponge soaks up water only where the place it lies at may break blocks. What it may not take stays. |
| `hoppers-taking-items` | `false` | Whether hoppers and hopper minecarts take up items lying around only where the place they stand at may open containers. |
| `copper-golems` | `false` | Whether a copper golem carries items like a hopper that stands where the golem was built. |
| `jukeboxes` | `false` | Whether a jukebox swaps its disc with the chest above it only where the place it stands at may open containers. |
| `dragon-eggs` | `false` | Whether a dragon egg somebody has touched jumps only to where the place it lay at may place blocks. |
| `spreading` | `false` | Whether grass, mycelium, vines, mushrooms, sculk, melons and pumpkins stay on their side of a border: a region takes only what comes from a place that belongs to it. |
| `lighting-creepers` | `false` | Whether lighting a creeper is asked like lighting a fire: the flag lighter. |
| `pushing-vehicles` | `false` | Whether walking into a boat or minecart moves it only if one may ride it: the flags interact and ride. |
| `explosions` | `false` | Whether the flags tnt and wind-charge-burst, where they refuse, also keep an explosion from hurting and pushing anybody, and the flags of other explosions from pushing players in creative mode. Otherwise they are about blocks alone. Also whether the wind of breezes and the gust of a mace open doors and pull levers only for those who may use them. |
| `limit-added-owners` | `false` | Whether /rg addowner refuses players who own as many regions as they could claim with regions.max-region-count-per-player. Otherwise others can give them any number. |

### `[extra-flags]`

Only here, not for single worlds. The flags many servers know from an add-on, such as villager-trade and godmode; docs/extra-flags.md describes them.

| Setting | Default | What it does |
|---|---|---|
| `switched-off` | `["hide-players", "console-command-repeat", "console-command-timer"]` | These flags do nothing. They can still be set, and regions keep them. Any of the extra flags may stand here. |
| `teleport-on-exit-ignores-teleports` | `true` | Whether teleport-on-exit leaves whoever is teleported out of the region or comes back to life elsewhere where they are. |
| `check-order` | `"allow-first"` | What counts for a block that both allow-block-place and deny-block-place name, or both allow-block-break and deny-block-break: "allow-first" permits it, "deny-first" refuses it. |
| `allow-block-place-needs-membership` | `false` | Whether allow-block-place helps only owners and members of the region. |
| `allow-block-break-needs-membership` | `false` | Whether allow-block-break helps only owners and members of the region. |
| `waterlogged-check` | `"both"` | Which name these four flags look for where a block stands in water or takes it in from a bucket: "host" (the block), "liquid" (water) or "both" (one of them is enough). |
| `permit-workbenches-also-placing` | `false` | Whether the workstations permit-workbenches forbids cannot be placed there either. |
| `permit-all-includes-enderchest` | `false` | Whether ALL in permit-workbenches means ender chests as well. |
| `nether-portals-also-using` | `false` | Whether nobody and nothing goes through nether portals either where nether-portals is deny. Otherwise that only stops new ones. |
| `max-kept-chunks` | `1024` | How many chunks of a world regions with chunk-unload deny keep loaded at most. A region that would go beyond that is not kept at all; those with the highest priority come first. 0: no limit but the memory of the server, up to 1000000. Unit: chunks. |
| `chat-texts-around-lines` | `true` | Whether chat-prefix and chat-suffix stand around the chat lines by themselves. Set it to false if your chat plugin puts them into its line with the placeholders %soulguard_flag_chat-prefix% and %soulguard_flag_chat-suffix%; they would be there twice. |
| `godmode-returns` | `false` | Whether somebody who had god mode gets it back on leaving regions where godmode is deny. |

### `[api]`

Only here, not for single worlds. What other plugins may do through the functions SoulGuard offers them. There are no orders so far, so max-open-orders limits nothing yet.

| Setting | Default | What it does |
|---|---|---|
| `enabled` | `true` | Whether other plugins may use the functions of this one, and add things to it. Without them it still answers whether something is allowed, fills in placeholders and tells its events. |
| `denied-plugins` | `[]` | The ids of plugins that may not, each in quotes. |
| `max-open-orders` | `64` | How many orders of one plugin may wait or run at a time. An order is what takes longer than a moment. |
| `log-changes` | `false` | Whether each change another plugin makes is a line in the log. |
| `commands-from-sandbox` | `false` | Whether plugins in the sandbox (WASM) may give regions the flags that run commands, such as console-command-on-entry. Allowed to change regions, they could type anything on the console that way. |

### `[messages]`

Only here, not for single worlds.

| Setting | Default | What it does |
|---|---|---|
| `prefix` | `"SoulGuard"` | The name in front of messages to players; its colours are in the section "colors". Or a whole beginning with colours of its own, such as "\<gold>Name\</gold> \<gray>:". "": none. |
| `default-language` | `"en_us"` | What players read whose own language has no texts, as its file is called: "de". |

### `[colors]`

Only here, not for single worlds. The colours of messages. Each is black, dark_blue, dark_green, dark_aqua, dark_red, dark_purple, gold, gray, dark_gray, blue, green, aqua, red, light_purple, yellow, white, any other as "#ffaa00", or "none" for the colour of the text around it. With " bold" behind it the text is bold.

| Setting | Default | What it does |
|---|---|---|
| `text` | `"gray"` | Texts. |
| `hint` | `"gray"` | Hints, and the way out behind a refusal. |
| `value` | `"white"` | Values in texts: numbers, names, places. |
| `heading` | `"white"` | Titles of lists. |
| `name` | `"#e6b04a"` | The name in front of messages, and entries of lists that can be clicked. |
| `command` | `"#e6b04a"` | Commands and words to type or click. |
| `separator` | `"dark_gray"` | What separates parts: the sign behind the name, dots, arrows beside pages. |
| `error` | `"red"` | Refusals and mistakes. The faulty word is underlined as well. |

---

Written with `UPDATE_REFERENCE=1 cargo test --package=soulguard-commands reference`.
