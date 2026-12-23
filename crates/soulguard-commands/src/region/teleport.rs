//! `/rg teleport`: takes a player to a region.

use std::sync::Arc;

use soulguard_core::flag::{self, Place, Value};
use soulguard_core::region::{Region, RegionId};
use soulguard_core::view::World as Around;
use soulkit::arguments;
use soulkit::command::{Failure, Outcome, Required, Setting, Switch};
use soulkit::message::Message;

use super::REGION;
use super::kind::{Known, World};
use crate::access::{self, On};
use crate::seen::Location;
use crate::{Command, Effect, SoulGuard, look};

const NODE: &str = "soulguard.region.teleport";
/// To the middle of a region.
const CENTER: &str = "soulguard.region.teleportcenter";

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(Known(&[NODE])),
        world: Option<Arc<str>> = Setting('w', World),
        spawn: bool = Switch('s'),
        center: bool = Switch('c'),
    }
}

pub const COMMAND: Command = Command::new(&["teleport", "tp"], NODE, |given, call| {
    let input = Input::read(given)?;
    let player = call.player()?;
    let world = access::world(call, input.world.as_ref())?;
    let on = access::region(call, world, &input.id)?;
    let name = || look::said(on.id().as_str());
    let to = match (input.spawn, input.center) {
        (true, true) => return Err(Message::new("region.teleport.both").into()),
        (false, true) => {
            if !on.may(call.caller(), CENTER) {
                return Err(access::no_permission(on.id()));
            }
            if !call.own().server.is_spectator(player) {
                return Err(Message::new("region.teleport.spectators").into());
            }
            let middle = middle(call.own().server.location(player), &on);
            middle.ok_or_else(|| Message::new("region.teleport.no-middle").arg(name()))?
        }
        (is_spawn, false) => {
            let flag = if is_spawn { flag::SPAWN } else { flag::TELEPORT };
            let Some(Value::Place(place)) = said(&on, flag) else {
                let what = Message::new("region.teleport.no-place");
                return Err(what.arg(name()).arg(flag.name()).into());
            };
            location(call.own().view.find(&place.world), &place)?
        }
    };
    let text = match said(&on, flag::TELEPORT_MESSAGE) {
        Some(Value::Text(text)) => Some(text),
        _ => None,
    };
    Ok(Outcome::Own(Effect::Teleport {
        to,
        line: Message::new("region.teleport.done").arg(name()),
        text,
    }))
})
.within(&REGION)
.asks_itself()
.text("region.teleport")
.takes(Input::PARAMS);

/// What the region or a parent sets a flag to.
fn said(on: &On<'_>, flag: flag::Flag) -> Option<Value> {
    let regions = &on.world.regions;
    let mut line = regions.line(on.number?);
    line.find_map(|(_, region): (_, &Region)| region.flags.get(flag))
}

fn location(world: Option<&Around>, place: &Place) -> Result<Location, Failure> {
    let world = world.ok_or_else(|| Message::new("region.no-world"))?;
    Ok(Location {
        world: world.key,
        at: place.at,
        yaw: place.yaw,
        pitch: place.pitch,
    })
}

/// The middle of the box around a region, looking as before; `None` without a place.
fn middle(now: Option<Location>, on: &On<'_>) -> Option<Location> {
    let area = on.region.shape.bounds()?;
    let half = |low: i32, high: i32| f64::midpoint(f64::from(low), f64::from(high) + 1.0);
    let (min, max) = (area.min(), area.max());
    Some(Location {
        world: on.world.key,
        at: [
            half(min.x, max.x),
            half(min.y, max.y),
            half(min.z, max.z),
        ],
        yaw: now.map_or(0.0, |now| now.yaw),
        pitch: now.map_or(0.0, |now| now.pitch),
    })
}

#[cfg(test)]
mod tests {
    use crate::Effect;
    use crate::testing::{Town, effect, lines};

    /// Where a line leads, with the text of the region.
    fn way(town: &Town, line: &str) -> Option<([f64; 3], f32, Option<String>)> {
        match effect(line, &town.anna()) {
            Some(Effect::Teleport { to, text, .. }) => {
                Some((to.at, to.yaw, text.map(|text| text.to_string())))
            }
            _ => None,
        }
    }

    #[test]
    fn it_leads_to_the_places_of_the_flags() {
        let town = Town::new();
        town.region("inn", 0, 9);
        assert_eq!(
            lines("/rg tp inn", &town.anna()),
            ["inn has no place to go to. Set one with: /rg flag inn teleport here"]
        );
        lines("/rg flag inn teleport 1.5,2,3.5,90,0", &town.anna());
        lines("/rg flag inn spawn 4,5,6", &town.anna());
        assert_eq!(way(&town, "/rg tp inn"), Some(([1.5, 2.0, 3.5], 90.0, None)));
        assert_eq!(way(&town, "/rg teleport inn -s"), Some(([4.0, 5.0, 6.0], 0.0, None)));
        lines("/rg flag inn teleport-message Hello", &town.anna());
        let hello = Some("Hello".to_owned());
        assert_eq!(way(&town, "/rg tp inn"), Some(([1.5, 2.0, 3.5], 90.0, hello.clone())));
        // From a parent as well.
        town.region("room", 1, 2);
        lines("/rg setparent room inn", &town.anna());
        assert_eq!(way(&town, "/rg tp room"), Some(([1.5, 2.0, 3.5], 90.0, hello)));
        let anna = town.anna_with(&["soulguard.region.teleport.room"]);
        assert_eq!(
            lines("/rg tp inn", &anna),
            ["You may not do this with the region inn."]
        );
    }

    #[test]
    fn the_middle_is_for_spectators() {
        let town = Town::new();
        town.region("inn", 0, 9);
        assert_eq!(
            lines("/rg tp inn -c", &town.anna()),
            ["Only spectators can go to the middle of a region."]
        );
        town.watch();
        // Anna looks west.
        assert_eq!(way(&town, "/rg tp inn -c"), Some(([5.0, 5.0, 5.0], 90.0, None)));
        assert_eq!(lines("/rg tp inn -c -s", &town.anna()), ["Give -s or -c, not both."]);
        assert_eq!(
            lines("/rg tp __global__ -c", &town.anna()),
            ["__global__ has no place, so it has no middle."]
        );
        let anna = town.anna_with(&["soulguard.region.teleport.inn"]);
        assert_eq!(
            lines("/rg tp inn -c", &anna),
            ["You may not do this with the region inn."]
        );
    }
}
