//! `/rg setparent`: lets a region take over people and flags from another one.

use std::sync::Arc;

use soulguard_core::region::RegionId;
use soulguard_core::set::Refused;
use soulkit::arguments;
use soulkit::command::{Optional, Required, Setting};
use soulkit::message::Message;

use super::REGION;
use super::kind::{Known, World};
use super::setpriority::covered;
use crate::seen::{find, refused};
use crate::{Command, SoulGuard, access, look};

const NODE: &str = "soulguard.region.setparent";

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(Known(&[NODE])),
        parent: Option<RegionId> = Optional(Known(&[NODE])),
        world: Option<Arc<str>> = Setting('w', World),
    }
}

pub const COMMAND: Command = Command::new(&["setparent", "parent", "par"], NODE, |given, call| {
    let input = Input::read(given)?;
    let world = access::world(call, input.world.as_ref())?;
    let on = access::region(call, world, &input.id)?;
    let id = on.id();
    if id.is_global() {
        return Err(refused(Refused::Global, id.as_str()).into());
    }
    let parent = input.parent.as_ref();
    if let Some(parent) = parent.filter(|parent| parent.is_global()) {
        return Err(refused(Refused::Global, parent.as_str()).into());
    }
    let parent = parent.map(|parent| access::region(call, world, parent));
    let parent = parent.transpose()?;
    let parent = parent.as_ref().map(access::On::id);
    let covered = call.own().change(world.key, |regions| {
        let number = find(regions, id)?;
        let above = parent.map(|parent| find(regions, parent)).transpose()?;
        let named = parent.unwrap_or(id).as_str();
        regions
            .set_parent(number, above)
            .map_err(|why| refused(why, named))?;
        Ok(covered(regions, number))
    })?;
    let name = look::said(id.as_str());
    let mut lines = vec![match parent {
        Some(parent) => Message::new("region.setparent.done")
            .arg(name)
            .arg(look::said(parent.as_str())),
        None => Message::new("region.setparent.none").arg(name),
    }];
    lines.extend(covered);
    Ok(lines.into())
})
.within(&REGION)
.asks_itself()
.text("region.setparent")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn a_parent_is_set_and_taken_away() {
        let town = Town::new();
        town.region("town", 0, 99);
        town.region("inn", 0, 9);
        let answer = lines("/rg par inn TOWN", &town.anna());
        assert_eq!(answer, ["town is the parent of inn now."]);
        assert_eq!(town.show("inn"), "inn 0,0,0 9,9,9 parent town");
        let circle = lines("/rg setparent town inn", &town.anna());
        assert_eq!(circle, ["inn cannot be the parent here, that would make a circle."]);
        let global = lines("/rg setparent inn __global__", &town.anna());
        assert!(global[0].starts_with("__global__ is the whole world"), "{global:?}");
        assert_eq!(lines("/rg parent inn", &town.anna()), ["inn has no parent now."]);
        assert_eq!(town.show("inn"), "inn 0,0,0 9,9,9");
    }

    #[test]
    fn the_parent_needs_the_permission_as_well() {
        let town = Town::new();
        town.region("town", 0, 99);
        town.region("inn", 0, 9);
        let anna = town.anna_with(&["soulguard.region.setparent.inn"]);
        let answer = lines("/rg setparent inn town", &anna);
        assert_eq!(answer, ["You may not do this with the region town."]);
    }
}
