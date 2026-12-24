//! `/stopfire`: fire no longer spreads in a world.

use super::{Input, NODE, run};
use crate::Command;

pub const COMMAND: Command = Command::new(&["stopfire"], NODE, |given, call| run(true, given, call))
    .text("admin.stopfire")
    .takes(Input::PARAMS);
