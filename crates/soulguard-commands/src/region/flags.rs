//! `/rg flags`: all flags of a region with what holds for each.

use std::sync::Arc;

use soulguard_core::flag::Flag;
use soulguard_core::region::RegionId;
use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::page::page;
use soulkit::command::{Optional, Setting};
use soulkit::message::Message;

use super::REGION;
use super::info::NODE;
use super::kind::{Known, World};
use crate::value::{self, Told};
use crate::{Command, SoulGuard, access, look};

arguments! {
    struct Input for SoulGuard {
        id: Option<RegionId> = Optional(Known(&[NODE])),
        world: Option<Arc<str>> = Setting('w', World),
        page: Option<usize> = Setting('p', PAGE),
    }
}

pub const COMMAND: Command = Command::new(&["flags"], NODE, |given, call| {
    let input = Input::read(given)?;
    let on = access::region_or_here(call, input.world.as_ref(), input.id.as_ref())?;
    let (id, regions) = (on.id(), &on.world.regions);
    let typed = |words: &str| access::typed(call.caller(), on.world, words);
    let flags: Vec<_> = Flag::all().collect();
    let title = Message::new("region.flags.title").arg(id.as_str());
    let again = typed(&format!("flags {id}"));
    let lines = page(title, &flags, input.page, &again, |&flag| {
        let command = typed(&format!("flag {id} {flag}"));
        let told = on
            .number
            .and_then(|number| Some((number, Told::find(regions, number, flag)?)));
        let value = match told {
            Some((number, told)) => told.shown(on.world, number),
            None => value::default(flag),
        };
        let line = Message::new("region.flags.line")
            .arg(look::name(flag.name()))
            .arg(value);
        look::sets(line, flag, &command)
    })?;
    Ok(lines.into())
})
.within(&REGION)
.asks_itself()
.text("region.flags")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn own_inherited_and_usual_values_are_told_apart() {
        let town = Town::new();
        town.region("town", 0, 99);
        town.region("inn", 0, 9);
        lines("/rg setparent inn town", &town.anna());
        lines("/rg flag town interact deny -g members", &town.anna());
        lines("/rg flag inn passthrough allow", &town.anna());
        let answer = lines("/rg flags inn", &town.anna());
        // How many pages there are depends on whether a test beside this one has added its flags.
        assert!(
            answer[0].starts_with("Flags of inn · page 1 of "),
            "{answer:?}"
        );
        assert_eq!(
            answer[1..5],
            [
                "passthrough: allow",
                "nonplayer-protection-domains: nothing",
                "build: like building",
                "interact: deny, for members, from town"
            ]
        );
        assert_eq!(answer.len(), 10);
        assert_eq!(lines("/rg flags inn -p 2", &town.anna()).len(), 10);
        let global = lines("/rg flags __global__", &town.anna());
        assert_eq!(global[1], "passthrough: deny");
    }
}
