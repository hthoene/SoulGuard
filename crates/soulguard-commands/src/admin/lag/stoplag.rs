//! `/stoplag`: nothing flows, powers or appears in any world, and beings and lying items are
//! removed.

use soulkit::arguments;
use soulkit::command::args::Reader;
use soulkit::command::kind::Choice;
use soulkit::command::{Optional, Outcome, Sender, Switch};
use soulkit::message::{Click, Message, Tone};

use crate::{Answer, Call, Command, Effect, SoulGuard, look};

const NODE: &str = "soulguard.halt-activity";

const CONFIRM: Choice<()> = Choice(&[(&["confirm"], ())]);

arguments! {
    struct Input for SoulGuard {
        confirm: Option<()> = Optional(CONFIRM),
        ends: bool = Switch('c'),
        info: bool = Switch('i'),
        silent: bool = Switch('s'),
    }
}

pub const COMMAND: Command = Command::new(&["stoplag", "halt-activity", "haltactivity"], NODE, run)
    .text("admin.stoplag")
    .takes(Input::PARAMS);

/// Whoever has the permission is told, unless it is to be silent.
fn run(given: &mut Reader<'_, SoulGuard>, call: &Call<'_>) -> Answer {
    let input = Input::read(given)?;
    let own = call.own();
    if input.info {
        let key = if own.view.is_halted {
            "admin.stoplag.is-on"
        } else {
            "admin.stoplag.is-off"
        };
        return Ok(Message::new(key).into());
    }
    if !input.ends && input.confirm.is_none() {
        return Ok(Outcome::Reply(ask(input.silent)));
    }
    let who = match call.sender() {
        Sender::Player(player) => own.server.player_name(player).map(look::said),
        _ => None,
    };
    let who = who.unwrap_or_else(|| Message::new("player.console"));
    let key = if input.ends {
        "admin.stoplag.ended"
    } else {
        "admin.stoplag.begun"
    };
    let line = Message::new(key).arg(who);
    own.server.halt(!input.ends);
    let lines = if input.silent {
        vec![line]
    } else {
        own.server.announce_to(NODE, line);
        Vec::new()
    };
    Ok(if input.ends {
        Outcome::Reply(lines)
    } else {
        Outcome::Own(Effect::Clear(lines))
    })
}

/// What the command does, and how to agree to it.
fn ask(is_silent: bool) -> Vec<Message> {
    let line = if is_silent {
        "/soulguard stoplag confirm -s"
    } else {
        "/soulguard stoplag confirm"
    };
    let agree = Message::text(line)
        .tone(Tone::Command)
        .click(Click::Run(line.to_owned()))
        .hover(Message::new("admin.stoplag.click"));
    vec![
        look::warning(Message::new("admin.stoplag.ask")),
        Message::new("admin.stoplag.agree").arg(agree),
    ]
}

/// Removed from a world; so few that nobody needs to hear of them are left out.
pub fn cleared(world: &str, count: usize) -> Option<Message> {
    const FEW: usize = 10;
    let line = Message::new("admin.stoplag.removed");
    (count > FEW).then(|| line.arg(look::said(world)).arg(count))
}

#[cfg(test)]
mod tests {
    use crate::Effect;
    use crate::testing::{Town, effect, lines};

    #[test]
    fn it_begins_only_after_a_confirmation_and_ends_with_a_switch() {
        let town = Town::new();
        let asked = lines("/stoplag", &town.anna());
        assert_eq!(
            asked[1],
            "Type /soulguard stoplag confirm if you want that."
        );
        assert_eq!(effect("/stoplag -s", &town.anna()), None);
        assert_eq!(
            lines("/stoplag -i", &town.anna()),
            ["Everything on this server goes on as usual."]
        );
        assert_eq!(town.announced(), [""; 0]);

        let begun = effect("/halt-activity confirm", &town.anna());
        assert_eq!(begun, Some(Effect::Clear(Vec::new())));
        let told = "Anna has stopped all activity on the server. /stoplag -c lets it go on.";
        assert_eq!(town.announced(), [told]);
        assert_eq!(
            lines("/soulguard haltactivity -i", &town.console()),
            ["Activity on this server is stopped. /stoplag -c lets it go on."]
        );
        assert_eq!(lines("/stoplag -c", &town.console()), [""; 0]);
        assert_eq!(
            town.announced()[1],
            "The console lets activity on the server go on."
        );
        let now = lines("/stoplag -i", &town.anna());
        assert_eq!(now, ["Everything on this server goes on as usual."]);
    }

    #[test]
    fn only_the_sender_hears_of_it_in_silence() {
        let town = Town::new();
        let Some(Effect::Clear(told)) = effect("/stoplag -s confirm", &town.anna()) else {
            panic!("nothing is removed")
        };
        assert_eq!(told.len(), 1);
        let ended = lines("/stoplag -cs", &town.anna());
        assert_eq!(ended, ["Anna lets activity on the server go on."]);
        assert_eq!(town.announced(), [""; 0]);
        let ben = town.anna_with(&["soulguard.fire-toggle.stop"]);
        assert_eq!(lines("/stoplag confirm", &ben), ["Unknown command."]);
    }
}
