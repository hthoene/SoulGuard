//! `/heal`: fills health and food.

use super::{Deed, Input, run};
use crate::Command;

pub const COMMAND: Command = Command::new(&["heal"], "soulguard.heal", |given, call| {
    run(Deed::Heal, given, call)
})
.asks_itself()
.text("player.heal")
.takes(Input::PARAMS);
