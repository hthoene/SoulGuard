//! Asks `SoulGuard` for regions and flags from another plugin, changes regions, and adds flags.
//!
//! ```no_run
//! use soulguard_api::sdk::{BlockPos, prelude::*};
//! use soulguard_api::{CROSSED, Change, Fault, SOULGUARD, Shape, change, flag_at};
//!
//! struct Shops;
//!
//! impl Plugin for Shops {
//!     fn load(load: &mut Load<Self>) -> Result<Self> {
//!         // Works without SoulGuard as well: then nobody crosses anything.
//!         CROSSED.listen(load, |_, _, step| {
//!             for region in &step.entered {
//!                 soulguard_api::sdk::info!("somebody has come into {region}");
//!             }
//!             Ok(())
//!         })?;
//!         Ok(Self)
//!     }
//! }
//!
//! /// Lets a shop to a player: a region of their own inside the mall.
//! fn let_shop(ctx: &Ctx<'_>, player: Uuid) -> Result<(), Fault> {
//!     let world = "minecraft:overworld";
//!     let area = Shape::Cuboid {
//!         world: world.to_owned(),
//!         corners: [BlockPos { x: 0, y: 60, z: 0 }, BlockPos { x: 9, y: 80, z: 9 }],
//!     };
//!     let shop = Change::make("shop-1").area(area).parent("mall").priority(1);
//!     change(ctx, world, vec![shop.add_member(player).flag("chest-access", "allow")])?;
//!     Ok(())
//! }
//!
//! /// Whether players may fight here. Without SoulGuard they may.
//! fn is_arena(ctx: &Ctx<'_>, player: Uuid, at: BlockPos) -> Result<bool, Fault> {
//!     match flag_at(ctx, "pvp", "minecraft:overworld", at, Some(player)) {
//!         Ok(value) => Ok(value.as_deref() != Some("deny")),
//!         Err(Fault::Missing(_)) => Ok(true),
//!         Err(fault) => Err(fault),
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! | | |
//! |---|---|
//! | [`regions_at`], [`REGIONS_AT`] | which regions are at a block, or at each of many |
//! | [`flag_at`], [`FLAGS_AT`] | what flags come to there, for a player or a stranger |
//! | [`is_allowed`], [`FLAGS_TEST`] | whether flags let somebody do something there: a player, a stranger, a member, an owner, a block elsewhere |
//! | [`Flag`], [`add_flags`] | flags of your own, which admins set like all others |
//! | [`region()`], [`regions`], [`List`] | regions with everything they have |
//! | [`change()`], [`Change`] | making, changing and removing regions, many as one |
//! | [`Change::expect`], [`Refused::conflicts`] | changing only what is still as you have seen it |
//! | [`ARE_SAVED`], [`SAVED`] | whether a change is on the disk |
//! | [`BYPASS`] | whether a player passes regions |
//! | [`REGION`], [`CROSS`], [`CROSSED`], [`PVP`] | events |
//! | [`SOULGUARD`] | calls the functions, and says whether `SoulGuard` is there |
//!
//! **Whether a player may build, use, hit or enter** asks [`sdk::services::may`], for whole boxes
//! `may_area`: whichever protection plugins there are answer it, and the bypass is part of it.
//!
//! **When a call goes wrong,** the [`Fault`] says how: [`Missing`](Fault::Missing) without `SoulGuard`,
//! [`Refused`](Fault::Refused) with the reason if the matter does not allow it, and
//! [`Failed`](Fault::Failed) for a mistake in the call. Nothing has changed in any of these cases,
//! unless the error [is unclear](Fault::is_unclear): then make the same changes again, with
//! [`IfExists::Replace`] instead of `Refuse`.
//!
//! **A WASM plugin** needs the consent of the operator for everything but [`REGIONS_AT`],
//! [`FLAGS_AT`] and [`FLAGS_TEST`]: `/wasm grant <plugin> plugins.call.soulguard`. If `SoulGuard` itself is the WASM build,
//! for those three as well.
//!
//! The crate has no logic: `SoulGuard` uses the same descriptions. `docs/api.md` in its repository is
//! made from them, for authors who use another language.

