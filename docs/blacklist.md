# The blacklist

The file `plugins/soulguard/worlds/<world>/blacklist.txt` names blocks and items nobody may use in a world, or whose use is noted. It has the format of WorldGuard's file, and [`/soulguard import`](from-worldguard.md) takes that one over. There is none at first, and without one it costs nothing. `/soulguard reload` reads it again; with a mistake in it the old one stays in force, and the line is named.

```
# Only admins may handle these.
[tnt, lava_bucket, lava]
ignore-groups=admins
on-place=deny,tell,log
on-use=deny,tell
message=&cNo %s here, %name%!

[#logs]
on-break=log
comment=Is that the old forest?
```

A section begins with blocks and items between `[` and `]`: the game's names or tags with `#`. Most names from before Minecraft 1.13 are understood as well. Below it stands what happens.

| Event | When |
|---|---|
| `on-break` | the block is broken |
| `on-destroy-with` | any block is broken with the item in the hand |
| `on-place` | the block is placed; water and lava from a bucket are the blocks `water` and `lava` |
| `on-use` | a right click with the item, also on a being. A click that opens a door or chest does not use the item |
| `on-interact` | a right click on the block |
| `on-drop` | the item is dropped |
| `on-acquire` | the item is picked up, crafted or taken out of a container. What a player has already stays |
| `on-equip` | the armour is put on, also by a dispenser. Refused, it goes back into the inventory |
| `on-dispense` | a dispenser or dropper gives the item out |

| Action | What it does |
|---|---|
| `deny` | it does not happen |
| `allow` | it may happen; only for a whitelist |
| `tell` | the player reads `message`, or a text of ours |
| `notify` | whoever has the permission `soulguard.notify` reads who did it, what and where |
| `log` | the same goes to the console, and into files with `blacklist.logging.file.enable = true` |
| `kick`, `ban` | the player is sent away and reads `message` |

| Option | What it does |
|---|---|
| `ignore-groups` | the section is not about players in these permission groups |
| `ignore-perms` | nor about those with one of these permissions. Operators have every permission nobody has declared |
| `message` | the text for the player. `%s` is the item, `%name%` the player, colours are as in flags |
| `comment` | stands behind each note |

Several events, actions and names are separated by commas. If several sections name the same thing, all of them count.

**As a whitelist:** with `blacklist.use-as-whitelist = true` in [`config.toml`](reference.md#settings) everything is refused that has no `allow` for the event. To place a block, `on-use` and `on-place` need it for the block, and `on-interact` for the one it is placed against.

**Good to know**

- The same deed of the same player is noted once in 3 seconds; the next note counts what came in between (`blacklist.repeat-after-ms`).
- Log files are named by `blacklist.logging.file.path`. Nobody deletes old ones; a single one that grows beyond `max-size-mb` begins anew, and its content is kept once as `<file>.old`.
- Edits with SoulEdit are not asked about the blacklist, only about regions.
- Tags follow the data packs: after `/reload` a section is about what its tags have now. The console names a tag that is gone once.
- The WASM build needs the grant `players.kick` for `kick` and `ban`, and `server.access` for `ban`. Times in its log files are UTC.
