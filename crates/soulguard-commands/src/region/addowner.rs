//! `/rg addowner`: makes players and groups owners of a region.

use std::sync::Arc;

use soulguard_core::region::RegionId;
use soulkit::arguments;
use soulkit::command::{Many, Required, Setting, Switch};

use super::REGION;
use super::kind::{Known, Somebody, Typed, World};
use super::people::{self, Given, Named, Role};
use crate::{Command, SoulGuard};

pub const NODE: &str = "soulguard.region.addowner";

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(Known(&[NODE])),
        who: Vec<Typed> = Many(Somebody),
        world: Option<Arc<str>> = Setting('w', World),
        by_name: bool = Switch('n'),
    }
}

pub const COMMAND: Command = Command::new(&["addowner", "ao"], NODE, |given, call| {
    let input = Input::read(given)?;
    let given = Given {
        id: input.id,
        who: input.who,
        world: input.world,
        named: Named::from_switch(input.by_name),
    };
    people::put_in(call, Role::Owner, given)
})
.within(&REGION)
.asks_itself()
.text("region.addowner")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn owners_can_be_limited_like_claims() {
        let town = Town::new();
        for id in ["a", "b", "c"] {
            town.region(id, 0, 9);
        }
        let limited = || town.anna().without("soulguard.region.unlimited");
        let add = |line: &str| lines(&format!("/rg addowner {line}"), &limited()).remove(0);
        assert_eq!(add("a Ben"), "Owners added to a: Ben.");
        town.settings(|settings| {
            settings.strict.limit_added_owners = true;
            let counts = &mut settings.regions.max_region_count_per_player;
            counts.insert("default".to_owned(), 1);
        });
        let full = "Ben owns as many regions here as they can claim: 1. Nobody was added.";
        assert_eq!(add("b Kim Ben"), full);
        assert_eq!(town.show("b"), "b 0,0,0 9,9,9");
        assert_eq!(add("a Ben Kim"), "Owners added to a: Ben, Kim.");
        // By name as well, but groups have no limit.
        assert_eq!(add("b -n Dan g:staff"), "Owners added to b: Dan, g:staff.");
        assert!(add("c -n dan").starts_with("dan owns as many"));
        assert_eq!(add("c g:staff"), "Owners added to c: g:staff.");
        lines("/rg addmember c Ben", &limited());
        assert_eq!(lines("/rg addowner c Ben", &town.anna())[0], "Owners added to c: Ben.");
    }

    #[test]
    fn a_world_can_have_no_regions() {
        let town = Town::new();
        town.settings(|settings| settings.regions.enable = false);
        let off = "There are no regions in world: regions.enable is off in the settings.";
        assert_eq!(lines("/rg define a -g", &town.anna()), [off]);
    }
}
