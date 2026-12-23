//! `/soulguard`: the plugin itself.

use crate::{Command, Group};

soulkit::area! { Command: version, import }

const SOULGUARD: Group = Group::new(&["soulguard"]).familiar(&["worldguard", "wg"]);
