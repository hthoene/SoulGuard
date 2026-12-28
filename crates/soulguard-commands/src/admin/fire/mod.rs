//! Stopping fire in a whole world until it is allowed again.

use std::sync::Arc;

use soulkit::arguments;
use soulkit::command::args::Reader;
use soulkit::command::{Optional, Outcome, Sender};
use soulkit::message::Message;

use crate::region::kind::World;
use crate::{Answer, Call, SoulGuard, access, reads_only_answers};

crate::both_ways! { stopfire, allowfire }

/// The permission for both.
const NODE: &str = "soulguard.fire-toggle.stop";

arguments! {
    struct Input for SoulGuard {
        world: Option<Arc<str>> = Optional(World),
    }
}

/// Everybody is told, unless it is so already.
fn run(is_stopped: bool, given: &mut Reader<'_, SoulGuard>, call: &Call<'_>) -> Answer {
    let input = Input::read(given)?;
    let own = call.own();
    let world = if let Some(name) = &input.world {
        own.view.find(name)
    } else {
        let here = access::world_here(call.caller());
        let here = here.ok_or_else(|| Message::new("admin.fire.needs-world"))?;
        own.view.world(here)
    };
    let world = world.ok_or_else(|| Message::new("region.no-world"))?;
    let name = &*world.name;
    if !own.server.stop_fire(world.key, is_stopped) {
        let key = if is_stopped {
            "admin.fire.stopped-already"
        } else {
            "admin.fire.allowed-already"
        };
        return Ok(Message::new(key).arg(name).into());
    }
    let who = match call.sender() {
        Sender::Player(player) => own.server.player_name(player).map(Message::from),
        _ => None,
    };
    let key = if is_stopped {
        "admin.fire.stopped"
    } else {
        "admin.fire.allowed"
    };
    let who = who.unwrap_or_else(|| Message::new("player.console"));
    let line = Message::new(key).arg(who).arg(name);
    own.server.announce(line.clone());
    let answer = reads_only_answers(call.caller()).then_some(line);
    Ok(Outcome::Reply(answer.into_iter().collect()))
}

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn fire_stops_in_one_world_and_everybody_is_told_once() {
        let town = Town::new();
        // Also where regions cannot be read: that is when it is needed.
        town.close();
        assert_eq!(lines("/stopfire", &town.anna()), [""; 0]);
        assert_eq!(
            town.announced(),
            ["Anna has stopped fire in world. /allowfire lets it spread again."]
        );
        assert!(town.look(|world| world.is_fire_stopped));
        assert_eq!(
            lines("/soulguard stopfire WORLD", &town.console()),
            ["Fire is stopped in world already."]
        );
        assert_eq!(town.announced().len(), 1);
        assert_eq!(lines("/allowfire world", &town.console()), [""; 0]);
        assert_eq!(
            town.announced()[1],
            "The console lets fire spread in world again."
        );
        assert!(!town.look(|world| world.is_fire_stopped));
        let mut afar = town.console();
        afar.attended = Some(false);
        let answer = lines("/stopfire world", &afar);
        assert_eq!(answer, town.announced()[2..]);
        assert_eq!(answer.len(), 1);
    }

    #[test]
    fn the_console_names_a_world() {
        let console = crate::testing::console();
        assert_eq!(
            lines("/stopfire", &console),
            ["Name a world behind the command."]
        );
        assert_eq!(
            lines("/stopfire moon", &console)[0],
            "No loaded world has this name."
        );
        let anna = Town::new().anna_with(&["soulguard.reload"]);
        assert_eq!(lines("/allowfire", &anna), ["Unknown command."]);
    }
}
