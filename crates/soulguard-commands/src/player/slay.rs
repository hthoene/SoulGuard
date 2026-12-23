//! `/slay`: kills players, also invincible ones.

use super::{Deed, Input, run};
use crate::Command;

pub const COMMAND: Command = Command::new(&["slay"], "soulguard.slay", |given, call| {
    run(Deed::Kill, given, call)
})
.asks_itself()
.text("player.slay")
.takes(Input::PARAMS);
