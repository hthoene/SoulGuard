//! `/soulguard flushstates`: forgets what is kept of players for speed.

use soulkit::arguments;
use soulkit::command::Optional;
use soulkit::command::caller::OnlinePlayer;
use soulkit::message::Message;

use super::SOULGUARD;
use crate::player::Whom;
use crate::{Command, SoulGuard, look};

arguments! {
    struct Input for SoulGuard {
        player: Option<Vec<OnlinePlayer>> = Optional(Whom),
    }
}

pub const COMMAND: Command = Command::new(
    &["flushstates", "clearstates"],
    "soulguard.flushstates",
    |given, call| {
        let input = Input::read(given)?;
        let players = input.player.unwrap_or_else(|| call.caller().players());
        let ids: Vec<_> = players.iter().map(|player| player.id).collect();
        call.own().server.flush(&ids);
        let names = players.iter().map(|player| look::said(&*player.name));
        let names = look::list(names, "player.nobody-online");
        Ok(Message::new("admin.flushstates").arg(names).into())
    },
)
.within(&SOULGUARD)
.text("admin.flushstates")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn it_is_about_everybody_or_those_named() {
        let town = Town::new();
        assert_eq!(
            lines("/soulguard flushstates", &town.anna()),
            ["Everything around these players is looked at afresh: Anna, Ben."]
        );
        assert_eq!(town.flushed(), [1, 2]);
        lines("/soulguard clearstates be", &town.anna());
        assert_eq!(town.flushed(), [2]);
    }
}
