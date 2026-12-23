//! `/rg select`: makes a region the player's selection.

use std::sync::Arc;

use soulguard_core::region::{RegionId, Shape};
use soulkit::arguments;
use soulkit::command::{Failure, Optional, Outcome, Setting};
use soulkit::message::Message;

use super::REGION;
use super::kind::{Known, World};
use crate::access::{self, On};
use crate::{Command, Effect, SoulGuard, look};

/// Also what `/rg info -s` needs.
pub const NODE: &str = "soulguard.region.select";

arguments! {
    struct Input for SoulGuard {
        id: Option<RegionId> = Optional(Known(&[NODE])),
        world: Option<Arc<str>> = Setting('w', World),
    }
}

pub const COMMAND: Command = Command::new(&["select", "sel", "s"], NODE, |given, call| {
    let input = Input::read(given)?;
    call.player()?;
    let on = access::region_or_here(call, input.world.as_ref(), input.id.as_ref())?;
    let name = look::said(on.id().as_str());
    selecting(&on, vec![Message::new("region.select.done").arg(name)])
})
.within(&REGION)
.asks_itself()
.text("region.select")
.takes(Input::PARAMS);

/// Selects the region, then answers with these lines.
pub fn selecting(on: &On<'_>, lines: Vec<Message>) -> Result<Outcome<SoulGuard>, Failure> {
    if on.region.shape == Shape::Nowhere {
        let name = look::said(on.id().as_str());
        return Err(Message::new("region.select.no-place").arg(name).into());
    }
    Ok(Outcome::Own(Effect::Select {
        world: on.world.key,
        shape: on.region.shape.clone(),
        lines,
    }))
}

#[cfg(test)]
mod tests {
    use crate::Effect;
    use crate::testing::{Town, console, effect, lines};

    #[test]
    fn a_region_with_a_place_is_selected() {
        let town = Town::new();
        town.region("inn", 0, 9);
        assert_eq!(lines("/rg sel inn", &town.anna()), ["inn is selected."]);
        let wanted = effect("/rg select inn", &town.anna());
        assert!(matches!(wanted, Some(Effect::Select { .. })), "{wanted:?}");
        // Anna stands in no region.
        let here = lines("/rg s", &town.anna());
        assert_eq!(here, ["You are in no region here. Name one."]);
        lines("/rg redefine inn -g", &town.anna());
        for id in ["inn", "__global__"] {
            assert_eq!(
                lines(&format!("/rg select {id}"), &town.anna()),
                [format!("{id} has no place that could be selected.")]
            );
        }
        assert_eq!(lines("/rg select inn -w world", &console()).len(), 1);
        let anna = town.anna_with(&["soulguard.region.select.mill"]);
        assert_eq!(
            lines("/rg select inn", &anna),
            ["You may not do this with the region inn."]
        );
    }
}
