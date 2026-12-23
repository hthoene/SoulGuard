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
- The region wand: a right click with leather on a block tells which regions are there and whether you can build. `regions.wand` sets another item; the permission is `soulguard.region.wand`.
- Each world can have a `config.toml` of its own with what differs there. `protection.use-max-priority-association = true` lets only the regions with the highest priority at a place say who is a member.
