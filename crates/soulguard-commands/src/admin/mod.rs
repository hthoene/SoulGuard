//! `/soulguard`: the plugin itself.

use crate::{Command, Group};

soulkit::area! { Command: version, import }

pub use version::may_any;

const SOULGUARD: Group = Group::new(&["soulguard"]).familiar(&["worldguard", "wg"]);
