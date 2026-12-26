//! `/rg addmember`: makes players and groups members of a region.

use std::sync::Arc;

use soulguard_core::region::RegionId;
use soulkit::arguments;
use soulkit::command::{Many, Required, Setting, Switch};

use super::REGION;
use super::kind::{Known, Somebody, Typed, World};
use super::people::{self, Given, Named, Role};
use crate::{Command, SoulGuard};

pub const NODE: &str = "soulguard.region.addmember";

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(Known(&[NODE])),
        who: Vec<Typed> = Many(Somebody),
        world: Option<Arc<str>> = Setting('w', World),
        by_name: bool = Switch('n'),
    }
}

pub const COMMAND: Command = Command::new(&["addmember", "addmem", "am"], NODE, |given, call| {
    let input = Input::read(given)?;
    let given = Given {
        id: input.id,
        who: input.who,
        world: input.world,
        named: Named::from_switch(input.by_name),
    };
    people::put_in(call, Role::Member, given)
})
.within(&REGION)
.asks_itself()
.text("region.addmember")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::testing::{KIM, Town, lines};

    #[test]
    fn names_become_uuids_wherever_they_are_known() {
        let town = Town::new();
        town.region("inn", 0, 9);
        // Ben is online, Kim is not.
        let answer = lines("/rg am inn ben Kim g:Staff", &town.anna());
        assert_eq!(answer, ["Members added to inn: Ben, Kim, g:Staff."]);
        assert_eq!(
            town.show("inn"),
            format!("inn 0,0,0 9,9,9 members [2, {KIM}, staff]")
        );
        // Again, by UUID.
        let id = "00000000-0000-0000-0000-000000000002";
        let again = lines(&format!("/rg addmember inn {id}"), &town.anna());
        assert_eq!(again, ["Members added to inn: Ben."]);
        assert_eq!(
            town.show("inn"),
            format!("inn 0,0,0 9,9,9 members [2, {KIM}, staff]")
        );
    }

    #[test]
    fn a_name_that_nobody_has_changes_nothing() {
        let town = Town::new();
        town.region("inn", 0, 9);
        let answer = lines("/rg addmember inn Ben Nobody", &town.anna());
        assert_eq!(
            answer,
            ["There is no player with this name: Nobody. Nothing has changed."]
        );
        assert_eq!(town.show("inn"), "inn 0,0,0 9,9,9");
        let answer = lines("/rg addmember inn Nobody -n", &town.anna());
        assert_eq!(
            answer,
            [
                "Members added to inn: Nobody.",
                "Stored by name: whoever has this name later is meant as well."
            ]
        );
        let none = lines("/rg addmember inn", &town.anna());
        assert_eq!(none, ["Nobody is named. Name players, or permission groups as g:<group>."]);
    }

    #[test]
    fn people_of_the_whole_world_protect_it_and_groups_need_a_plugin() {
        let town = Town::new();
        town.without_groups();
        let answer = lines("/rg addmember __global__ g:staff", &town.anna());
        assert_eq!(
            answer,
            [
                "Members added to __global__: g:staff.",
                "No plugin has permission groups here, so g: means nobody.",
                "From now on only members can build outside of regions."
            ]
        );
        assert_eq!(town.show("__global__"), "__global__ nowhere members [staff]");
        lines("/rg removemember __global__ -a", &town.anna());
        assert_eq!(town.show("__global__"), "none");
    }
}
