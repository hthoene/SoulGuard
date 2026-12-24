# Stricter protection and known gaps

By default SoulGuard permits what WorldGuard permits, also where players use that to get around regions. This page says what is open, how to close it, and what cannot be closed yet.

Settings are in `plugins/soulguard/config.toml`, or in `plugins/soulguard/worlds/<world>/config.toml` for one world; `/soulguard reload` reads them again. A flag on the region `__global__` holds in the whole world, except where another region sets the same flag.

## Water and lava from outside

**The gap players use most:** water and lava flow into a region from beside it. Both settings together stop that:

```toml
[regions]
high-frequency-flags = true
protect-against-liquid-flow = true
```

They are off because fluids then ask at every step, which costs a little time once there are regions. `high-frequency-flags` is also what the flags `water-flow`, `lava-flow`, `fire-spread` and `lava-fire` need; without it they do nothing.

## Flags and settings WorldGuard has as well

| Switch | Stops |
|---|---|
| flags `fire-spread` and `lava-fire` deny, with `regions.high-frequency-flags` | fire and lava lighting what burns inside |
| `regions.use-entity-origin = true` | creepers, endermen, withers and ravagers led in from outside |
| flags `creeper-explosion`, `wither-damage`, `ghast-fireball`, `other-explosion`, `enderman-grief`, `ravager-grief` deny, or the section `mobs` for a whole world | mobs breaking blocks, wherever they come from |
| flag `enderpearl` deny | getting behind walls |
| `security.deop-everyone-on-join`, `host-keys` | accounts of admins somebody else has got hold of |

## The section `strict`

These are our own. All are off; each can be switched on for one world, and costs nothing while it is off.

| Setting | With `true` |
|---|---|
| `double-chests` | nobody joins their own chest to one in a region, or breaks off half of it |
| `spawn-eggs-on-fluids` | spawn eggs aimed at water or lava need the right to build |
| `sponges` | a sponge outside leaves the water inside alone |
| `hoppers-taking-items` | hoppers outside do not pick up items that lie inside |
| `pushing-vehicles` | only those push boats and minecarts who may ride them |
| `trading` | trading with villagers asks the flag `interact` |
| `lighting-creepers` | lighting a creeper asks the flag `lighter` |
| `limit-added-owners` | nobody is made owner of more regions than they could claim |
| `spreading` | grass, mycelium, vines, mushrooms and sculk do not grow over a border |
| `copper-golems`, `jukeboxes` | **nothing yet:** they wait for Soulshale |

## Soulshale's own switches

Doubling TNT, carpets, rails, string or falling blocks, breaking bedrock, pistons without a head: these are matters of the server, not of regions. The section `[exploits]` in `soulshale.toml` has a switch for each. They are **off in Soulshale's default profile**, so there is nothing to do, but **on with `profile = "vanilla"` and `"spigot"`**. There, set what you do not want:

```toml
[exploits]
tnt-duplication = false
carpet-duplication = false
rail-duplication = false
string-duplication = false
gravity-block-duplication = false
break-unbreakable-blocks = false
headless-pistons = false
invulnerable-end-crystals = false
```

## Known gaps

These are open today. Most wait for Soulshale to tell plugins about something; SoulGuard does not guess in the meantime.

| Gap | What helps until then |
|---|---|
| **Riders of horses, camels, pigs, striders and happy ghasts are not followed.** They ride into a region with `entry` deny and out of one with `exit` deny; greetings, healing, game mode and the like begin when they get off | the flag `ride` deny on `__global__`, in a world where nobody needs to ride |
| **The WASM build is gone for at least 10 seconds after a crash,** after the fourth one until `/wasm reload soulguard`. Breaking, placing, clicking and fighting stay refused for everybody meanwhile; steps, teleports, commands and chat are not checked | the native build |
| Eating chorus fruit is not reported before the teleport: the flag `chorus-fruit-teleport` does nothing. `entry` takes the player back a moment later | `entry` |
| Copper golems outside empty copper chests inside | no copper chests near the border |
| A jukebox outside below a chest inside changes its disc | no chest with discs right at the border |
| The push of explosions, wind charges and maces moves players and animals inside, without harming them | none |
| `gameplay.disable-conduit-effects` does nothing | none |
| A melon or pumpkin grows over the border from a stem beside it, also with `strict.spreading` | the flag `crop-growth` deny |

**Plugins that change blocks directly,** such as many tree cutters, drills and vein miners, are not seen by any protection plugin, unless they ask first. What their authors can do: [for other plugins](for-developers.md#what-regions-protect-by-themselves).

All tricks we know of, with what SoulGuard does about each: [known tricks](known-tricks.md).
