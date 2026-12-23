//! `/rg addowner`: makes players and groups owners of a region.

use std::sync::Arc;

use soulguard_core::region::RegionId;
use soulkit::arguments;
use soulkit::command::{Many, Required, Setting, Switch};

use super::REGION;
use super::kind::{Known, Somebody, Typed, World};
use super::people::{self, Given, Named, Role};
use crate::{Command, SoulGuard};

const NODE: &str = "soulguard.region.addowner";

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(Known(&[NODE])),
        who: Vec<Typed> = Many(Somebody),
        world: Option<Arc<str>> = Setting('w', World),
        by_name: bool = Switch('n'),
    }
}

pub const COMMAND: Command = Command::new(&["addowner", "ao"], NODE, |given, call| {
    let input = Input::read(given)?;
    let given = Given {
        id: input.id,
        who: input.who,
        world: input.world,
        named: Named::from_switch(input.by_name),
    };
    people::put_in(call, Role::Owner, given)
})
.within(&REGION)
.asks_itself()
.text("region.addowner")
.takes(Input::PARAMS);
