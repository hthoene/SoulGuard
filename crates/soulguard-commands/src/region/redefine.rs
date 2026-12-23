//! `/rg redefine`: gives a region another place. Everything else about it stays.

use std::sync::Arc;

use soulguard_core::region::{RegionId, Shape};
use soulkit::arguments;
use soulkit::command::{Outcome, Required, Setting, Switch};
use soulkit::message::Message;
use soulkit::pos::BlockBox;

use super::REGION;
use super::area;
use super::kind::{Corners, Known, World};
use crate::seen::{find, refused};
use crate::{Command, Effect, SoulGuard, access, look};

const NODE: &str = "soulguard.region.redefine";

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(Known(&[NODE])),
        world: Option<Arc<str>> = Setting('w', World),
        template: bool = Switch('g'),
        corners: Option<BlockBox> = Setting('b', Corners),
    }
}

pub const COMMAND: Command = Command::new(&["redefine", "update", "move"], NODE, |given, call| {
    let input = Input::read(given)?;
    let world = access::world(call, input.world.as_ref())?;
    let on = access::region(call, world, &input.id)?;
    let id = on.id();
    if id.is_global() {
        return Err(refused(soulguard_core::set::Refused::Global, id.as_str()).into());
    }
    let shape = area::wanted(call, world, input.template, input.corners)?;
    let overlaps = call.own().change(world.key, |regions| {
        let number = find(regions, id)?;
        regions
            .change(number, |region| region.shape = shape.clone())
            .map_err(|why| refused(why, id.as_str()))?;
        Ok(area::overlaps(regions, id))
    })?;
    let name = look::said(id.as_str());
    let mut lines = vec![match shape {
        Shape::Nowhere => Message::new("region.redefine.template").arg(name),
        _ => Message::new("region.redefine.done")
            .arg(name)
            .arg(area::size(&shape)),
    }];
    lines.extend(overlaps);
    Ok(match shape.bounds() {
        Some(area) => Outcome::Own(Effect::AtSpawn {
            world: world.key,
            area,
            lines,
        }),
        None => lines.into(),
    })
})
.within(&REGION)
.asks_itself()
.text("region.redefine")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn only_the_place_changes() {
        let town = Town::new();
        town.region("inn", 0, 9);
        lines("/rg addmember inn Ben", &town.anna());
        lines("/rg setpriority inn 5", &town.anna());
        let answer = lines("/rg move inn -b 1,2,3,3,2,1", &town.anna());
        assert_eq!(answer, ["inn has another place now: 3 × 1 × 3 blocks, 9 in all."]);
        assert_eq!(town.show("inn"), "inn 1,2,1 3,2,3 priority 5 members [2]");
        lines("/rg redefine inn -g", &town.anna());
        assert_eq!(town.show("inn"), "inn nowhere priority 5 members [2]");
    }

    #[test]
    fn it_needs_a_region_and_the_permission_for_it() {
        let town = Town::new();
        town.region("inn", 0, 9);
        let anna = town.anna();
        let answer = lines("/rg redefine inm -g", &anna);
        assert_eq!(
            answer[..2],
            [
                "There is no region inm here. Perhaps you mean: inn",
                "/region redefine inm ← here -g"
            ]
        );
        let anna = town.anna_with(&["soulguard.region.redefine.inn"]);
        assert_eq!(lines("/rg redefine inn -g", &anna).len(), 1);
        let anna = town.anna_with(&["soulguard.region.redefine.own.inn"]);
        let answer = lines("/rg redefine INN -g", &anna);
        assert_eq!(answer, ["You may not do this with the region inn."]);
    }
}
