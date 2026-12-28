# Known tricks

How players got into protected places, broke, took or doubled what lies there, or made others do it for them; and what SoulGuard does about each. Collected on 2026-12-23 from public reports about WorldGuard and similar plugins, release notes and the Minecraft Wiki, and put into our own words. New items of Minecraft up to 26.4.1 were gone through one by one.

"§" is a section of the [specification](specification.md). The answers:

- **Stopped:** by default, as the original does.
- **Flag, setting:** open by default, as in the original; the switch closes it. All switches are listed together in §12.14.
- **Waits:** has a switch, but Soulshale does not yet tell plugins about it.
- **Open:** stays as in the original, without a switch, with the reason.
- **Server:** not a matter of protection; what to set instead.

"Seen" names a report and its year, with the version if the report says it. WG stands for WorldGuard, GP for GriefPrevention, PS for PlotSquared, T for Towny, R for Residence, BB for BentoBox, all on GitHub; RN is a release note of WorldGuard. A report about another plugin only shows that the trick exists. **[T]** means: tried on the original (§21).

## 1. The tricks

### Fluids

| # | Trick | Seen | Answer |
|---|---|---|---|
| 1 | Let water or lava flow in from outside; build lava casts over the border | [WG 1529], 2019; [T 4407], 2020 | Setting: `high-frequency-flags` with `protect-against-liquid-flow`, §6. Open by default and the trick used most, so the user documentation must name it |
| 2 | A dispenser at the border pours water or lava inside, or throws fire | [WG 665], [WG 663], 2013 | Stopped, §6: the dispenser's place is asked |
| 3 | Pour water into a fence, slab or stair of the neighbour (waterlogging) | [WG 1512], 7.0.0; [WG 1546], 7.0.1; [R 1174], 2024 | Stopped, §5: asked is the block that gets the fluid |
| 4 | Stand on one's own ground and click so that the fluid lands inside | [WG 879], 2014; [GP 2319], 2024 | Stopped, §5 |
| 5 | Wash away heads, rails, crops with a bucket | [WG 1898], 2022 | Stopped, §5: the bucket itself is refused. By flowing water: as 1 |
| 6 | A bucket on a block one may use (crafting table, lever), while sneaking | [PS 4851], 2026; [RN], 7.0.20 | Stopped, §5: the item is a question of its own |
| 7 | Powder snow, also from a dispenser | [T 5296], 2021 | Stopped, as a bucket |
| 8 | Buckets with a being: catch one inside, let one out there | [T 6241], 2022 | Stopped, §5 |
| 9 | Jump burning into a cauldron or powder snow and use it up | [WG 1262], 2015; [GP 1561], 1.17; [RN], 7.0.3 | Stopped, §5 |
| 10 | Put a sponge outside beside water that reaches inside | [T] | Setting `strict.sponges` |
| 11 | Let water and lava make stone beyond the border | [PS 3582], 2022 | As 1; `lava-harden`, §6 |

### Explosions

