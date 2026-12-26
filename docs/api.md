<!-- Written from the code by a test, see its end for how. Do not edit. -->

# The interface of SoulGuard

What other plugins can do with SoulGuard, for authors in any language. Plugins in Rust use the crate `soulguard-api`, whose documentation has an example; `examples/rent` is a whole plugin. What works without these functions, such as asking whether a player may build, is in [SoulGuard for other plugins](for-developers.md).

Version 1.2. A plugin calls the functions of the interface `soulguard` as Soulshale's guide for calls between plugins describes it.

- **Everything answers at once,** from any thread, and what was changed is seen by the next call.
- **A refusal** is an answer with the fields `refused` (a word), `text` (one sentence for a log) and sometimes more. Nothing has changed then. `not-loaded`: the world is not loaded. `closed`: the file with its regions is not read yet or has a mistake, and everything is refused there. `not-found`: there is no such region or flag, as `what` says. `limit`: more than `limit` allows. `off`: the operator does not want it, or there are no regions in this world to change. `offline`: the player is not in the game. For changes also `exists`: the name is taken; `unreadable`: `field` names the text that cannot be read; `global`: that is not possible with `__global__`; `circle`: a region would be its own parent; `has-children`: say in `children` what happens to them; `conflict`: see [Changing only what you have seen](#changing-only-what-you-have-seen). If one of the changes is to blame, `index` says which one, from 0 on, and `field` which of its fields, such as `flags.pvp`.
- **Unknown fields and wrong values** are mistakes in the calling plugin: the call fails, and its text names the field.
- **In a world where the settings switch regions off,** questions are answered as without any region.
- **An answer has at most about 512 KiB.** Beyond that `regions.at` and `flags.at` refuse with `limit`, the number of places that fit; `regions.list` has parts anyway.
- **A WASM plugin** needs the consent of the operator for the restricted functions: `/wasm grant <plugin> plugins.call.soulguard`. If SoulGuard itself is the WASM build, it needs it for the open ones as well. Even then it sets no flags that run commands, unless the setting `api.commands-from-sandbox` allows it.

## Questions about a place

### `regions.at`

Which regions a block belongs to. Open: every plugin may call it.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `world` | a text | not allowed | The id of the world, `minecraft:overworld`. |
| `at` | a block as `[x, y, z]` |  | One block. |
| `places` | a list, each a block as `[x, y, z]` |  | Up to 1000 blocks. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `regions` | a list, each a text |  | With `at`: the regions at the block, the highest priority first, equal ones by the alphabet. `__global__`, the region for the whole world, is never among them. |
| `places` | a list, each a list, each a text |  | With `places`: the same for each of the blocks. |

### `flags.at`

What flags come to at a place, decided as SoulGuard itself does: by priority, parents, groups and defaults. `not-found` if there is no such flag. Open: every plugin may call it.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `flags` | a list, each a text | not allowed | The names of the flags, such as `pvp`. |
| `world` | a text | not allowed | The id of the world. |
| `at` | a block as `[x, y, z]` |  | One block. |
| `places` | a list, each a block as `[x, y, z]` |  | Up to 1000 blocks. |
| `player` | a UUID as text |  | For whom; flags can hold for some people only. Missing: a stranger everywhere. That they may pass regions does not count, see `player.bypass`. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `flags` | fields with names of any kind, each a text |  | With `at`: each flag by its name, with its value as players type it; `null` if no region sets it and it has no default. |
| `places` | a list, each fields with names of any kind, each a text |  | With `places`: the same for each of the blocks. |

### `flags.test`

Whether somebody may do what asks these flags, decided as SoulGuard itself does for its own flags. `not-found` if there is no such flag. Open: every plugin may call it.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `flags` | a list, each a text | `[]` | The flags the deed asks, such as `chest-access`, all of the kind `state`. One deny refuses it, otherwise one allow permits it. Without any the right to build decides, and `build` among them means the same. |
| `world` | a text | not allowed | The id of the world. |
| `at` | a block as `[x, y, z]` |  | One block. |
| `places` | a list, each a block as `[x, y, z]` |  | Up to 1000 blocks. |
| `player` | a UUID as text |  | A player, in the game or not. That they may pass regions does not count, see `player.bypass`. |
| `standing` | a word |  | Somebody who is this in all regions. |
| `from` | a block as `[x, y, z]` |  | Something at this block of the same world does it, such as a piston or a machine: it belongs to the regions there. |
| `otherwise` | a word |  | What decides where no region sets one of the flags. Missing: as their defaults say, the right to build for most. |

Words of `standing`; later versions may have more:

- `stranger`: Neither owner nor member.
- `member`: A member of all regions, but owner of none.
- `owner`: An owner of all regions.

Words of `otherwise`; later versions may have more:

- `build`: Whether they may build there, which members may: as for breaking, placing and using.
- `allow`: It is allowed.
- `deny`: It is not.

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `allowed` | `true` or `false` |  | With `at`: whether they may there. |
| `places` | a list, each `true` or `false` |  | With `places`: the same for each of the blocks. |

### `player.bypass`

Whether a player may pass the regions of a world and has not switched that off. `offline` if they are not in the game. Restricted.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `player` | a UUID as text | not allowed | Who. They have to be in the game. |
| `world` | a text | not allowed | The id of the world. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `bypass` | `true` or `false` | not allowed | Whether regions do not hold them up in this world, except for fighting where `pvp` is deny. |

## Regions

### `region.get`

A region with everything it has. `not-found` if there is none of this name. Restricted.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `world` | a text | not allowed | The id of the world, `minecraft:overworld`. |
| `name` | a text | not allowed | The name of the region. |
| `versions` | `true` or `false` | `false` | Whether the answer has the versions of all values. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `name` | a text | not allowed | Its name. Upper and lower case make no difference between two names. |
| `area` | an area as text: `cuboid <world> x,y,z x,y,z` or `poly2d <world> min-y max-y x,z x,z x,z …` |  | Its blocks. Missing for a template and for `__global__`, the region for the whole world. |
| `priority` | a whole number | `0` | Its rank: the higher one decides. |
| `parent` | a text |  | The name of its parent. |
| `owners` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` | `[]` | Its owners. |
| `members` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` | `[]` | Its members who are no owners. |
| `flags` | fields with names of any kind, each a text | `{ }` | The flags it sets itself, without those of its parents: each by its name, with the value as players type it. |
| `groups` | fields with names of any kind, each a text | `{ }` | For whom flags hold, where that is not as usual for the flag: `all`, `members`, `owners`, `nonmembers` or `nonowners`. |
| `versions` | fields with names of any kind, each a version as text | `{ }` | Only in answers, if they were asked for: the versions of the parts above, by their names, and of each flag and group that is set, `flags.pvp`. `flags` stands for all flags together, and `groups` for all groups. What is not in it is not there: its version is `none`. |

### `regions.list`

The regions of a world by name, in parts. It looks at every region there, so it is nothing for each step of a player. Restricted.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `world` | a text | not allowed | The id of the world. |
| `area` | an area as text: `cuboid <world> x,y,z x,y,z` or `poly2d <world> min-y max-y x,z x,z x,z …` |  | Only those with a block in this area, which lies in the same world. |
| `owner` | a UUID as text |  | Only those this player owns, also through a permission group or a parent. |
| `member` | a UUID as text |  | Only those this player is a member or an owner of, also through a permission group or a parent. |
| `after` | a text |  | Only those behind this name, in the order of the alphabet: `next` of the part before. |
| `count` | a whole number | `100` | How many at most, up to 1000. There can be fewer although others follow. |
| `only` | a list, each a word |  | Only these parts of each region, and its name, which saves time. What is left out looks as if the region had none. Missing: everything. |
| `versions` | `true` or `false` | `false` | Whether each region has the versions of these parts. |

Words of `only`; later versions may have more:

- `area`: `area`.
- `priority`: `priority`.
- `parent`: `parent`.
- `owners`: `owners`.
- `members`: `members`.
- `flags`: `flags` and `groups`.

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `entries` | a list, each fields | not allowed | The entries. |
| `entries[].name` | a text | not allowed | Its name. Upper and lower case make no difference between two names. |
| `entries[].area` | an area as text: `cuboid <world> x,y,z x,y,z` or `poly2d <world> min-y max-y x,z x,z x,z …` |  | Its blocks. Missing for a template and for `__global__`, the region for the whole world. |
| `entries[].priority` | a whole number | `0` | Its rank: the higher one decides. |
| `entries[].parent` | a text |  | The name of its parent. |
| `entries[].owners` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` | `[]` | Its owners. |
| `entries[].members` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` | `[]` | Its members who are no owners. |
| `entries[].flags` | fields with names of any kind, each a text | `{ }` | The flags it sets itself, without those of its parents: each by its name, with the value as players type it. |
| `entries[].groups` | fields with names of any kind, each a text | `{ }` | For whom flags hold, where that is not as usual for the flag: `all`, `members`, `owners`, `nonmembers` or `nonowners`. |
| `entries[].versions` | fields with names of any kind, each a version as text | `{ }` | Only in answers, if they were asked for: the versions of the parts above, by their names, and of each flag and group that is set, `flags.pvp`. `flags` stands for all flags together, and `groups` for all groups. What is not in it is not there: its version is `none`. |
| `next` | a text |  | Behind which entry the list goes on. Missing in the last part. |

### `regions.change`

Makes, changes and removes regions, all or nothing. It counts at once, and the file follows some seconds later. A refusal says in `index` which change it is about, from 0 on, and in `field` which of its fields. Restricted. It changes something.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `world` | a text | not allowed | The id of the world, `minecraft:overworld`. |
| `changes` | a list, each fields | not allowed | Up to 1000, made one after the other. Only parents count at the end. |
| `changes[].name` | a text | not allowed | The name of the region: letters, digits and `_ , ' - + /`, at most 255. |
| `changes[].do` | a word | not allowed | What to do. `remove` takes only `children` besides. |
| `changes[].if-exists` | a word | `"refuse"` | With `make`: what happens if the region is there already. |
| `changes[].area` | an area as text: `cuboid <world> x,y,z x,y,z` or `poly2d <world> min-y max-y x,z x,z x,z …` |  | Its blocks, in the world of the call. `null` for none: a template, from which other regions inherit. `make` without it makes one, too. |
| `changes[].priority` | a whole number |  | Its rank. |
| `changes[].parent` | a text |  | The name of its parent, which another change of the same call may make; `null` for none. |
| `changes[].flags` | fields with names of any kind, each a text | `{ }` | Values of flags as players type them; `null` takes a flag and its group away. |
| `changes[].groups` | fields with names of any kind, each a text | `{ }` | For whom flags hold: `all`, `members`, `owners`, `nonmembers` or `nonowners`; `null` for the usual of the flag. They count after the values. |
| `changes[].owners` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` |  | All its owners, in place of those it had. |
| `changes[].members` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` |  | All its members, in place of those it had. |
| `changes[].remove-owners` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` | `[]` | Who is no owner any more. Whoever is none does not matter. |
| `changes[].add-owners` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` | `[]` | Who becomes an owner. Whoever is one does not matter. |
| `changes[].remove-members` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` | `[]` | Who is no member any more. |
| `changes[].add-members` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` | `[]` | Who becomes a member. |
| `changes[].children` | a word |  | With `remove`: what happens to its children. Missing: a region with children is not removed, and the call is refused with `has-children`. |
| `changes[].expects` | fields with names of any kind, each a version as text | `{ }` | What the caller has seen: versions of values of this region, by their names, as `region.get` gives them; `none` for what was not there. If one is another by now, the whole call is refused with `conflict`. Values that are not named here are not compared. |
| `versions` | `true` or `false` | `false` | Whether the answer has the versions of what was changed. |

Words of `changes[].do`; later versions may have more:

- `make`: Makes it.
- `set`: Changes what is given and leaves the rest. `__global__` is made if it is not there.
- `remove`: Removes it.

Words of `changes[].if-exists`; later versions may have more:

- `refuse`: The whole call is refused with `exists`.
- `keep`: It stays as it is.
- `replace`: The new one takes its place. Only the name and the children stay.

Words of `changes[].children`; later versions may have more:

- `remove`: They are removed as well, and their children too.
- `keep`: They stay, without a parent.

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `changed` | a whole number | not allowed | How many regions are new, different or gone. With 0 everything was so already. |
| `regions` | a list, each fields |  | If versions were asked for: for each change, in the same order, its region with the versions of what the change names, as they are after the call. Of a region that was made or removed all of them. If they are more than about 512 KiB, the last ones are missing. |
| `regions[].name` | a text | not allowed | The name of the region. |
| `regions[].versions` | fields with names of any kind, each a version as text | not allowed | Versions of its values, by their names, `flags.pvp`. |

## Changing only what you have seen

Two plugins, or two people who use one, can change the same region. So that none of them overwrites the other unnoticed, say what you have seen:

1. `region.get` or `regions.list` with `versions: true` gives each value a version: `"versions": { "priority": "…", "flags": "…", "flags.pvp": "…" }`.
2. `regions.change` takes them back in `expects`, for the values that matter to you: `{ "name": "inn", "do": "set", "flags": { "pvp": "deny" }, "expects": { "flags.pvp": "…" } }`. Somebody else may have changed another flag of the region meanwhile: that is no conflict.
3. With `versions: true` the answer has the new versions in `regions`. Keep them for the next change, and for `regions.saved`.

- **Names of values:** `area`, `priority`, `parent`, `owners`, `members`, `flags` and `groups` for all of them together, `flags.<name>` and `groups.<name>` for a single one.
- **Versions are only compared.** They are made of the content, so they stay the same after a restart, and a value that was changed and changed back has the version it had. `none` is the version of what is not there: a flag that is not set, or every value of a region that does not exist.
- **All are compared before the first change is made,** with the regions as they were before the call.
- **The refusal `conflict`** has a list `conflicts`, with `index`, `field`, `value` (missing if there is none, or if it is too long to be told), `version` and `by` for each value that is another one. `by` says who has changed it last, if that is known: `kind` is `plugin`, `player`, `console` or `file`, and `id` the plugin or the UUID of the player. `left-out` says how many more there are if they are too many for an answer.
- **Before you remove a region,** name all seven of the first line in `expects`. Then nothing goes that you have not seen.

A change counts at once, and the file follows. `regions.saved` says of the versions a change has answered whether they are on the disk: `saved`, `waiting`, `failed` or `different`. The event `soulguard:saved` tells when it is worth asking. After `failed` SoulGuard goes on trying, unless somebody has edited `regions.yml` by hand: then `text` names the file beside it that has the regions, and an admin has to decide. If SoulGuard was loaded anew or the server has crashed, ask again with the same versions: `different` means that the change is lost, or that somebody has changed the value since.

### `regions.saved`

Whether values are on the disk, by their versions. It waits for nothing, and knows it after SoulGuard was loaded anew or the server has crashed as well. Restricted.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `world` | a text | not allowed | The id of the world. |
| `regions` | a list, each fields | not allowed | Up to 1000, each with the versions that are meant, as `regions.change` has answered them. Empty for the whole world alone. |
| `regions[].name` | a text | not allowed | The name of the region. |
| `regions[].versions` | fields with names of any kind, each a version as text | not allowed | Versions of its values, by their names, `flags.pvp`. |

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `all` | `true` or `false` | not allowed | Whether everything in this world is on the disk. |
| `text` | a text |  | Why the last attempt to write the file has failed. Missing: it has not. |
| `regions` | a list, each a word | `[]` | For each of the regions, in the same order, what has become of those versions. |

Words of `regions`; later versions may have more:

- `saved`: They are on the disk.
- `waiting`: They count and will be written in a moment.
- `failed`: They count, but could not be written. It is tried again.
- `different`: They do not count any more: somebody has changed them since, or the server has crashed before they were written.

## Flags of your own

A plugin adds flags by offering a small interface itself: `<its id>:soulguard`, version 1.0, with the one function below. SoulGuard finds it, whichever of the two starts first and whichever is loaded anew, and asks once each time. In Rust `add_flags` does that.

- **They are flags like all others:** `/rg flag` with suggestions, `/rg info`, `/rg flags`, permissions, region groups, parents, `regions.yml`, `soulguard:region` and `%soulguard_flag_<flag>%`.
- **SoulGuard does nothing with them.** Ask with `flags.at` when it matters.
- **What is wrong with a flag** is a line on the console, and the others count all the same: a name that is none, is one of SoulGuard's own or belongs to another plugin with another kind; a kind there is not; a default that does not fit.
- **Two plugins with the same flag** share it if the kind is the same. Default, group and help are those of whoever came first.
- **The function is open,** so no grant is needed. Only if both plugins are WASM builds and yours has the grant `plugins.call.soulguard`, SoulGuard needs one in return: `/wasm grant soulguard plugins.call.<plugin>`, and then `/soulguard reload`.

### `describe`

What the plugin adds. Open: every plugin may call it.

Request: no fields.

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `flags` | a list, each fields | not allowed | The flags, at most 256. All plugins together can add about 110. |
| `flags[].name` | a text | not allowed | Its name: 1 to 64 ASCII letters, digits, `-` and `_`, a letter first, and not ending in `-group`. Begin it with the name of your plugin. |
| `flags[].kind` | a word | not allowed | What values it has. |
| `flags[].default` | a text |  | What holds where no region says anything, as players type it. Lists and places have none. |
| `flags[].group` | a text |  | For whom a value holds if the region does not say it: `all`, `members`, `owners`, `nonmembers` or `nonowners`. Missing: `all`. |
| `flags[].help` | a text | `""` | What it is about, in one sentence for admins, at most 256 letters. |

Words of `flags[].kind`; later versions may have more:

- `state`: `allow` or `deny`. Where several regions of the same priority say something, `deny` wins.
- `switch`: `true` or `false`.
- `whole`: A whole number.
- `decimal`: A number, `0.5`.
- `text`: Any text.
- `list`: Any words with commas between them. All regions that count are taken together.
- `place`: A place in the world of the region: `x,y,z` or `x,y,z,yaw,pitch`.

## Events

Each event but `soulguard:saved` has two names, and a plugin listens to one of them. `soulguard:region-fields`, `soulguard:cross-fields`, `soulguard:crossed-fields` and `soulguard:pvp-fields` have the fields below, for every language. `soulguard:region`, `soulguard:cross`, `soulguard:crossed` and `soulguard:pvp` say the same as lines of `key=value`; [SoulGuard for other plugins](for-developers.md#events) describes them. The crate `soulguard-api` reads the lines and hands over the same fields.

- **Only SoulGuard can publish them.** A plugin can still fire an event with such a name, so look at the source the server names, or subscribe with the flag `GENUINE`. The crate `soulguard-api` does it, and so does the library for Java.
- **SoulGuard tells them only while somebody listens,** also what it would have to follow players for.
- **Who listens to the lines comes first.** If one of them cancels an event, it is decided, and those who listen to the fields do not hear of it.
- **`regions.change` in a handler** answers `Busy`; call it later. A plugin hears of its own changes, too.
- **The interface has the names with fields since 1.1, and `soulguard:saved` since 1.2.** An older SoulGuard never tells them.

### `soulguard:region-fields`

Regions of a world have changed. The same as `soulguard:region`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `change` | a word | not allowed | What has become of it. |
| `world` | a text | not allowed | The id of the world. |
| `by` | a text |  | The id of the plugin that did it through this interface. `None` for commands and files. |
| `region` | fields |  | The region, unless it is about all of them. |
| `region.name` | a text | not allowed | Its name. Upper and lower case make no difference between two names. |
| `region.area` | an area as text: `cuboid <world> x,y,z x,y,z` or `poly2d <world> min-y max-y x,z x,z x,z …` |  | Its blocks. Missing for a template and for `__global__`, the region for the whole world. |
| `region.priority` | a whole number | `0` | Its rank: the higher one decides. |
| `region.parent` | a text |  | The name of its parent. |
| `region.owners` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` | `[]` | Its owners. |
| `region.members` | a list, each somebody as text: a UUID, `n:<name>` or `g:<permission group>` | `[]` | Its members who are no owners. |
| `region.flags` | fields with names of any kind, each a text | `{ }` | The flags it sets itself, without those of its parents: each by its name, with the value as players type it. |
| `region.groups` | fields with names of any kind, each a text | `{ }` | For whom flags hold, where that is not as usual for the flag: `all`, `members`, `owners`, `nonmembers` or `nonowners`. |
| `region.versions` | fields with names of any kind, each a version as text | `{ }` | Only in answers, if they were asked for: the versions of the parts above, by their names, and of each flag and group that is set, `flags.pvp`. `flags` stands for all flags together, and `groups` for all groups. What is not in it is not there: its version is `none`. |

Words of `change`; later versions may have more:

- `made`: It is new.
- `changed`: Something about it is different.
- `removed`: It is gone; what is told of it is the last there was.
- `all`: Regions were read from the file, or more than a hundred have changed at once. No region is named: ask for those that matter.

### `soulguard:cross-fields`

A player is about to come into a region or out of one. Cancelling keeps them back. The same as `soulguard:cross`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `player` | a UUID as text | not allowed | Who. |
| `way` | a word | not allowed | How. |
| `from-world` | a text |  | The id of the world they come from, if that is known. |
| `from` | a block as `[x, y, z]` |  | The block they come from, if that is known. |
| `world` | a text | not allowed | The id of the world they go to. |
| `to` | a block as `[x, y, z]` | not allowed | The block they go to. |
| `left` | a list, each a text | not allowed | The regions they leave. |
| `entered` | a list, each a text | not allowed | The regions they enter. |

Words of `way`; later versions may have more:

- `walk`: On foot, swimming, flying.
- `ride`: On or in something.
- `teleport`: By a teleport or a portal.
- `respawn`: After dying.

### `soulguard:crossed-fields`

A player has come into a region or out of one. The same as `soulguard:crossed`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `player` | a UUID as text | not allowed | Who. |
| `way` | a word | not allowed | How. |
| `from-world` | a text |  | The id of the world they come from, if that is known. |
| `from` | a block as `[x, y, z]` |  | The block they come from, if that is known. |
| `world` | a text | not allowed | The id of the world they go to. |
| `to` | a block as `[x, y, z]` | not allowed | The block they go to. |
| `left` | a list, each a text | not allowed | The regions they leave. |
| `entered` | a list, each a text | not allowed | The regions they enter. |

Words of `way`; later versions may have more:

- `walk`: On foot, swimming, flying.
- `ride`: On or in something.
- `teleport`: By a teleport or a portal.
- `respawn`: After dying.

### `soulguard:pvp-fields`

A region refuses that a player hurts another one. Cancelling permits it. The same as `soulguard:pvp`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `attacker` | a UUID as text | not allowed | Who hurts. |
| `victim` | a UUID as text | not allowed | Who is hurt. |
| `world` | a text | not allowed | The id of the world. |
| `at` | a block as `[x, y, z]` | not allowed | The place that refuses: that of the victim or, where nobody may hit from, of the attacker. |
| `region` | a text |  | The region that decides, if it is one. |

### `soulguard:saved`

The file with the regions of a world was written, or could not be. The second is told once and not for each attempt.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `world` | a text | not allowed | The id of the world. |
| `saved` | `true` or `false` | not allowed | Whether the regions are on the disk, as they were a moment ago. |
| `text` | a text |  | Why not. |

## For AI agents

The interface `soulguard:tools` has functions for AI agents, by the agreement `tools.md` of SoulKit: a plugin that lets agents onto the server finds them there with their descriptions and schemas. They only read, so agents change regions by no way that is not in the sections above.

- **`place`** names the regions at a block with owners, members and priority, and for each flag that holds there the region whose value counts, why, and which regions set it in vain.
- **`may`** says whether a player may do something at a block, such as breaking, opening a chest or entering, and which region and flag decide it. It asks what the protection itself asks, but not the lists about single kinds of blocks, such as `allow-block-place`.
- **`flags`** says what flags mean, which values they take and what holds without them.
- **For a player** (`_by.player`) they tell only what that player could find out with `/rg info`: other players cannot be asked about, and a region they may not look at is not named.
- **`place` and `may` name people,** so they refuse with `not-allowed` if no agent is named in `_by.agent`. For a plugin in the sandbox there is `region.get`.

---

Written with `UPDATE_REFERENCE=1 cargo test --package=soulguard-api reference`.