#![forbid(unsafe_code)]

mod change;
mod events;
mod flag;
mod here;
mod region;

use soulkit_api::Api;

pub use change::{
    ARE_SAVED, Act, CHANGE, Change, Changed, Changes, Children, IfExists, Kept, MOST_CHANGES, Seen,
    Unsure, change,
};
pub use events::{
    CROSS, CROSSED, Crossing, Fight, PVP, REGION, RegionChanged, SAVED, Saved, Way, What,
};
pub use flag::{FLAGS_VERSION, Flag, FlagValue, Kind, NewFlag, NewFlags, Place, State, add_flags};
pub use here::{
    At, BYPASS, Bypass, FLAGS_AT, FLAGS_TEST, Flags, MOST_PLACES, Names, Otherwise, Passing,
    REGIONS_AT, Standing, Test, Tested, Values, Worth, flag_at, is_allowed, regions_at,
};
pub use region::{GET, LIST, List, Part, Person, Region, Which, region, regions};
pub use soulkit_api::{
    By, Conflict, Fault, Page, Reason, Refused, Shape, Stored, Version, Versions, Who, Wrong, sdk,
    world_id,
};

/// The version of the interface, not that of the plugin.
pub const VERSION: (u32, u32) = (1, 2);

/// The functions of `SoulGuard`.
pub static SOULGUARD: Api = Api::new("soulguard", VERSION);

#[cfg(test)]
mod tests {
    use soulkit::testing::Reference;
    use soulkit_api::extension::describe;
    use soulkit_api::sdk::calls::Data;
    use soulkit_api::sdk::data;
    use soulkit_api::testing::Interface as _;
    use soulkit_api::{Unknown, Value};

    use super::*;

