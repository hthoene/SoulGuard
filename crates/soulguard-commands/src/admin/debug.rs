//! `/soulguard debug testbreak` and the like: the names admins know for `/soulguard why`.

use soulkit::arguments;
use soulkit::command::caller::OnlinePlayer;
use soulkit::command::kind::Choice;
use soulkit::command::{Optional, Required, Switch};

use super::SOULGUARD;
use super::why::{Asked, ask};
use crate::player::Whom;
use crate::{Command, SoulGuard};

const TEST: Choice<Asked> = Choice(&[
    (&["testbreak"], Asked::Break),
    (&["testplace"], Asked::Place),
    (&["testinteract"], Asked::Use),
    (&["testdamage"], Asked::Hurt),
]);

arguments! {
    struct Input for SoulGuard {
        action: Asked = Required(TEST),
        player: Option<Vec<OnlinePlayer>> = Optional(Whom),
        through_them: bool = Switch('t'),
    }
}

pub const COMMAND: Command = Command::new(&["debug"], "soulguard.debug", |given, call| {
    let input = Input::read(given)?;
    ask(call, input.player.as_deref(), Some(input.action), input.through_them)
})
.within(&SOULGUARD)
.text("admin.debug")
.takes(Input::PARAMS);