| # | Trick | Seen | Answer |
|---|---|---|---|
| 12 | TNT cannon outside, TNT flying in | [R 1436], 2026; [T] | Stopped, §6: TNT belongs to the place where it was lit |
| 13 | TNT minecart rolling in | [WG 1965], 2022; [GP 137], 2017; [T] | Stopped, §4.1 |
| 14 | Push a sulfur cube holding TNT inside (26.2) | [GP 2627], 2026; [T] | Stopped, §4.1 |
| 15 | Light TNT inside with a burning arrow | [WG 1482], 2019; [GP 1683], 2021 | Stopped, §6 |
| 16 | Beds in the Nether, respawn anchors, also set off from just outside | [WG 1256], 2015; [WG 1829], 1.17.1; [GP 1115], 2020 | Stopped, §5, §6: each block and being is asked |
| 17 | End crystal placed outside or hit from outside | [WG 2323], 2026 | Stopped, §6 |
| 18 | Explosion outside kills animals, frames, armour stands, boats inside | [R 139], 2018; [PS 3837], 2022; [T] | Stopped, §6 |
| 19 | Lead a creeper in and let it blow up | §21, row on creepers [T] | Flag `creeper-explosion`, setting `use-entity-origin`. While it hunts a stranger it breaks nothing |
| 20 | Die from the creeper, so that it has no target when it explodes | [WG 2284], 7.0.17 | Stopped, §4.1 |
| 21 | Light a creeper inside with flint and steel | [T] | Setting `strict.lighting-creepers`; flag `creeper-explosion` |
| 22 | Explosions made by other plugins | [WG 505], 2012; [WG 1403], 2017 | Stopped where the plugin explodes through the server, §4.1: subject unknown. One that removes blocks itself is not seen: [for developers](for-developers.md#what-regions-protect-by-themselves) |
| 23 | Explosion that breaks half of a door or bed, or what hangs on a refused block | [T 7154], 2024 | Stopped, §5: both halves are asked |
| 24 | TNT minecart or explosion lights TNT lying inside | [GP 540], 2019 | Stopped: TNT inside is a block to destroy and is asked as one |

### Pistons and falling blocks

| # | Trick | Seen | Answer |
|---|---|---|---|
| 25 | Push blocks in or pull them out with a piston | [T 2543], 2017; [R 28], 2017 | Stopped, §6, pushing and pulling |
| 26 | Slime and honey blocks drag blocks sideways; flying machines | [WG 1215], 2015; [T 2417], 2016 | Stopped, §6: every moved block is asked |
| 27 | Sticky piston pulls although `pistons` is deny | [WG 1423], 2017 | Stopped, §6: asked at the piston and at each block |
| 28 | Headless pistons and the moving block remove blocks that cannot be broken | [WG 677], 2013; [R 1449], 2026; [PaperMC] | Server: `exploits.headless-pistons`, `break-unbreakable-blocks`, off in Soulshale's default profile. A click on a moving block is asked like any other |
| 29 | Shoot sand, gravel, anvils or concrete powder in with TNT or slime | [GP 664], 2019; [GP 981], 2020; [T 6312], 2022; [T] | Stopped, §6 |
| 30 | Dripstone, sulfur spikes, icicles, scaffolding dropped in from above or from a neighbour | [Wiki 26.2], [Wiki 26.4] | Stopped, §6 |
| 31 | A falling block through an end portal comes out inside | [R 1496], 2026 | Stopped, §4.1: it keeps the place it started from |

### Containers and items

| # | Trick | Seen | Answer |
|---|---|---|---|
| 32 | Hopper under or beside the chest | [WG 902], 2014 | Stopped, §6 |
| 33 | Hopper minecart under the chest, rolling in or placed inside | [GP 1744], 2022; [GP 2441], 1.21.4 | Stopped, §6 |
| 34 | Put a chest beside the neighbour's single chest, so that both become one | [GP 2609], 2026; [T] | Opening and hoppers stopped. What lies in the outer half can be taken: setting `strict.double-chests` |
| 35 | Hopper reaches only the outer half of a double chest over the border | [T] | Stopped, §6: both halves are asked |
| 36 | Copper golem and chest outside empty a copper chest inside (1.21.9) | [GP 2540], 2025; [BB 2756], 2025; [T] | Setting `strict.copper-golems` |
| 37 | Hit or click a golem inside to get the item it carries | [BB 2798], 2025 | Stopped, §5: hurting golems is asked with `damage-animals`, clicking with `interact` |
| 38 | Jukebox outside under an inner chest changes its disc (26.4) | [Wiki 26.4] | Setting `strict.jukeboxes`. Only discs, only straight above a jukebox and only single chests |
| 39 | Crafter or dropper outside throws into or out of a chest inside | as 32 | Stopped as a hopper, §6 |
| 40 | Open the inventory of a chest minecart, chest boat or animal | [WG 755], 2013; [T 2931], 2018 | Stopped, §5 |
| 41 | Hopper outside collects items lying inside, near the border | [T] | Setting `strict.hoppers-taking-items` |
| 42 | Shulker boxes put down by dispensers or by hand | [T 2535], 2016; [RN], 7.0.5 | Stopped, §5, §6 |
| 43 | Hold a book, food or bucket while clicking a container | [R 332], 2019; [PS 945], 2016; [T 1710], 2015 | Stopped, §5: the block is asked whatever the hand holds |
| 44 | Decorated pots, chiselled bookshelves, shelves, lecterns, flower pots | [GP 386], 2018 | Stopped, §5 |

### Doubling items by a refusal

| # | Trick | Seen | Answer |
|---|---|---|---|
| 45 | Place a bed or other double block on crops where it is refused: the crop drops and stays | [GP 2105], 2023; [GP 2027], 2023 | Stopped: refused before the world changes. Case 36 of the test |
| 46 | Refused break of heads, hanging roots, shulker boxes drops the item anyway | [GP 1837], 2022; [GP 1534], 1.17; [GP 1428], 2021 | Stopped, same reason. Case 37 |
| 47 | Refused landing of a dragon egg or piston movement leaves two | [GP 835], 2020; [GP 274], 2018 | Stopped, §6: a refused block becomes exactly one item. Case 14 |
| 48 | Eye of ender refused, yet the portal opens and drops what stood in the frame | [GP 2554], 2026 | Stopped, §5: asked at the click |
| 49 | An undo of explosions doubles what hung on the blocks | [T 3971], 2020; [T 2789], 2018 | Does not arise: we undo nothing |
| 50 | TNT, carpet, rail, string and falling block duplicators | [PaperMC] | Server: `exploits.*`, off in Soulshale's default profile |

### Beings

| # | Trick | Seen | Answer |
|---|---|---|---|
| 51 | Build a wither outside and let it fly in | [T 4708], 2021; [PS 4049], 2023 | Flag `wither-damage`, or `use-entity-origin` |
| 52 | Bring in endermen, ravagers | §6 | Flags `enderman-grief`, `ravager-grief`, or `use-entity-origin` |
| 53 | Lead a snow golem over the neighbour's ground | [GP 2605], 2026 | Flag `snowman-trails` |
| 54 | Aim a spawn egg at water | [WG 2000], 7.0.8; [T] | Setting `strict.spawn-eggs-on-fluids` |
| 55 | Spawn eggs from a dispenser | [PS 205], 2015 | Stopped, §6 |
| 56 | Let a skeleton shoot items out of frames | [R 430], 2020 | Stopped, §6: it hunts the player, who is the subject; otherwise its place |
| 57 | Lead animals away, or leash a boat and sit in it | [GP 2503], 2025; [RN], 7.0.14 | Stopped, §5, at the leashing |
| 58 | Put a harness on a happy ghast, or take it off; fly in on it (1.21.6) | [LandClaim] | Stopped, §5; the flight as 74 |
| 59 | Mannequins, copper golem statues, glow item frames, cushions: new things a plugin does not know | [GP 2546], 2026; [GP 1671], 2021; [RN], 7.0.21; [T] for cushions | Stopped, §5. A block nobody listed is safe, too: breaking asks `block-break`, any click it reacts to asks `interact`. New beings must be looked at with every version of Minecraft |
| 60 | Sulfur cube: take its block, give it TNT, scoop it up with a bucket | [GP 2627], 2026; [RN], 7.0.19 | Stopped, §5 |
| 61 | Trade the villagers of others empty | [T] | Setting `strict.trading` |

### Arrows, wind, rods, lightning

| # | Trick | Seen | Answer |
|---|---|---|---|
| 62 | Shoot buttons, plates, target blocks, frames, armour stands, chorus flowers, pots | [R 1257], 2025; [GP 1471], 2021; [PS 1417], 2016 | Stopped, §6 |
| 63 | Wind charge outside opens doors and pushes players inside | [WG 2097], 2024; [R 1481], 2026 | Stopped, §6: players by `pvp`, whatever `wind-charge-burst` says. The wind of a breeze and the gust of a mace do open doors, as in the original; `strict.explosions` stops that, too |
| 64 | Pull animals, minecarts or players out with a fishing rod | [WG 1218], 2017; [WG 2152], 2024 | Stopped, §5 |
| 65 | Channelling trident: villager becomes a witch, lightning lights fire | [GP 1125], 2020; [GP 639], 2019 | Stopped, §6 |
| 66 | Shoot out of a safe zone | [R 1481], 2026 | Stopped, §5.1 |
| 67 | Fire charges break minecarts and frames | [WG 922], 2014 | Stopped, §6 |
| 68 | Potions or arrows of harming from a dispenser at the border | [WG 1020], 2014 | Stopped, §6; snowballs, eggs and charges as well |
| 69 | Push with a mace or, since 26.4, with snowballs | [Wiki 26.4] | Stopped, §5, also for those who stand beside the being the mace hits |
| 93 | Jab or charge with a spear over the border: it hits all in a row, pushes them and throws them off their mount, also whom it does not hurt | No report known, found by us | Stopped, §5: each target is asked before the hit |

### Growing and spreading

| # | Trick | Seen | Answer |
|---|---|---|---|
| 70 | Bone meal on grass or moss at the border | [WG 1232], 2015; [GP 1658], 1.17.1; [T] | Stopped, §6 |
| 71 | Trees and huge mushrooms grow over the border and replace blocks | [PS 1480], 2016 | Stopped, §6 |
| 72 | Frost walker, a cold sulfur cube, brittle ice (26.4) | [WG 1306], 2016; [Wiki 26.4] | Flag `frosted-ice-form`; breaking the ice as trampling, §5, §6 |
| 73 | Grass, mycelium, vines, sculk, melons and pumpkins grow over the border | §7.4 | Flags of §7.4; border: `strict.spreading` |

### Getting in

| # | Trick | Seen | Answer |
|---|---|---|---|
| 74 | Ride in: pig, horse, boat, minecart, happy ghast | [WG 646], 2013; [WG 1436], 1.12.2 | Stopped, §8.1 |
| 75 | Sit on something just behind the border, or get off there | [PS 3008], 2021 | Stopped, §8.1 |
| 76 | Ender pearl, chorus fruit | §7.5 | `entry` stops them; flags `enderpearl`, `chorus-fruit-teleport` in addition |
| 77 | Nether portal whose other side is built inside | [GP 1550], 2021 | Stopped, §6 |
| 78 | Commands of other plugins (`/home`, `/back`, `/tpa`) | [PS 3782], 2022 | Stopped, §8.1, unless `use-player-teleports` is off |
| 79 | Leave the game inside, be shut out, join again | [PS 3070], 2021 | Open, as in the original: the player may stay but take no step inside (§8.1) |
| 80 | Die inside and respawn there; bed inside | §8.5 | Open, as in the original: dying never fails because of `entry` |
| 81 | Fly in as a spectator | [PS 861], 2016 | Stopped, §8.1: a step is a step |
| 82 | Place a boat or minecart beyond the border | [WG 666], 2013 | Stopped, §5 |
| 83 | Push boats and minecarts by walking into them | [PS 3552], 2022 | Setting `strict.pushing-vehicles` |

### Commands, names, other plugins

| # | Trick | Seen | Answer |
|---|---|---|---|
| 84 | Type a blocked command with a namespace or an alias | [WG 1018], 2014 | Namespace: stopped, §8.6. Aliases must be listed, as in the original |
| 85 | Spaces between slash and name | [WG 2056], 2024 | Stopped, §8.6; the one place where we are stricter by default |
| 86 | Run a blocked command through another one (`/g /spawn`, `/execute`) | [T 1999], 2015 | `/execute` needs operator rights. Commands inside commands of other plugins: open, only that plugin knows them |
| 87 | Pass regions to friends to get round the number of claims | [WG 819], 2013 | Setting `strict.limit-added-owners` |
| 88 | Take the name of a member | §2.4 | Stopped with UUIDs. An entry made with `-n` follows the name, as in the original; the answer to the command warns |
| 89 | Join under an admin's name past the proxy | [Gate] | Server: modern forwarding with a secret and a firewall. In addition `host-keys`, §15 |
| 90 | Tree tools, drills, vein miners, enchantments of other plugins | [WG 560], 2012; [WG 2140], 2024; [PS 3009], 2021 | Stopped if the plugin breaks as the player or asks Soulshale's contract (§17.1); one that sets blocks directly is not seen by anybody: [for developers](for-developers.md#what-regions-protect-by-themselves) |
| 91 | World editing commands across a border | [WG 2091], 2024 | Stopped with SoulEdit, §18 |
| 92 | Act while the plugin has failed or its data cannot be read | §2.7 | Stopped: the world is closed |

## 2. What this changed

Checked against the first version of the specification:

- **Wrong:** the message of a refused entry comes every 2 seconds, not every half second; a spawn egg aimed at water is not refused by the original.
- **Missing:** 6, 10, 13, 14, 20, 34, 36, 38, 41, 59 (cushions, mannequins), 72 (brittle ice), 75, 85, and items whose data tells a dispenser what to do (26.4).
- **Now said clearly:** 3, 9, 30, 31, 35, 42, 45 to 47, 62, 63.

## 3. Cases for the server test

One line per trick we claim to stop. **M** is a member, **S** a stranger, both without operator rights. The region has no flags unless the line names some. Each case has a control: the same action at the same time in a place without a region, where it must work; a case whose control does nothing says nothing. Count blocks on the server (`/fill … replace`), not in the client, which does not know distant chunks. "None" means: nothing inside changes, no item appears, and S keeps what was in the hand.

| Case | Trick | Action | Expected inside |
|---|---|---|---|
| 1 | 2, 7 | Dispenser outside, facing in, with water, lava, powder snow, flint and steel | none |
| 2 | 3 | S pours water into a fence, a slab and a stair inside, standing outside | none |
| 3 | 4, 5 | S clicks an outside block whose neighbour lies inside, with a full and an empty bucket; and a head and a rail inside with a full bucket | none |
| 4 | 1, 11 | Water and lava one block outside; both settings on; again with both off | on: none; off: it flows in |
| 5 | 6, 8, 43 | S sneaks and clicks a crafting table inside with a bucket, a bucket with a fish, a block, a book, food; `use` allow | none |
| 6 | 9 | S burns and steps into a full cauldron and into powder snow | level and snow stay |
| 7 | 10 | S puts a sponge outside beside water; `strict.sponges` on; again off | on: water inside stays; off: gone |
| 8 | 12 | TNT lit outside, moved in while burning; the same lit inside by redstone | outside: none; inside: breaks |
| 9 | 13 | TNT minecart put down outside, set off inside | none |
| 10 | 14 | Sulfur cube with TNT, set off inside by redstone | none; with `tnt allow` it breaks |
| 11 | 15 | S shoots a burning arrow at TNT inside | TNT stays |
| 12 | 16, 17, 18 | Bed (Nether), respawn anchor (Overworld), end crystal and TNT one block outside; inside: stone, frame, armour stand, cow, boat | all stay |
| 13 | 20 | Creeper hunts S inside, S dies of it | none |
| 14 | 29, 47 | Sand, anvil and dragon egg fall in from outside | not placed; one item each |
| 15 | 30, 31 | Dripstone, sulfur spike and icicle from outside above; sand through an end portal | not placed |
| 16 | 25, 26 | Piston and sticky piston outside, plain and with slime and honey, towards and away from the border | no movement |
| 17 | 27 | Sticky piston inside a region with `pistons deny` pulls | no movement |
| 18 | 32, 35, 39 | Hopper outside under an inner chest, under the outer half of a double chest over the border; crafter and dropper outside facing an inner chest | nothing moves; the hopper breaks |
| 19 | 33 | Hopper minecart under an inner chest, rolled in and placed by M | gets nothing |
| 20 | 34 | S puts a chest beside an inner single chest and opens it; `strict.double-chests` off, then on; both sides | off: joins, cannot be opened; on: stays single |
| 21 | 40, 42, 44 | S opens chest minecart, chest boat, shulker box, pot, shelf, bookshelf; puts a shulker box down by hand and by dispenser | none |
| 22 | 41 | Hopper outside, item lying inside in its reach; `strict.hoppers-taking-items` on | the item stays |
| 23 | 37 | S hits and clicks a copper golem carrying an item | none |
| 24 | 54, 55 | S aims a spawn egg at a block, at water (`strict.spawn-eggs-on-fluids` off, then on); dispenser with an egg | block and dispenser: none; water: off a being, on none |
| 25 | 57, 58, 60 | S leashes a cow and a boat, puts a harness on a happy ghast, gives a sulfur cube a block, scoops up a fish | none |
| 26 | 59 | S places, sits on and hits a cushion; hits a mannequin; clicks a copper golem statue and a glow item frame | none |
| 27 | 62 | S shoots an arrow at a wooden button, a frame, an armour stand, a chorus flower, a decorated pot | none |
| 28 | 63 | S throws a wind charge at a block just outside; door, button and cow just inside | none moves |
| 29 | 64, 69 | S pulls a cow and a minecart with a rod; hits beside them with a mace; throws snowballs | none moves |
| 30 | 65 | S throws a channelling trident at a villager in a thunderstorm | stays a villager |
| 31 | 66 | S inside a region with `pvp deny` shoots a player outside | no damage |
| 32 | 70, 71 | Bone meal on moss and grass one block outside, by hand and dispenser; sapling one block outside | nothing grows inside |
| 33 | 74, 75 | `entry deny`: S comes on a horse, camel, pig, strider, nautilus and happy ghast, in a boat, in M's boat, in a minecart; clicks a boat and a cushion one block inside | outside at the end, vehicle stopped |
| 34 | 76, 78, 81 | `entry deny`: pearl, chorus fruit, teleport by a plugin, spectator flight | outside at the end |
| 35 | 77 | S goes through a portal whose other side would be built inside | no portal, no journey |
| 36 | 45 | S places a bed, door and tall plant on ripe crops inside | crops stay, no items |
| 37 | 46 | S breaks a head, hanging roots and a full shulker box inside | stay, no items |
| 38 | 48 | S puts the last eye into a frame inside, items lying within | no portal, eye kept, no items doubled |
| 39 | 21, 61, 83 | S lights a creeper, trades, walks into a minecart; the three settings on, then off | on: refused; off: works |
| 40 | 84, 85 | `blocked-cmds /tp`: S types `/tp`, `/minecraft:tp`, `/ tp`, `/TP` | all refused |
| 41 | 87 | M makes S an owner beyond S's number; `strict.limit-added-owners` on, then off | on: refused; off: works |
| 42 | 82 | S places a boat and a minecart inside from outside | none |
| 43 | 92 | Broken region file, restart, S breaks a block | refused everywhere in this world |
| 44 | 22 | The test plugin makes an explosion just outside and one inside | none |
| 45 | 23 | TNT outside reaches the outer half of a bed and of a door on the border, and the block an inner torch hangs on lies inside | inner halves and torch stay, no items |
| 46 | 24 | TNT outside explodes beside TNT lying inside | it stays and is not lit |
| 47 | 56 | S stands so that a skeleton outside shoots at a frame with an item inside | the item stays |
| 48 | 67, 68 | Dispenser outside, facing in, with fire charges, a potion of harming, arrows, snowballs; inside: minecart, frame, cow | none harmed |
| 49 | 72 | S walks with frost walker from outside over water inside, `frosted-ice-form deny`; stands on brittle ice inside | no ice; the ice does not crack |
| 50 | 19, 51, 52, 53 | Creeper, wither, enderman, snow golem led in from outside, with their flags on deny; the first three again without flags and with `use-entity-origin` | none |
| 51 | 88 | A second account with a member's former name, other UUID | is a stranger |
| 52 | 90, 91 | The test plugin breaks a block inside as S; S runs `//set` over the border with SoulEdit | refused; only the outer part changes |
| 53 | 93 | S outside charges at a cow and jabs at a cow, an armour stand, a boat, a minecart, a frame, a painting, a cushion, an end crystal and M inside; jabs at two cows, one on each side of the border; charges at M in a minecart, `invincible allow` | nothing inside is hurt, moved or unseated, one message for each; the cow outside is hurt |
| 54 | 63, 69 | S and nobody blow up TNT, a creeper, wind and a breeze two blocks from M or S inside, in survival and in creative mode, also with the flag on deny | S pushes only themself; creative players are pushed also by what a flag keeps from breaking blocks, except by a breeze; with `strict.explosions` not |
| 55 | 63 | Wind of M, of S and of a breeze and the gust of S's mace beside a lever just inside, with `wind-charge-burst`, `use`, `breeze-charge-explosion` and `other-explosion` | M's moves it, S's only where a flag is allow; breeze and mace move it unless a flag is deny, with `strict.explosions` not |
| 56 | 38 | Jukebox outside under an inner chest, empty and with a disc whose song ends; `strict.jukeboxes` off, then on | off: takes and swaps; on: neither |

**`scripts/server.py tricks`** plays all of them with bots, native and as WASM, in a region and on a stage beside it without one; numbers choose single cases. It compares what both builds decide. The functions are in `scripts/tricks/`, one file for each topic. It takes minutes, so it is not part of the quick check. `//set` in case 52 belongs to `scripts/server.py test`, with `SOULEDIT=<folder with SoulEdit's packages>`.

Without a case, because we do not claim to stop them: 28, 49, 50, 79, 80, 86, 89.

[BB 2756]: https://github.com/BentoBoxWorld/BentoBox/issues/2756
[BB 2798]: https://github.com/BentoBoxWorld/BentoBox/issues/2798
[GP 137]: https://github.com/GriefPrevention/GriefPrevention/issues/137
[GP 274]: https://github.com/GriefPrevention/GriefPrevention/issues/274
[GP 386]: https://github.com/GriefPrevention/GriefPrevention/issues/386
[GP 540]: https://github.com/GriefPrevention/GriefPrevention/issues/540
[GP 639]: https://github.com/GriefPrevention/GriefPrevention/issues/639
[GP 664]: https://github.com/GriefPrevention/GriefPrevention/issues/664
[GP 835]: https://github.com/GriefPrevention/GriefPrevention/issues/835
[GP 981]: https://github.com/GriefPrevention/GriefPrevention/issues/981
[GP 1115]: https://github.com/GriefPrevention/GriefPrevention/issues/1115
[GP 1125]: https://github.com/GriefPrevention/GriefPrevention/issues/1125
[GP 1428]: https://github.com/GriefPrevention/GriefPrevention/issues/1428
[GP 1471]: https://github.com/GriefPrevention/GriefPrevention/issues/1471
[GP 1534]: https://github.com/GriefPrevention/GriefPrevention/issues/1534
[GP 1550]: https://github.com/GriefPrevention/GriefPrevention/issues/1550
[GP 1561]: https://github.com/GriefPrevention/GriefPrevention/issues/1561
[GP 1658]: https://github.com/GriefPrevention/GriefPrevention/issues/1658
[GP 1671]: https://github.com/GriefPrevention/GriefPrevention/issues/1671
[GP 1683]: https://github.com/GriefPrevention/GriefPrevention/issues/1683
[GP 1744]: https://github.com/GriefPrevention/GriefPrevention/issues/1744
[GP 1837]: https://github.com/GriefPrevention/GriefPrevention/issues/1837
[GP 2027]: https://github.com/GriefPrevention/GriefPrevention/issues/2027
[GP 2105]: https://github.com/GriefPrevention/GriefPrevention/issues/2105
[GP 2319]: https://github.com/GriefPrevention/GriefPrevention/issues/2319
[GP 2441]: https://github.com/GriefPrevention/GriefPrevention/issues/2441
[GP 2503]: https://github.com/GriefPrevention/GriefPrevention/issues/2503
[GP 2540]: https://github.com/GriefPrevention/GriefPrevention/issues/2540
[GP 2546]: https://github.com/GriefPrevention/GriefPrevention/issues/2546
[GP 2554]: https://github.com/GriefPrevention/GriefPrevention/issues/2554
[GP 2605]: https://github.com/GriefPrevention/GriefPrevention/issues/2605
[GP 2609]: https://github.com/GriefPrevention/GriefPrevention/issues/2609
[GP 2627]: https://github.com/GriefPrevention/GriefPrevention/issues/2627
[Gate]: https://www.mintlify.com/minekube/gate/configuration/forwarding
[LandClaim]: https://modrinth.com/plugin/landclaimplugin
[PS 205]: https://github.com/IntellectualSites/PlotSquared/issues/205
[PS 861]: https://github.com/IntellectualSites/PlotSquared/issues/861
[PS 945]: https://github.com/IntellectualSites/PlotSquared/issues/945
[PS 1417]: https://github.com/IntellectualSites/PlotSquared/issues/1417
[PS 1480]: https://github.com/IntellectualSites/PlotSquared/issues/1480
[PS 3008]: https://github.com/IntellectualSites/PlotSquared/issues/3008
[PS 3009]: https://github.com/IntellectualSites/PlotSquared/issues/3009
[PS 3070]: https://github.com/IntellectualSites/PlotSquared/issues/3070
[PS 3552]: https://github.com/IntellectualSites/PlotSquared/issues/3552
[PS 3582]: https://github.com/IntellectualSites/PlotSquared/issues/3582
[PS 3782]: https://github.com/IntellectualSites/PlotSquared/issues/3782
[PS 3837]: https://github.com/IntellectualSites/PlotSquared/issues/3837
[PS 4049]: https://github.com/IntellectualSites/PlotSquared/issues/4049
[PS 4851]: https://github.com/IntellectualSites/PlotSquared/issues/4851
[PaperMC]: https://docs.papermc.io/paper/vanilla/
[R 28]: https://github.com/Zrips/Residence/issues/28
[R 139]: https://github.com/Zrips/Residence/issues/139
[R 332]: https://github.com/Zrips/Residence/issues/332
[R 430]: https://github.com/Zrips/Residence/issues/430
[R 1174]: https://github.com/Zrips/Residence/issues/1174
[R 1257]: https://github.com/Zrips/Residence/issues/1257
[R 1436]: https://github.com/Zrips/Residence/issues/1436
[R 1449]: https://github.com/Zrips/Residence/issues/1449
[R 1481]: https://github.com/Zrips/Residence/issues/1481
[R 1496]: https://github.com/Zrips/Residence/issues/1496
[RN]: https://modrinth.com/plugin/worldguard/versions
[T 1710]: https://github.com/TownyAdvanced/Towny/issues/1710
[T 1999]: https://github.com/TownyAdvanced/Towny/issues/1999
[T 2417]: https://github.com/TownyAdvanced/Towny/issues/2417
[T 2535]: https://github.com/TownyAdvanced/Towny/issues/2535
[T 2543]: https://github.com/TownyAdvanced/Towny/issues/2543
[T 2789]: https://github.com/TownyAdvanced/Towny/issues/2789
[T 2931]: https://github.com/TownyAdvanced/Towny/issues/2931
[T 3971]: https://github.com/TownyAdvanced/Towny/issues/3971
[T 4407]: https://github.com/TownyAdvanced/Towny/issues/4407
[T 4708]: https://github.com/TownyAdvanced/Towny/issues/4708
[T 5296]: https://github.com/TownyAdvanced/Towny/issues/5296
[T 6241]: https://github.com/TownyAdvanced/Towny/issues/6241
[T 6312]: https://github.com/TownyAdvanced/Towny/issues/6312
[T 7154]: https://github.com/TownyAdvanced/Towny/issues/7154
[WG 505]: https://github.com/EngineHub/WorldGuard/issues/505
[WG 560]: https://github.com/EngineHub/WorldGuard/issues/560
[WG 646]: https://github.com/EngineHub/WorldGuard/issues/646
[WG 663]: https://github.com/EngineHub/WorldGuard/issues/663
[WG 665]: https://github.com/EngineHub/WorldGuard/issues/665
[WG 666]: https://github.com/EngineHub/WorldGuard/issues/666
[WG 677]: https://github.com/EngineHub/WorldGuard/issues/677
[WG 755]: https://github.com/EngineHub/WorldGuard/issues/755
[WG 819]: https://github.com/EngineHub/WorldGuard/issues/819
[WG 879]: https://github.com/EngineHub/WorldGuard/issues/879
[WG 902]: https://github.com/EngineHub/WorldGuard/issues/902
[WG 922]: https://github.com/EngineHub/WorldGuard/issues/922
[WG 1018]: https://github.com/EngineHub/WorldGuard/issues/1018
[WG 1020]: https://github.com/EngineHub/WorldGuard/issues/1020
[WG 1215]: https://github.com/EngineHub/WorldGuard/issues/1215
[WG 1218]: https://github.com/EngineHub/WorldGuard/issues/1218
[WG 1232]: https://github.com/EngineHub/WorldGuard/issues/1232
[WG 1256]: https://github.com/EngineHub/WorldGuard/issues/1256
[WG 1262]: https://github.com/EngineHub/WorldGuard/issues/1262
[WG 1306]: https://github.com/EngineHub/WorldGuard/issues/1306
[WG 1403]: https://github.com/EngineHub/WorldGuard/issues/1403
[WG 1423]: https://github.com/EngineHub/WorldGuard/issues/1423
[WG 1436]: https://github.com/EngineHub/WorldGuard/issues/1436
[WG 1482]: https://github.com/EngineHub/WorldGuard/issues/1482
[WG 1512]: https://github.com/EngineHub/WorldGuard/issues/1512
[WG 1529]: https://github.com/EngineHub/WorldGuard/issues/1529
[WG 1546]: https://github.com/EngineHub/WorldGuard/issues/1546
[WG 1829]: https://github.com/EngineHub/WorldGuard/issues/1829
[WG 1898]: https://github.com/EngineHub/WorldGuard/issues/1898
[WG 1965]: https://github.com/EngineHub/WorldGuard/issues/1965
[WG 2000]: https://github.com/EngineHub/WorldGuard/issues/2000
[WG 2056]: https://github.com/EngineHub/WorldGuard/issues/2056
[WG 2091]: https://github.com/EngineHub/WorldGuard/issues/2091
[WG 2097]: https://github.com/EngineHub/WorldGuard/issues/2097
[WG 2140]: https://github.com/EngineHub/WorldGuard/issues/2140
[WG 2152]: https://github.com/EngineHub/WorldGuard/issues/2152
[WG 2284]: https://github.com/EngineHub/WorldGuard/issues/2284
[WG 2323]: https://github.com/EngineHub/WorldGuard/issues/2323
[Wiki 26.2]: https://minecraft.wiki/w/Java_Edition_26.2
[Wiki 26.4]: https://minecraft.wiki/w/Java_Edition_26.4
