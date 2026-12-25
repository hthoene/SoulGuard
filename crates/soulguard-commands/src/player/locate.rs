//! `/locate`: points the sender's compass to where a player is, or back to the spawn.

use soulkit::arguments;
use soulkit::command::caller::OnlinePlayer;
use soulkit::command::{Optional, Outcome};

use super::whom::One;
use crate::{Command, Effect, SoulGuard};

arguments! {
    struct Input for SoulGuard {
        player: Option<OnlinePlayer> = Optional(One),
    }
}

pub const COMMAND: Command = Command::new(&["locate"], "soulguard.locate", |given, call| {
    let who = call.player()?;
    let to = Input::read(given)?.player.map(|player| player.id);
    Ok(Outcome::Own(Effect::Point { who, to }))
})
.player()
.text("player.locate")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::Effect;
    use crate::testing::{Town, effect, lines};

    #[test]
    fn the_compass_points_to_one_player_or_the_spawn() {
        let town = Town::new();
        town.online(&[("KimA", 0, 0), ("KimB", 0, 0), ("Lee", 1, 0)]);
        let anna = town.anna_with(&["soulguard.locate"]);
        for (line, to) in [
            ("/locate", None),
            ("/locate KIMB", Some(11)),
            ("/locate @kima", Some(10)),
            ("/soulguard locate lee", Some(12)),
            ("/locate #world_nether", Some(12)),
            ("/locate anna", Some(1)),
        ] {
            assert_eq!(effect(line, &anna), Some(Effect::Point { who: 1, to }), "{line}");
        }
        for (line, answer) in [
            ("/locate kim", "Several players fit. @ and the exact name means one."),
            ("/locate *", "Several players fit. @ and the exact name means one."),
            ("/locate max", "Nobody here has a name that begins like this."),
        ] {
            assert_eq!(lines(line, &anna)[0], answer, "{line}");
        }
        assert_eq!(effect("/locate KimA KimB", &anna), None);
        assert_eq!(effect("/locate KimA", &town.console()), None);
        assert_eq!(lines("/locate", &town.anna_with(&[])), ["Unknown command."]);
    }
}
