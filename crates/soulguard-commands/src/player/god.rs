//! `/god`: makes players invincible.

use super::{Deed, Input, run};
use crate::Command;

pub const COMMAND: Command = Command::new(&["god"], "soulguard.god", |given, call| {
    run(Deed::Protect, given, call)
})
.asks_itself()
.text("player.god")
.takes(Input::PARAMS);
