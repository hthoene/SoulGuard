//! `/rg load`: takes over what somebody has changed in the files.

use std::sync::Arc;

use soulkit::arguments;
use soulkit::command::{Outcome, Setting, Switch};

use super::kind::World;
use super::{REGION, Worlds};
use crate::{Command, Effect, SoulGuard};

arguments! {
    struct Input for SoulGuard {
        world: Option<Arc<str>> = Setting('w', World),
        force: bool = Switch('f'),
    }
}

pub const COMMAND: Command =
    Command::new(&["load", "reload"], "soulguard.region.load", |given, call| {
        let input = Input::read(given)?;
        Ok(Outcome::Own(Effect::Load {
            worlds: Worlds::new(input.world, call.caller()),
            force: input.force,
        }))
    })
    .within(&REGION)
    .text("region.load")
    .takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::region::Worlds;
    use crate::testing::{anna, console, effect, lines};
    use crate::{COMMANDS, Effect};
    use soulkit::testing::complete_line;

    #[test]
    fn the_console_means_all_worlds_and_a_player_their_own() {
        let load = |worlds, force| Some(Effect::Load { worlds, force });
        assert_eq!(effect("/rg load", &console()), load(Worlds::All, false));
        let here = Worlds::Here("minecraft:overworld".to_owned());
        assert_eq!(effect("/region reload -f", &anna()), load(here, true));
        let nether = Worlds::Named("world_nether".into());
        assert_eq!(effect("/rg load -w WORLD_nether", &anna()), load(nether, false));
        let wrong = lines("/rg load -w moon", &anna());
        assert_eq!(wrong[0], "No loaded world has this name.");
        let offers = complete_line(COMMANDS, "/rg load -w world_", &anna());
        assert_eq!(offers, ["/rg load -w world_nether"]);
    }
}
