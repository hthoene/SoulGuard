//! `/rg removeowner`: takes owners away from a region.

use std::sync::Arc;

use soulguard_core::region::RegionId;
use soulkit::arguments;
use soulkit::command::{Many, Required, Setting, Switch};

use super::REGION;
use super::kind::{Known, Somebody, Typed, World};
use super::people::{self, Given, Named, Role};
use crate::{Command, SoulGuard};

pub const NODE: &str = "soulguard.region.removeowner";

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(Known(&[NODE])),
        who: Vec<Typed> = Many(Somebody),
        world: Option<Arc<str>> = Setting('w', World),
        all: bool = Switch('a'),
        by_name: bool = Switch('n'),
    }
}

pub const COMMAND: Command = Command::new(&["removeowner", "remowner", "ro"], NODE, |given, call| {
    let input = Input::read(given)?;
    let given = Given {
        id: input.id,
        who: input.who,
        world: input.world,
        named: Named::from_switch(input.by_name),
    };
    people::take_out(call, Role::Owner, given, input.all)
})
.within(&REGION)
.asks_itself()
.text("region.removeowner")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn owners_may_be_allowed_to_change_only_their_own() {
        let town = Town::new();
        town.region("inn", 0, 9);
        town.region("mill", 20, 29);
        lines("/rg addowner inn Anna Ben", &town.anna());
        let anna = || town.anna_with(&["soulguard.region.removeowner.own.inn"]);
        assert_eq!(lines("/rg ro inn Ben", &anna()), ["Owners removed from inn: Ben."]);
        let other = lines("/rg ro mill Ben", &anna());
        assert_eq!(other, ["You may not do this with the region mill."]);
        lines("/rg removeowner inn Anna", &anna());
        let after = lines("/rg removeowner inn -a", &anna());
        assert_eq!(after, ["You may not do this with the region inn."]);
    }
}
