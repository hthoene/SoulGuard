//! What helps players: invincible, healthy, tidy. Each of these commands is a word of its own and
//! exists below `/soulguard` as well, in case another plugin has the word.

use soulkit::arguments;
use soulkit::command::args::Reader;
use soulkit::command::caller::OnlinePlayer;
use soulkit::command::{Optional, Outcome, Sender, Switch};
use soulkit::message::Message;

pub use stack::{Pile, join};
pub use whom::Whom;

use crate::{Answer, Call, Effect, SoulGuard, access, look};

mod whom;

crate::both_ways! { god, ungod, heal, slay, stack }

/// What can be done to a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Nothing hurts them any more.
    Protect,
    /// They can be hurt again.
    Expose,
    /// Health, food and saturation are full.
    Heal,
    /// They die, whatever protects them.
    Kill,
}

/// What a deed is called.
struct Texts {
    /// To whoever did it to themselves.
    own: &'static str,
    /// To whoever did it, with the names of all who were reached.
    done: &'static str,
    /// To whomever it was done to, with who did it.
    told: &'static str,
}

impl Deed {
    const fn texts(self) -> Texts {
        let (own, done, told) = match self {
            Self::Protect => ("player.god.own", "player.god.done", "player.god.told"),
            Self::Expose => ("player.ungod.own", "player.ungod.done", "player.ungod.told"),
            Self::Heal => ("player.heal.own", "player.heal.done", "player.heal.told"),
            Self::Kill => ("player.slay.own", "player.slay.done", "player.slay.told"),
        };
        Texts { own, done, told }
    }

    /// What whoever did it reads. `reached` are those it was done to.
    pub fn answer(self, sender: Sender, reached: &[OnlinePlayer]) -> Message {
        let texts = self.texts();
        match reached {
            [] => look::warning(Message::new("player.nobody")),
            [only] if sender == Sender::Player(only.id) => Message::new(texts.own),
            all => {
                let names = all.iter().map(|player| look::said(&*player.name));
                Message::new(texts.done).arg(look::list(names, "player.nobody"))
            }
        }
    }

    /// What a player reads to whom somebody else has done it.
    pub fn told(self, by: Option<&str>) -> Message {
        let by = by.map_or_else(|| Message::new("player.console"), look::said);
        Message::new(self.texts().told).arg(by)
    }
}

arguments! {
    struct Input for SoulGuard {
        player: Option<Vec<OnlinePlayer>> = Optional(Whom),
        silent: bool = Switch('s'),
    }
}

/// `/god` and the like: does it to the players named, or to the sender. The permission of the
/// command is that for oneself, with `.other` that for everybody.
fn run(deed: Deed, given: &mut Reader<'_, SoulGuard>, call: &Call<'_>) -> Answer {
    let node = call.command().permission;
    let may_others = access::holds(call.caller(), &format!("{node}.other"));
    if !may_others && !access::holds(call.caller(), node) {
        return Err(Message::new("common.unknown-command").into());
    }
    let input = Input::read(given)?;
    let players = match input.player {
        Some(players) => players,
        None => vec![myself(call)?],
    };
    let is_own = |player: &OnlinePlayer| call.sender() == Sender::Player(player.id);
    if !may_others && !players.iter().all(is_own) {
        return Err(Message::new("player.only-own").into());
    }
    Ok(Outcome::Own(Effect::Do {
        deed,
        players,
        is_told: !input.silent,
    }))
}

/// The sender, if they are a player.
pub fn myself(call: &Call<'_>) -> Result<OnlinePlayer, Message> {
    let Sender::Player(id) = call.sender() else {
        return Err(Message::new("player.needs-name"));
    };
    let mut players = call.caller().players().into_iter();
    let own = players.find(|player| player.id == id);
    own.ok_or_else(|| Message::new("common.no-player"))
}

#[cfg(test)]
mod tests {
    use soulkit::command::{Caller as _, Sender};
    use soulkit::message::Message;

    use super::Deed;
    use crate::Effect;
    use crate::testing::{Town, effect, english, lines};

