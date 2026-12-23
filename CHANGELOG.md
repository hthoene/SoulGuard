# Changelog

## Unreleased

- `/soulguard version` shows version, build and server, also as `/worldguard version` and `/wg version`. `commands.familiar-names = false` in `plugins/soulguard/config.toml` switches these two names off.
- Regions are read from `plugins/soulguard/worlds/<world>/regions.yml`, in the format WorldGuard's users know, and saved in the background. A broken file is never written over, the last five versions are kept, and an edit by hand while the server runs is noticed.
- `/rg load` reads the regions again, `/rg save` writes them now.
- `/rg define`, `redefine`, `remove`, `addowner`, `addmember`, `removeowner`, `removemember`, `flag`, `flags`, `info`, `list`, `setpriority` and `setparent` with the aliases, switches and permissions WorldGuard's users know. A region comes from the selection in SoulEdit or, with `-b x1,y1,z1,x2,y2,z2`, from two corners.
- `/rg claim` lets players make regions of their own from their selection, within `max-claim-volume` and `max-region-count-per-player` and not over regions of others. `claim-only-inside-existing-regions` and `set-parent-on-claim` as WorldGuard's users know them.
- `/rg select` makes a region the selection in SoulEdit, `/rg teleport` leads to its flag `teleport`, `spawn` (`-s`) or its middle (`-c`, for spectators).
- `/rg migrateheights` stretches regions from the time before higher worlds, `/rg migrateuuid` turns names of owners and members into UUIDs; both keep a copy of the file first.
- The colours of messages are WorldGuard's; the section `colors` in `config.toml` changes them.
- Regions protect against breaking and placing blocks: strangers cannot, members and owners can, by name, UUID or permission group. The flags `build`, `block-break`, `block-place` and `passthrough` count. `soulguard.region.bypass.<world>` lifts it.
- `entry` and `exit` refuse steps, teleports, vehicles and beds, with `exit-via-teleport`, `exit-override` and `enderpearl` as WorldGuard's users know them. `refusals.repeat-entry-after-ms` says how often the message comes.
- `greeting`, `farewell`, their titles, `notify-enter` and `notify-leave`; `game-mode`, `time-lock`, `weather-lock`, healing and feeding while a player is in a region. The earlier game mode comes back on leaving, on logging out and after a crash.
- `blocked-cmds`, `allowed-cmds`, `send-chat`, `receive-chat`, `spawn`, `item-pickup`, `item-drop`, `exp-drops`, `natural-health-regen` and `natural-hunger-drain` count. The WASM build needs the grant `commands.watch` for the flags about commands.
- `/rg bypass` (`toggle-bypass`) switches that off and on for oneself, so that operators can feel the protection as well. `regions.disable-bypass-by-default = true` lets everybody begin without it, and `regions.announce-bypass-status = true` tells on joining whether it is on.
- Whoever is refused is told why and sees a little smoke. The flag `deny-message` replaces the text; `refusals.show`, `refusals.repeat-after-ms` and `use-particle-effects` change where, how often and whether.
- Regions protect whatever players click: doors, buttons, chests, beds, signs, anvils, tools on blocks, bone meal, buckets, frames, armour stands, animals, boats and more, with the flags `use`, `interact`, `chest-access`, `ride`, `sleep`, `lighter` and the others. Both halves of doors, beds and tall plants count.
- `event-handling.interaction-whitelist` names blocks and beings everybody may use. The section `strict` closes four gaps WorldGuard leaves open, among them chests placed beside one in a region.
- Regions protect against fighting: players, animals, villagers, armour stands, frames, cushions, boats and minecarts follow `pvp`, `damage-animals`, `vehicle-destroy`, `firework-damage` and `potion-splash`, whoever shot the arrow, threw the potion or lit the TNT. Nobody shoots out of a place where `pvp` is deny, and there operators do not fight either.
- Explosions break only what whoever is behind them may break, and harm no being beyond a border. `creeper-explosion`, `tnt`, `ghast-fireball`, `wither-damage`, `breeze-charge-explosion`, `wind-charge-burst` and `other-explosion` forbid them.
- Mobs: `mob-spawning`, `deny-spawn`, `mob-damage`, `enderman-grief`, `ravager-grief`, `lightning`, `entity-painting-destroy` and `entity-item-frame-destroy`, and the settings of the section `mobs`. `regions.use-entity-origin = true` lets mobs belong to where they were created.
- The flags `invincible` and `fall-damage` and the section `player-damage`: which harm players do not take, and teleports out of walls and the void. `auto-invincible` and `auto-invincible-group` give god mode on joining.
- `strict.pushing-vehicles` lets only those push boats and minecarts who may ride them.
- The region wand: a right click with leather on a block tells which regions are there and whether you can build. `regions.wand` sets another item; the permission is `soulguard.region.wand`.
- Each world can have a `config.toml` of its own with what differs there. `protection.use-max-priority-association = true` lets only the regions with the highest priority at a place say who is a member.
- Pistons, hoppers, droppers, crafters, dispensers and falling blocks belong to the place they stand on or fell from, and reach over a border only where that place may. A refused hopper breaks (`event-handling.break-hoppers-on-denied-move`), a falling block that may not land becomes an item. The flag `pistons` stops pistons altogether.
- Nature follows the flags for fluids, fire, snow, ice, plants, leaves, farmland, coral and copper. As in WorldGuard, fluids and fire are asked only with `regions.high-frequency-flags`, and water and lava from outside are kept out with `regions.protect-against-liquid-flow`.
- Trees, and bone meal on the ground, do not grow where they could reach over a border. What a sticky piston pulls out of a region cannot be refused yet. Both wait for Soulshale to name the blocks.
- The settings of `fire`, `ignition`, `physics` and `dynamics` and `mobs.disable-snowman-trails` hold for a whole world.
- `strict.sponges` and `strict.hoppers-taking-items` close two more gaps WorldGuard leaves open. `strict.copper-golems`, `strict.jukeboxes` and `strict.spreading` can be set, but wait for Soulshale; the console says so.
- Fixed: worlds without a `config.toml` of their own followed the built-in values instead of those in `plugins/soulguard/config.toml`.
- Settings for whole worlds: potions with effects nobody may use (`gameplay.block-potions`), breathing with a pumpkin on the head, no healing, tools that do not wear out, fields and eggs nobody tramples, and the section `weather` for rain, thunder and lightning.
- `host-keys` lets a player join only with a certain address. `security.deop-everyone-on-join` and `security.block-in-game-op-command` guard the rights of operators, `op-permissions = false` takes SoulGuard's permissions from them.
- `regions.enable = false` leaves a world without regions; its file stays as it is. `strict.limit-added-owners = true` holds `/rg addowner` to the number of regions a player can claim.
- Other plugins get SoulGuard's answer when they ask Soulshale whether a player may build, use, hurt or enter somewhere. So SoulEdit's edits, brushes and undo leave out what lies in regions of others. The WASM build needs the grant `services.provide` for it.
- Placeholders `%soulguard_region%`, `regions`, `owners`, `members`, `can_build`, `region_count` and `flag_<flag>`.
- Events for other plugins: changed regions, refused fights, which they can permit, and with `regions.region-events = true` players who come into regions and leave them. `docs/for-developers.md` describes all of this.
- Fixed: an explosion made by a plugin inside a region broke its blocks.
