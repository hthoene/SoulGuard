//! Which players a command is about: the beginning of a name, `@name`, `*`, `#world` or `#near`.

use soulkit::command::caller::OnlinePlayer;
use soulkit::command::{Caller, Fault, Kind, Offers};
use soulkit::message::Message;

use crate::SoulGuard;
use crate::seen::Whereabouts;

/// So many blocks away somebody is near.
const NEAR: f64 = 30.0;
const HERE: &str = "#near";

/// Players in the game. Never answers with none of them.
#[derive(Clone, Copy, Debug)]
pub struct Whom;

type Sender<'a> = &'a dyn Caller<SoulGuard>;

impl Kind<SoulGuard> for Whom {
    type Value = Vec<OnlinePlayer>;

    fn parse(&self, text: &str, caller: Sender<'_>) -> Result<Self::Value, Fault> {
        let wrong = |key| Fault::all(text, Message::new(key));
        let mut players = caller.players();
        let none = if text == "*" {
            "player.nobody-online"
        } else if text.eq_ignore_ascii_case(HERE) {
            let own = own_place(caller).ok_or_else(|| wrong("common.no-position"))?;
            keep(&mut players, caller, |at| {
                at.world == own.world && distance(at, &own) <= NEAR
            });
            "player.nobody-near"
        } else if let Some(world) = text.strip_prefix('#') {
            let world = caller.own().view.find(world);
            let world = world.ok_or_else(|| wrong("common.unknown-world"))?.key;
            keep(&mut players, caller, |at| at.world == world);
            "player.nobody-there"
        } else if let Some(name) = text.strip_prefix('@') {
            let name = name.to_lowercase();
            players.retain(|player| player.name.to_lowercase() == name);
            "player.no-such-name"
        } else {
            let text = text.to_lowercase();
            players.retain(|player| player.name.to_lowercase().starts_with(&text));
            "player.no-such-beginning"
        };
        if players.is_empty() {
            return Err(wrong(none));
        }
        Ok(players)
    }

    fn suggest(&self, caller: Sender<'_>, offers: &mut Offers<'_>) {
        suggest_names(caller, offers);
        offers.add("*");
        offers.add(HERE);
        for world in caller.own().view.worlds() {
            offers.add(&format!("#{}", world.name));
        }
    }

    fn explain(&self) -> Message {
        Message::new("player.whom")
    }
}

/// A single player in the game, named like [`Whom`].
#[derive(Clone, Copy, Debug)]
pub struct One;

impl Kind<SoulGuard> for One {
    type Value = OnlinePlayer;

    fn parse(&self, text: &str, caller: Sender<'_>) -> Result<Self::Value, Fault> {
        let mut players = Whom.parse(text, caller)?;
        match players.pop() {
            Some(player) if players.is_empty() => Ok(player),
            _ => Err(Fault::all(text, Message::new("player.several"))),
        }
    }

    fn suggest(&self, caller: Sender<'_>, offers: &mut Offers<'_>) {
        suggest_names(caller, offers);
    }

    fn explain(&self) -> Message {
        Message::new("player.who")
    }
}

fn suggest_names(caller: Sender<'_>, offers: &mut Offers<'_>) {
    let is_exact = offers.typed.starts_with('@');
    for player in caller.players() {
        if is_exact {
            offers.add(&format!("@{}", player.name));
        } else {
            offers.add(&player.name);
        }
    }
}

/// Keeps those whose place is known and fits.
fn keep(players: &mut Vec<OnlinePlayer>, caller: Sender<'_>, fits: impl Fn(&Whereabouts) -> bool) {
    let places = caller.own().server.whereabouts();
    players.retain(|player| {
        let mut places = places.iter();
        places.any(|at| at.player == player.id && fits(at))
    });
}

fn own_place(caller: Sender<'_>) -> Option<Whereabouts> {
    let soulkit::command::Sender::Player(player) = caller.sender() else {
        return None;
    };
    let places = caller.own().server.whereabouts();
    places.into_iter().find(|at| at.player == player)
}

fn distance(one: &Whereabouts, other: &Whereabouts) -> f64 {
    let squares = (0..3).map(|axis| (one.at[axis] - other.at[axis]).powi(2));
    squares.sum::<f64>().sqrt()
}
