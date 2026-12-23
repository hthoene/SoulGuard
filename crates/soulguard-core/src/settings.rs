//! The settings of `config.toml`. A new one is an entry here; the file, its comments, its checks
//! and the defaults come from that.
//!
//! A world can have a file of its own with what differs there, [`load_world`]. A setting that
//! exists only for the whole server is named in [`ONLY_SERVER`] as well.

use std::path::Path;

use soulkit::config::{self, Choice, Switch, Whole};
use soulkit::files::Problem;
use soulkit::settings;

/// The name of the file.
pub const FILE: &str = "config.toml";

/// The settings that exist only for the whole server. In the file of a world they are mistakes.
pub const ONLY_SERVER: &[&str] = &["commands.familiar-names"];

settings! {
    /// SoulGuard's settings. A wrong value is reported with its line, and its default stays in force.
    ///
    /// They hold for all worlds. What differs in one world goes into worlds/<world>/config.toml below
    /// this folder, under the same names; everything that is not there stays as it is here.
    pub struct Settings {
        /// Whether a player sees a little smoke at the block or being that was refused to them.
        use_particle_effects: bool = true => Switch,
        commands: Commands,
        refusals: Refusals,
        protection: Protection,
    }
}

settings! {
    /// Only here, not for single worlds.
    pub struct Commands {
        /// Whether SoulGuard also answers to the names admins know from elsewhere: /worldguard and /wg.
        /// A name another plugin has already taken stays with it. Takes effect after a restart.
        familiar_names: bool = true => Switch,
    }
}

/// Where a player reads something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// In the chat.
    Chat,
    /// Above the hotbar.
    ActionBar,
    /// Not at all.
    Nowhere,
}

settings! {
    /// How a player learns that something was refused. The text itself is in the language files, for
    /// single regions in the flag deny-message.
    pub struct Refusals {
        /// Where the text stands: "chat", "action-bar" (above the hotbar) or "nowhere".
        show: Show = Show::Chat => Choice(&[
            ("chat", Show::Chat),
            ("action-bar", Show::ActionBar),
            ("nowhere", Show::Nowhere),
        ]),
        /// After how many thousandths of a second a player is told again at the earliest. 0: every time.
        repeat_after_ms: u32 = 500 => Whole(0, 600_000),
    }
}

settings! {
    pub struct Protection {
        /// Where regions overlap, only those with the highest priority there say who is a member.
        /// Advisable for plots in a town, whose people shall not count as members of the plots.
        use_max_priority_association: bool = false => Switch,
    }
}

/// The settings of the whole server from the plugin's folder; writes the file if there is none.
/// Touches files.
pub fn load(folder: &Path) -> (Settings, Vec<Problem>) {
    config::load(&folder.join(FILE), FILE)
}

/// The settings of a world from its folder. What its file does not name is as in `server`, also
/// without a file. `name` is the folder as problems name it. Touches files.
pub fn load_world(server: &Settings, folder: &Path, name: &str) -> (Settings, Vec<Problem>) {
    let name = format!("{name}/{FILE}");
    config::load_part(server, &folder.join(FILE), &name, ONLY_SERVER)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use soulkit::config::Section as _;
    use soulkit::testing::{check_settings, folder};

    use super::*;

    #[test]
    fn every_setting_is_explained_and_reads_its_own_default() {
        check_settings::<Settings>();
    }

    #[test]
    fn settings_only_for_the_server_exist() {
        let mut names = Vec::new();
        for part in Settings::default().parts("") {
            names.extend(
                part.entries
                    .iter()
                    .map(|entry| format!("{}.{}", part.path, entry.name)),
            );
        }
        for name in ONLY_SERVER {
            assert!(names.iter().any(|known| known == name), "{name}");
        }
    }

    #[test]
    fn a_world_differs_only_in_what_its_file_names() {
        let folder = folder("settings-world");
        fs::write(folder.join(FILE), "commands.familiar-names = false").unwrap();
        let (server, problems) = load(&folder);
        assert!(problems.is_empty() && !server.commands.familiar_names);
        let world = folder.join("worlds/world");
        assert_eq!(load_world(&server, &world, ""), (server.clone(), vec![]));

        fs::create_dir_all(&world).unwrap();
        let text = "protection.use-max-priority-association = true\ncommands.familiar-names = true";
        fs::write(world.join(FILE), text).unwrap();
        let (here, problems) = load_world(&server, &world, "worlds/world");
        assert!(here.protection.use_max_priority_association && !here.commands.familiar_names);
        assert_eq!(problems.len(), 1);
        assert_eq!(
            (problems[0].file.as_str(), problems[0].line),
            ("worlds/world/config.toml", Some(2))
        );
    }
}