    /// Whom a line reaches, or what it answers.
    fn reached(line: &str, who: &soulkit::testing::Somebody<crate::SoulGuard>) -> String {
        match effect(line, who) {
            Some(Effect::Do { players, .. }) => {
                let names: Vec<_> = players.iter().map(|player| &*player.name).collect();
                names.join(", ")
            }
            _ => lines(line, who)[0].clone(),
        }
    }

    #[test]
    fn a_target_reaches_everybody_it_fits() {
        let town = Town::new();
        town.online(&[
            ("KimA", 0, 0),
            ("kimB", 0, 29),
            ("Ben", 0, 31),
            ("Lee", 1, 0),
        ]);
        let anna = town.anna();
        for (target, names) in [
            ("", "Anna"),
            ("kim", "KimA, kimB"),
            ("KIMB", "kimB"),
            ("@KimA", "KimA"),
            (
                "@kima",
                "Nobody here has exactly this name; upper and lower case matter behind @.",
            ),
            ("*", "Anna, KimA, kimB, Ben, Lee"),
            ("#world_nether", "Lee"),
            ("#WORLD_NETHER", "Lee"),
            ("#near", "Anna, KimA, kimB"),
            ("#moon", "No loaded world has this name."),
            ("max", "Nobody here has a name that begins like this."),
        ] {
            assert_eq!(
                reached(&format!("/heal {target}"), &anna),
                names,
                "{target}"
            );
        }
        assert_eq!(
            reached("/god #near", &town.console()),
            "Only players and command blocks stand somewhere."
        );
        assert_eq!(reached("/god", &town.console()), "Name a player.");
        assert_eq!(reached("/slay ben", &town.console()), "Ben");
    }

    #[test]
    fn others_need_a_permission_of_their_own() {
        let town = Town::new();
        town.online(&[("Ben", 0, 0)]);
        let with = |nodes: &[&str]| {
            let anna = town.anna_with(nodes);
            ["/god", "/god Anna", "/god Ben", "/god *"].map(|line| reached(line, &anna))
        };
        let no = "You may do this only to yourself.";
        assert_eq!(with(&["soulguard.god"]), ["Anna", "Anna", no, no]);
        assert_eq!(
            with(&["soulguard.god.other"]),
            ["Anna", "Anna", "Ben", "Anna, Ben"]
        );
        assert_eq!(with(&["soulguard.heal"]), ["Unknown command."; 4]);
    }

    #[test]
    fn each_command_does_its_own_also_below_the_main_command() {
        let town = Town::new();
        town.online(&[]);
        for (name, deed) in [
            ("god", Deed::Protect),
            ("ungod", Deed::Expose),
            ("heal", Deed::Heal),
            ("slay", Deed::Kill),
        ] {
            for (line, is_told) in [
                (format!("/{name}"), true),
                (format!("/soulguard {name} -s"), false),
                (format!("/soulguard {name} anna"), true),
            ] {
                let players = town.anna().players();
                let expected = Effect::Do {
                    deed,
                    players,
                    is_told,
                };
                assert_eq!(effect(&line, &town.anna()), Some(expected), "{line}");
            }
        }
    }

    #[test]
    fn the_answer_names_everybody_who_was_reached() {
        let town = Town::new();
        town.online(&[("KimA", 0, 0)]);
        let players = town.anna().players();
        let anna = Sender::Player(1);
        let text = |message: &Message| english().text(message);
        let answer = |deed: Deed, who, reached| text(&deed.answer(who, reached));
        assert_eq!(
            answer(Deed::Protect, anna, &players[..1]),
            "Nothing can hurt you any more. /ungod ends it."
        );
        assert_eq!(answer(Deed::Kill, anna, &players), "Killed: Anna, KimA.");
        assert_eq!(
            answer(Deed::Heal, Sender::Console, &players[..1]),
            "Healed and fed: Anna."
        );
        assert_eq!(
            answer(Deed::Heal, anna, &[]),
            "Nobody was reached. They have died or left."
        );
        assert_eq!(text(&Deed::Kill.told(Some("Anna"))), "Anna has killed you.");
        assert_eq!(
            text(&Deed::Expose.told(None)),
            "The console has ended that nothing can hurt you."
        );
    }
}
