//! What the region wand tells about a block.

use soulguard_core::decide::{Here, Identity, Protection};
use soulguard_core::view::World;
use soulkit::message::{Message, Tone};
use soulkit::pos::BlockPos;

use super::bypass::bypass_node;
use crate::{access, look};

/// The regions at a block, those with the highest priority first, and whether the player may
/// build there. `passes` says whether regions do not hold the player up in this world.
pub fn ask_block(
    world: &World,
    identity: &dyn Identity,
    player: u128,
    at: BlockPos,
    passes: bool,
) -> Vec<Message> {
    if !world.is_open {
        let closed = Message::new("region.closed").arg(&*world.name);
        return vec![look::warning(closed)];
    }
    let here = Here::new(world, at);
    let found = here.regions();
    let found = found.filter_map(|number| Some(&world.regions.get(number)?.id));
    let names = found.map(|id| {
        let info = access::typed_anywhere(world, &format!("info {id}"));
        look::shows(look::name(id.as_str()), id.as_str(), info)
    });
    let regions = Message::new("region.info.line")
        .arg(look::label(Message::new("region.wand.regions")))
        .arg(look::list(names, "region.wand.none"))
        .tone(Tone::Neutral);
    let build = if Protection::new(world, identity).may_build(player, at) {
        Message::new("region.wand.may-build").tone(Tone::Neutral)
    } else {
        look::warning(Message::new("region.wand.may-not-build"))
    };
    let mut lines = vec![regions, build];
    if passes {
        let node = bypass_node(world);
        lines.push(look::hint(Message::new("region.info.bypass").arg(node)));
    }
    lines
}

#[cfg(test)]
mod tests {
    use soulkit::pos::BlockPos;

    use super::ask_block;
    use crate::testing::{Town, english, lines};

    #[test]
    fn it_tells_the_regions_and_whether_one_may_build() {
        let town = Town::new();
        town.region("town", 0, 99);
        town.region("inn", 0, 9);
        for line in ["setpriority inn 1", "addmember inn Ben"] {
            lines(&format!("/rg {line}"), &town.anna());
        }
        let ask = |player, at, passes| {
            let at = BlockPos::new(at, at, at);
            town.look(|world| ask_block(world, &town, player, at, passes))
                .iter()
                .map(|line| english().text(line))
                .collect::<Vec<_>>()
        };
        let both = "Regions at this block: inn, town";
        assert_eq!(ask(2, 5, false), [both, "You can build here."]);
        assert_eq!(ask(1, 5, false), [both, "You cannot build here."]);
        assert_eq!(ask(1, 5, true).len(), 3);
        let none = "Regions at this block: none";
        assert_eq!(ask(1, 200, false), [none, "You can build here."]);
        town.close();
        assert_eq!(ask(1, 5, false).len(), 1);
    }
}
