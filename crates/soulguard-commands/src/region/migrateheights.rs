//! `/rg migrateheights`: lets regions from the time before higher worlds reach their borders again.

use std::sync::Arc;

use soulguard_core::region::Region;
use soulguard_core::set::RegionSet;
use soulguard_core::view::WorldKey;
use soulkit::arguments;
use soulkit::command::{Caller, Setting};
use soulkit::message::Message;

use super::REGION;
use super::kind::World;
use crate::seen::refused;
use crate::{later, Answer, Command, SoulGuard, access, look};

/// The lowest and the highest block of worlds before Minecraft 1.18.
const OLD: [i32; 2] = [0, 255];

arguments! {
    struct Input for SoulGuard {
        world: Option<Arc<str>> = Setting('w', World),
    }
}

pub const COMMAND: Command = Command::new(
    &["migrateheights"],
    "soulguard.region.migrateheights",
    |given, call| {
        let input = Input::read(given)?;
        let world = access::world(call, input.world.as_ref())?;
        let key = world.key;
        let work = Message::new("admin.running.heights").arg(&*world.name);
        Ok(later(call.own(), work, move |caller| migrate(caller, key)))
    },
)
.within(&REGION)
.text("region.migrateheights")
.takes(Input::PARAMS);

/// Touches files.
fn migrate(caller: &dyn Caller<SoulGuard>, key: WorldKey) -> Answer {
    let own = caller.own();
    let world = own.open(key)?;
    let borders = own.server.heights(key);
    let borders = borders.ok_or_else(|| Message::new("region.no-world"))?;
    let name = || look::said(&*world.name);
    if !world.regions.iter().any(|(_, region)| is_old(region, borders)) {
        return Ok(Message::new("region.migrateheights.none").arg(name()).into());
    }
    own.server.back_up(key)?;
    let count = own.change(key, |regions| stretch(regions, borders))?;
    let done = Message::new("region.migrateheights.done");
    let [low, high] = borders;
    Ok(done.arg(name()).arg(low).arg(high).arg(count).into())
}

/// Whether a region reached from border to border and does not any more.
fn is_old(region: &Region, [low, high]: [i32; 2]) -> bool {
    region.shape.bounds().is_some_and(|area| {
        let [from, to] = [area.min().y, area.max().y];
        from <= OLD[0] && to >= OLD[1] && (from > low || to < high)
    })
}

/// Stretches all old regions and answers how many there were.
fn stretch(regions: &mut RegionSet, borders: [i32; 2]) -> Result<usize, Message> {
    let old = regions.iter().filter(|(_, region)| is_old(region, borders));
    let old: Vec<_> = old.map(|(number, _)| number).collect();
    for &number in &old {
        regions
            .change(number, |region| {
                if let Some(area) = region.shape.bounds() {
                    let low = area.min().y.min(borders[0]);
                    let high = area.max().y.max(borders[1]);
                    region.shape = region.shape.between(low, high);
                }
            })
            .map_err(|why| refused(why, ""))?;
    }
    Ok(old.len())
}

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn only_regions_from_border_to_border_are_stretched() {
        let town = Town::new();
        let anna = || town.anna();
        lines("/rg define a -b 0,0,0,9,255,9", &anna());
        lines("/rg define b -b 0,1,0,9,255,9", &anna());
        lines("/rg define c -b 0,-10,0,9,400,9", &anna());
        lines("/rg define d -g", &anna());
        town.select(Some("poly2d minecraft:overworld 0 256 0,0 9,0 0,9"));
        lines("/rg define e", &anna());
        assert_eq!(
            lines("/rg migrateheights", &anna()),
            ["Regions of world that reach from border to border again, from -64 to 319: 3."]
        );
        assert_eq!(town.backups(), 1);
        for (id, shown) in [
            ("a", "a 0,-64,0 9,319,9"),
            ("b", "b 0,1,0 9,255,9"),
            ("c", "c 0,-64,0 9,400,9"),
            ("e", "e 0,-64,0 9,319,9"),
        ] {
            assert_eq!(town.show(id), shown);
        }
        assert_eq!(
            lines("/rg migrateheights -w world", &town.console()),
            ["No region of world has the old heights from 0 to 255."]
        );
        assert_eq!(town.backups(), 1);
        assert_eq!(
            lines("/rg migrateheights", &town.console()),
            ["Which world? Name it with -w."]
        );
    }
}
