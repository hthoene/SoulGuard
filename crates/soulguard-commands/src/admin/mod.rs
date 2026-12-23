//! `/soulguard`: the plugin itself, and what helps in an emergency.

use crate::{Command, Group};

soulkit::area! { Command: version, reload, flushstates, running, report, why, debug, import }

mod fire;

pub use fire::COMMANDS as FIRE;
pub use version::may_any;
pub use why::{Asked, Decided, Found, Question, Sight, explain};

pub const SOULGUARD: Group = Group::new(&["soulguard"]).familiar(&["worldguard", "wg"]);