    const ABOUT: &str = "\
What other plugins can do with SoulGuard, for authors in any language. Plugins in Rust use the crate \
`soulguard-api`, whose documentation has an example; `examples/rent` is a whole plugin. What works \
without these functions, such as asking whether a player may build, is in \
[SoulGuard for other plugins](for-developers.md).

Version 1.2. A plugin calls the functions of the interface `soulguard` as Soulshale's guide for calls \
between plugins describes it.

- **Everything answers at once,** from any thread, and what was changed is seen by the next call.
- **A refusal** is an answer with the fields `refused` (a word), `text` (one sentence for a log) and \
  sometimes more. Nothing has changed then. `not-loaded`: the world is not loaded. `closed`: the file \
  with its regions is not read yet or has a mistake, and everything is refused there. `not-found`: \
  there is no such region or flag, as `what` says. `limit`: more than `limit` allows. `off`: the \
  operator does not want it, or there are no regions in this world to change. `offline`: the player is \
  not in the game. For changes also `exists`: the name is taken; `unreadable`: `field` names the text \
  that cannot be read; `global`: that is not possible with `__global__`; `circle`: a region would be \
  its own parent; `has-children`: say in `children` what happens to them; `conflict`: see \
  [Changing only what you have seen](#changing-only-what-you-have-seen). If one of the changes is to \
  blame, `index` says which one, from 0 on, and `field` which of its fields, such as `flags.pvp`.
- **Unknown fields and wrong values** are mistakes in the calling plugin: the call fails, and its text \
  names the field.
- **In a world where the settings switch regions off,** questions are answered as without any region.
- **An answer has at most about 512 KiB.** Beyond that `regions.at` and `flags.at` refuse with `limit`, \
  the number of places that fit; `regions.list` has parts anyway.
- **A WASM plugin** needs the consent of the operator for the restricted functions: \
  `/wasm grant <plugin> plugins.call.soulguard`. If SoulGuard itself is the WASM build, it needs it for \
  the open ones as well. Even then it sets no flags that run commands, unless \
  the setting `api.commands-from-sandbox` allows it.";

    const SEEING: &str = "\
Two plugins, or two people who use one, can change the same region. So that none of them overwrites the \
other unnoticed, say what you have seen:

1. `region.get` or `regions.list` with `versions: true` gives each value a version: \
   `\"versions\": { \"priority\": \"…\", \"flags\": \"…\", \"flags.pvp\": \"…\" }`.
2. `regions.change` takes them back in `expects`, for the values that matter to you: \
   `{ \"name\": \"inn\", \"do\": \"set\", \"flags\": { \"pvp\": \"deny\" }, \"expects\": { \"flags.pvp\": \"…\" } }`. \
   Somebody else may have changed another flag of the region meanwhile: that is no conflict.
3. With `versions: true` the answer has the new versions in `regions`. Keep them for the next change, and \
   for `regions.saved`.

- **Names of values:** `area`, `priority`, `parent`, `owners`, `members`, `flags` and `groups` for all of \
  them together, `flags.<name>` and `groups.<name>` for a single one.
- **Versions are only compared.** They are made of the content, so they stay the same after a restart, and \
  a value that was changed and changed back has the version it had. `none` is the version of what is not \
  there: a flag that is not set, or every value of a region that does not exist.
- **All are compared before the first change is made,** with the regions as they were before the call.
- **The refusal `conflict`** has a list `conflicts`, with `index`, `field`, `value` (missing if there is \
  none, or if it is too long to be told), `version` and `by` for each value that is another one. `by` \
  says who has changed it last, if that is known: `kind` is `plugin`, `player`, `console` or `file`, and \
  `id` the plugin or the UUID of the player. `left-out` says how many more there are if they are too many \
  for an answer.
- **Before you remove a region,** name all seven of the first line in `expects`. Then nothing goes that \
  you have not seen.

A change counts at once, and the file follows. `regions.saved` says of the versions a change has answered \
whether they are on the disk: `saved`, `waiting`, `failed` or `different`. The event `soulguard:saved` \
tells when it is worth asking. After `failed` SoulGuard goes on trying, unless somebody has edited \
`regions.yml` by hand: then `text` names the file beside it that has the regions, and an admin has to \
decide. If SoulGuard was loaded anew or the server has crashed, ask again with the same versions: \
`different` means that the change is lost, or that somebody has changed the value since.";

    const ADDING: &str = "\
A plugin adds flags by offering a small interface itself: `<its id>:soulguard`, version 1.0, with the one \
function below. SoulGuard finds it, whichever of the two starts first and whichever is loaded anew, and \
asks once each time. In Rust `add_flags` does that.

- **They are flags like all others:** `/rg flag` with suggestions, `/rg info`, `/rg flags`, permissions, \
  region groups, parents, `regions.yml`, `soulguard:region` and `%soulguard_flag_<flag>%`.
- **SoulGuard does nothing with them.** Ask with `flags.at` when it matters.
- **What is wrong with a flag** is a line on the console, and the others count all the same: a name that \
  is none, is one of SoulGuard's own or belongs to another plugin with another kind; a kind there is \
  not; a default that does not fit.
- **Two plugins with the same flag** share it if the kind is the same. Default, group and help are those \
  of whoever came first.
- **The function is open,** so no grant is needed. Only if both plugins are WASM builds and yours has \
  the grant `plugins.call.soulguard`, SoulGuard needs one in return: \
  `/wasm grant soulguard plugins.call.<plugin>`, and then `/soulguard reload`.";

    const EVENTS: &str = "\
Each event but `soulguard:saved` has two names, and a plugin listens to one of them. `soulguard:region-fields`, \
`soulguard:cross-fields`, `soulguard:crossed-fields` and `soulguard:pvp-fields` have the fields below, for \
every language. `soulguard:region`, `soulguard:cross`, `soulguard:crossed` and `soulguard:pvp` say the same \
as lines of `key=value`; [SoulGuard for other plugins](for-developers.md#events) describes them. The \
crate `soulguard-api` reads the lines and hands over the same fields.

- **Only SoulGuard can publish them.** A plugin can still fire an event with such a name, so look at \
  the source the server names, or subscribe with the flag `GENUINE`. The crate `soulguard-api` does it, \
  and so does the library for Java.
- **SoulGuard tells them only while somebody listens,** also what it would have to follow players for.
- **Who listens to the lines comes first.** If one of them cancels an event, it is decided, and those \
  who listen to the fields do not hear of it.
- **`regions.change` in a handler** answers `Busy`; call it later. A plugin hears of its own changes, too.
- **The interface has the names with fields since 1.1, and `soulguard:saved` since 1.2.** An older SoulGuard never tells them.";

    const AGENTS: &str = "\
The interface `soulguard:tools` has functions for AI agents, by the agreement `tools.md` of SoulKit: a \
plugin that lets agents onto the server finds them there with their descriptions and schemas. They only \
read, so agents change regions by no way that is not in the sections above.

- **`place`** names the regions at a block with owners, members and priority, and for each flag that \
  holds there the region whose value counts, why, and which regions set it in vain.
- **`may`** says whether a player may do something at a block, such as breaking, opening a chest or \
  entering, and which region and flag decide it. It asks what the protection itself asks, but not the \
  lists about single kinds of blocks, such as `allow-block-place`.
- **`flags`** says what flags mean, which values they take and what holds without them.
- **For a player** (`_by.player`) they tell only what that player could find out with `/rg info`: other \
  players cannot be asked about, and a region they may not look at is not named.
- **`place` and `may` name people,** so they refuse with `not-allowed` if no agent is named in \
  `_by.agent`. For a plugin in the sandbox there is `region.get`.";

    #[test]
    fn the_reference_is_up_to_date() {
        let mut page = Reference::plain("The interface of SoulGuard", ABOUT);
        page.section("Questions about a place", "");
        page.function(&REGIONS_AT);
        page.function(&FLAGS_AT);
        page.function(&FLAGS_TEST);
        page.function(&BYPASS);
        page.section("Regions", "");
        page.function(&GET);
        page.function(&LIST);
        page.function(&CHANGE);
        page.section("Changing only what you have seen", SEEING);
        page.function(&ARE_SAVED);
        page.section("Flags of your own", ADDING);
        page.function(&describe::<NewFlags>());
        page.section("Events", EVENTS);
        page.event(&REGION);
        page.event(&CROSS);
        page.event(&CROSSED);
        page.event(&PVP);
        page.event(&SAVED);
        page.section("For AI agents", AGENTS);
        page.check(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/api.md"));
    }

    #[test]
    fn a_change_says_only_what_is_to_change() {
        let sent = |change: Change| change.into_data();
        assert_eq!(
            sent(Change::set("inn").no_parent().no_flag("pvp").priority(0)),
            data!({ "name": "inn", "do": "set", "priority": 0, "parent": (), "flags": data!({ "pvp": () }) })
        );
        assert_eq!(
            sent(Change::remove("inn").children(Children::Keep)),
            data!({ "name": "inn", "do": "remove", "children": "keep" })
        );
        let read = |data: Data| Change::read(&data, Unknown::Refused);
        let template = read(data!({ "name": "inn", "do": "set", "area": () })).unwrap();
        assert!(matches!(template.area, Some(None)) && template.parent.is_none());
        let wrong = data!({ "name": "inn", "do": "set", "add-owners": data!(["Kim"]) });
        let wrong = read(wrong).unwrap_err();
        assert_eq!(wrong.field(), "add-owners[0]");
    }

    #[test]
    fn people_are_written_as_they_are_read() {
        let uuid = "069a79f4-44e9-4726-a5be-fca90e38aaf5";
        for text in [uuid, "n:kim", "g:vip"] {
            let person = Person::read(&data!(text), Unknown::Refused).unwrap();
            assert_eq!(person.to_string(), text);
        }
        let person = Person::read(&data!("team:red"), Unknown::Skipped);
        assert_eq!(person, Ok(Person::Other("team:red".to_owned())));
    }
}
