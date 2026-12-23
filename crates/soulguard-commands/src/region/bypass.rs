//! `/rg bypass`: whether regions hold up a player who has the permission to pass them.

use soulguard_core::view::{View, World};
use soulkit::arguments;
use soulkit::command::kind::SWITCH;
use soulkit::command::{Optional, Outcome};
use soulkit::message::Message;

use super::REGION;
use crate::{Command, SoulGuard, access, look};

arguments! {
    struct Input for SoulGuard {
        state: Option<bool> = Optional(SWITCH),
    }
}

pub const COMMAND: Command = Command::new(
    &["bypass", "toggle-bypass"],
    "soulguard.region.toggle-bypass",
    |given, call| {
        let input = Input::read(given)?;
        let player = call.player()?;
        let own = call.own();
        let may = |node: &str| access::holds(call.caller(), node);
        if !may_bypass(&own.view, may) {
            return Err(Message::new("region.bypass.no-permission").into());
        }
        let is_on = input.state.unwrap_or_else(|| !own.server.bypass(player));
        own.server.set_bypass(player, is_on);
        let mut lines = vec![bypass_status(is_on)];
        let here = call.caller().world().and_then(|id| own.server.world(&id));
        if is_on
            && let Some(world) = here.and_then(|key| own.view.world(key))
            && !may(&bypass_node(world))
        {
            let line = Message::new("region.bypass.not-here").arg(&*world.name);
            lines.push(look::warning(line));
        }
        Ok(Outcome::from(lines))
    },
)
.within(&REGION)
.text("region.bypass")
.takes(Input::PARAMS);

/// The permission to pass the regions of a world.
pub fn bypass_node(world: &World) -> String {
    format!("soulguard.region.bypass.{}", world.name.to_lowercase())
}

/// Whether somebody with these permissions may pass the regions of any world.
pub fn may_bypass(view: &View, may: impl Fn(&str) -> bool) -> bool {
    view.worlds().any(|world| may(&bypass_node(world)))
}

/// Whether regions hold up a player who may pass them, as they are told.
pub fn bypass_status(is_on: bool) -> Message {
    Message::new(if is_on {
        "region.bypass.on"
    } else {
        "region.bypass.off"
    })
}

#[cfg(test)]
mod tests {
    use crate::testing::{Town, console, lines};

    const ON: &str = "Regions do not hold you up now. /rg bypass off changes that.";
    const OFF: &str = "Regions hold you up like everybody else now. /rg bypass on changes that.";

    #[test]
    fn it_switches_and_info_knows() {
        let town = Town::new();
        town.region("inn", 0, 9);
        let is_told = || {
            let info = lines("/rg info inn", &town.anna());
            info.iter().any(|line| line.starts_with("No region holds you up"))
        };
        assert!(is_told());
        assert_eq!(lines("/rg bypass", &town.anna()), [OFF]);
        assert!(!is_told());
        assert_eq!(lines("/rg toggle-bypass off", &town.anna()), [OFF]);
        assert_eq!(lines("/rg toggle-bypass", &town.anna()), [ON]);
        assert_eq!(lines("/rg bypass on", &town.anna()), [ON]);
        assert!(is_told());
    }

    #[test]
    fn it_needs_the_permission_to_pass_regions() {
        let town = Town::new();
        let anna = town.anna().without("soulguard.region.bypass.world");
        let not_here = "In world regions still hold you up: you may not pass them there.";
        assert_eq!(lines("/rg bypass on", &anna), [ON, not_here]);
        let anna = anna.without("soulguard.region.bypass.world_nether");
        assert_eq!(
            lines("/rg bypass on", &anna),
            ["Regions hold you up in every world, because you do not have the permission to pass them."]
        );
        assert_eq!(lines("/rg bypass", &console()).len(), 1);
    }
}
