//! `/rg setpriority`: sets a region's rank among those it overlaps.

use std::sync::Arc;

use soulguard_core::region::RegionId;
use soulguard_core::set::{RegionNo, RegionSet};
use soulkit::arguments;
use soulkit::command::kind::Whole;
use soulkit::command::{Required, Setting};
use soulkit::message::Message;

use super::REGION;
use super::kind::{Known, World};
use crate::seen::{find_or_global, refused};
use crate::{Command, SoulGuard, access, look};

const NODE: &str = "soulguard.region.setpriority";

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(Known(&[NODE])),
        priority: i32 = Required(Whole(i32::MIN, i32::MAX)),
        world: Option<Arc<str>> = Setting('w', World),
    }
}

pub const COMMAND: Command =
    Command::new(&["setpriority", "priority", "pri"], NODE, |given, call| {
        let input = Input::read(given)?;
        let world = access::world(call, input.world.as_ref())?;
        let on = access::region(call, world, &input.id)?;
        let id = on.id();
        let covered = call.own().change(world.key, |regions| {
            let number = find_or_global(regions, id)?;
            regions
                .change(number, |region| region.priority = input.priority)
                .map_err(|why| refused(why, id.as_str()))?;
            let mut line = vec![number];
            line.extend(regions.children(number));
            Ok(line.into_iter().find_map(|child| covered(regions, child)))
        })?;
        let mut lines = vec![
            Message::new("region.setpriority.done")
                .arg(look::name(id.as_str()))
                .arg(look::value(input.priority)),
        ];
        lines.extend(covered);
        Ok(lines.into())
    })
    .within(&REGION)
    .asks_itself()
    .text("region.setpriority")
    .takes(Input::PARAMS);

/// Warns if the parent of a region has a higher priority, so that the region says nothing where
/// both are.
pub fn covered(regions: &RegionSet, child: RegionNo) -> Option<Message> {
    let parent = regions.get(regions.parent(child)?)?;
    let child = regions.get(child)?;
    (parent.priority > child.priority).then(|| {
        look::warning(
            Message::new("region.setpriority.covered")
                .arg(look::name(parent.id.as_str()))
                .arg(look::name(child.id.as_str())),
        )
    })
}

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn a_parent_above_its_child_is_told() {
        let town = Town::new();
        town.region("town", 0, 99);
        town.region("inn", 0, 9);
        let warning = "town has a higher priority than its child inn, so what inn says does not count where both are.";
        lines("/rg setparent inn town", &town.anna());
        let answer = lines("/rg pri town 3", &town.anna());
        assert_eq!(answer, ["town has the priority 3 now.", warning]);
        let answer = lines("/rg priority inn 2", &town.anna());
        assert_eq!(answer[1], warning);
        assert_eq!(lines("/rg setpriority inn 3", &town.anna()).len(), 1);
        lines("/rg setparent inn", &town.anna());
        lines("/rg setpriority inn -2147483648", &town.anna());
        assert_eq!(town.show("inn"), "inn 0,0,0 9,9,9 priority -2147483648");
        assert_eq!(lines("/rg setparent inn town", &town.anna())[1], warning);
    }
}
