//! `/rg takeback`: brings back the regions that were put aside because another world has the name
//! of theirs now.

use std::sync::Arc;

use soulkit::arguments;
use soulkit::command::kind::Word;
use soulkit::command::{Optional, Outcome, Setting};

use super::REGION;
use super::kind::World;
use crate::{Command, Effect, SoulGuard, access};

arguments! {
    struct Input for SoulGuard {
        folder: Option<String> = Optional(Word),
        world: Option<Arc<str>> = Setting('w', World),
    }
}

pub const COMMAND: Command =
    Command::new(&["takeback"], "soulguard.region.takeback", |given, call| {
        let input = Input::read(given)?;
        let world = access::world(call, input.world.as_ref())?;
        Ok(Outcome::Own(Effect::TakeBack {
            world: Arc::clone(&world.name),
            which: input.folder,
        }))
    })
    .within(&REGION)
    .text("region.takeback")
    .takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::Effect;
    use crate::testing::{anna, console, effect, lines};

    #[test]
    fn it_is_about_one_world() {
        let of = |world: &str, which: Option<&str>| {
            let (world, which) = (world.into(), which.map(str::to_owned));
            Some(Effect::TakeBack { world, which })
        };
        assert_eq!(effect("/rg takeback", &anna()), of("world", None));
        let line = "/rg takeback -w world_nether 20260101-000000-x";
        assert_eq!(effect(line, &console()), of("world_nether", Some("20260101-000000-x")));
        assert_eq!(
            lines("/rg takeback", &console()),
            ["No world is named. Name one with -w."]
        );
    }
}
