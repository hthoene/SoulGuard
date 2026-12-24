//! `/ungod`: ends what /god has begun.

use super::{Deed, Input, run};
use crate::Command;

pub const COMMAND: Command = Command::new(&["ungod"], "soulguard.god", |given, call| {
    run(Deed::Expose, given, call)
})
.asks_itself()
.text("player.ungod")
.takes(Input::PARAMS);
