//! `/allowfire`: fire spreads again in a world.

use super::{Input, NODE, run};
use crate::Command;

pub const COMMAND: Command = Command::new(&["allowfire"], NODE, |given, call| run(false, given, call))
    .text("admin.allowfire")
    .takes(Input::PARAMS);
