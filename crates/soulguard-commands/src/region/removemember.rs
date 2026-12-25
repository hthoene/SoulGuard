//! `/rg removemember`: takes members away from a region.

use std::sync::Arc;

use soulguard_core::region::RegionId;
use soulkit::arguments;
use soulkit::command::{Many, Required, Setting, Switch};

use super::REGION;
use super::kind::{Known, Somebody, Typed, World};
use super::people::{self, Given, Named, Role};
use crate::{Command, SoulGuard};

pub const NODE: &str = "soulguard.region.removemember";

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(Known(&[NODE])),
        who: Vec<Typed> = Many(Somebody),
        world: Option<Arc<str>> = Setting('w', World),
        all: bool = Switch('a'),
        by_name: bool = Switch('n'),
    }
}

pub const COMMAND: Command = Command::new(&["removemember", "remmember", "removemem", "remmem", "rm"], NODE, |given, call| {
    let input = Input::read(given)?;
    let given = Given {
        id: input.id,
        who: input.who,
        world: input.world,
        named: Named::from_switch(input.by_name),
    };
    people::take_out(call, Role::Member, given, input.all)
})
.within(&REGION)
.asks_itself()
.text("region.removemember")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn some_go_or_all() {
        let town = Town::new();
        town.region("inn", 0, 9);
        lines("/rg addmember inn Ben Kim", &town.anna());
        lines("/rg addmember inn Old g:staff -n", &town.anna());
        let answer = lines("/rg rm inn Ben OLD Anna", &town.anna());
        assert_eq!(
            answer,
            [
                "Members removed from inn: Ben, OLD.",
                "These are no members of inn: Anna."
            ]
        );
        assert_eq!(lines("/rg remmem inn -a", &town.anna()), ["inn has no members any more."]);
        assert_eq!(town.show("inn"), "inn 0,0,0 9,9,9");
        let none = lines("/rg remmember inn", &town.anna());
        assert_eq!(none, ["Nobody is named. Name players, or permission groups as g:<group>, or type -a for all."]);
    }
}
