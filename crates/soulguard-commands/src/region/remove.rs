//! `/rg remove`: removes a region.

use std::sync::Arc;

use soulguard_core::region::RegionId;
use soulguard_core::set::Children;
use soulkit::arguments;
use soulkit::command::{Required, Setting, Switch};
use soulkit::message::Message;

use super::REGION;
use super::kind::{Known, World};
use crate::seen::{find, refused};
use crate::{Command, SoulGuard, access, look};

const NODE: &str = "soulguard.region.remove";

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(Known(&[NODE])),
        world: Option<Arc<str>> = Setting('w', World),
        children: bool = Switch('f'),
        release: bool = Switch('u'),
    }
}

pub const COMMAND: Command =
    Command::new(&["remove", "rem", "delete", "del"], NODE, |given, call| {
        let input = Input::read(given)?;
        let children = match (input.children, input.release) {
            (true, true) => return Err(Message::new("region.remove.both").into()),
            (true, false) => Children::Remove,
            (false, true) => Children::Release,
            (false, false) => Children::Refuse,
        };
        let world = access::world(call, input.world.as_ref())?;
        let on = access::region(call, world, &input.id)?;
        let id = on.id();
        let gone = call.own().change(world.key, |regions| {
            let number = find(regions, id)?;
            regions
                .remove(number, children)
                .map_err(|why| refused(why, id.as_str()))
        })?;
        let name = look::name(id.as_str());
        Ok(if id.is_global() {
            Message::new("region.remove.global").arg(name)
        } else if gone > 1 {
            Message::new("region.remove.children")
                .arg(name)
                .arg(look::value(gone - 1))
        } else {
            Message::new("region.remove.done").arg(name)
        }
        .into())
    })
    .within(&REGION)
    .asks_itself()
    .text("region.remove")
    .takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn children_go_or_stay_as_the_sender_says() {
        let town = Town::new();
        for id in ["town", "a", "b"] {
            town.region(id, 0, 9);
        }
        lines("/rg setparent a town", &town.anna());
        lines("/rg setparent b a", &town.anna());
        let refused = lines("/rg remove town", &town.anna());
        assert_eq!(
            refused,
            ["town has children. -f removes them as well, -u lets them stay without a parent."]
        );
        let both = lines("/rg remove town -fu", &town.anna());
        assert_eq!(both, ["Give -f or -u, not both."]);
        assert_eq!(lines("/rg del town -u", &town.anna()), ["town is removed."]);
        assert_eq!(town.show("a"), "a 0,0,0 9,9,9");
        let answer = lines("/rg rem a -f", &town.anna());
        assert_eq!(answer, ["a is removed, and so are the regions below it (1)."]);
        assert_eq!(town.show("b"), "none");
    }

    #[test]
    fn removing_the_whole_world_empties_it() {
        let town = Town::new();
        lines("/rg flag __global__ pvp deny", &town.anna());
        let answer = lines("/rg remove __global__", &town.anna());
        assert_eq!(answer, ["__global__ is empty again."]);
        assert_eq!(town.show("__global__"), "none");
        // Also if it was before.
        let again = lines("/rg remove __global__", &town.anna());
        assert_eq!(again, ["There is no region __global__ here."]);
    }
}
