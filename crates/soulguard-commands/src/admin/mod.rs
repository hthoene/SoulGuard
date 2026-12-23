//! `/soulguard`: the plugin itself.

use crate::{Command, Group};

soulkit::area! { Command: version }

const SOULGUARD: Group = Group::new(&["soulguard"]).familiar(&["worldguard", "wg"]);
