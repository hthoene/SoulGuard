//! The settings of `config.toml`. A new one is an entry here; the file, its comments, its checks
//! and the defaults come from that.

use soulkit::config::Switch;
use soulkit::settings;

/// The name of the file.
pub const FILE: &str = "config.toml";

settings! {
    /// SoulGuard's settings. A wrong value is reported with its line, and its default stays in force.
    pub struct Settings {
        commands: Commands,
    }
}

settings! {
    pub struct Commands {
        /// Whether SoulGuard also answers to the names admins know from elsewhere: /worldguard and /wg.
        /// A name another plugin has already taken stays with it. Takes effect after a restart.
        familiar_names: bool = true => Switch,
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::check_settings;

    use super::*;

    #[test]
    fn every_setting_is_explained_and_reads_its_own_default() {
        check_settings::<Settings>();
    }
}
