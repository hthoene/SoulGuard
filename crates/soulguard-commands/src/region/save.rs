//! `/rg save`: writes the regions now, instead of a moment after a change.

use std::sync::Arc;

use soulkit::arguments;
use soulkit::command::{Outcome, Setting};

use super::kind::World;
use super::{REGION, Worlds};
use crate::{Command, Effect, SoulGuard};

arguments! {
    struct Input for SoulGuard {
        world: Option<Arc<str>> = Setting('w', World),
    }
}

pub const COMMAND: Command =
    Command::new(&["save", "write"], "soulguard.region.save", |given, call| {
        let world = Input::read(given)?.world;
        Ok(Outcome::Own(Effect::Save(Worlds::new(world, call.caller()))))
    })
    .within(&REGION)
    .text("region.save")
    .takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::Effect;
    use crate::region::Worlds;
    use crate::testing::{anna, console, effect, lines};

    #[test]
    fn it_saves_the_worlds_that_are_meant() {
        assert_eq!(effect("/rg write", &console()), Some(Effect::Save(Worlds::All)));
        let world = Worlds::Named("world".into());
        assert_eq!(effect("/rg save -w world", &console()), Some(Effect::Save(world)));
        let anna = anna().without("soulguard.region.save");
        assert_eq!(lines("/rg save", &anna), ["Unknown command."]);
    }
}
