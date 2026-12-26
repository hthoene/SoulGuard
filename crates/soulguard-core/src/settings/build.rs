//! Permissions for building, independently of regions.

use soulkit::config::{Switch, Text, Whole};
use soulkit::settings;

settings! {
    /// Permissions for everything players place, break, use and hurt, whether a region is there or
    /// not, such as soulguard.build.block.place.stone. Which there are is in docs/reference.md.
    pub struct BuildPermissionNodes {
        /// Whether players need them. Operators have all of them.
        enable: bool = false => Switch; mark(careful),
        /// What somebody reads who lacks one. It can have colours such as &e, and %what%, %name% and
        /// %world%. "": SoulGuard's own text, which names the block, being or item.
        deny_message: String = String::new() => Text; mark(normal),
        /// For how many thousandths of a second the answer for a player is kept. A change in a plugin for
        /// permissions counts at once if the plugin tells of it, otherwise after this at the latest.
        /// 0: it is asked for every time.
        keep_answers_ms: u32 = 3000 => Whole(0, 60_000); mark(normal) unit "ms",
    }
}
