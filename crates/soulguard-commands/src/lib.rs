//! SoulGuard's commands. They answer with what should happen instead of calling the server, so
//! everything here is tested without one.
//!
//! A new command is one file in the folder of its area plus its name in the `area!` list there;
//! its texts go into `lang/<area>/`.

#![forbid(unsafe_code)]

mod admin;
mod region;
#[cfg(test)]
mod testing;

use std::sync::Arc;

use soulguard_core::view::View;
use soulkit::command::{self, App};

pub use region::Worlds;

/// The plugin, as its commands and their argument types see it.
#[derive(Clone, Copy, Debug)]
pub struct SoulGuard;

impl App for SoulGuard {
    /// The state the line began with.
    type Own = Arc<View>;
    type Effect = Effect;
}

/// What a command can want besides an answer. The plugin does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Reads regions from their files.
    Load {
        /// Of which worlds.
        worlds: Worlds,
        /// Whether changes that are not in the files may be lost.
        force: bool,
    },
    /// Writes regions to their files.
    Save(Worlds),
}

/// A command of SoulGuard.
pub type Command = command::Command<SoulGuard>;

/// Commands that share a first word.
pub type Group = command::Group<SoulGuard>;

/// The commands of each area, which has a folder here and in `lang/`.
pub const COMMANDS: command::Commands<SoulGuard> = &[admin::COMMANDS, region::COMMANDS];

#[cfg(test)]
mod tests {
    use soulkit::testing::{check_commands, check_random_lines};

    use super::*;
    use crate::testing::{anna, english};

    #[test]
    fn descriptions_and_texts_are_complete() {
        // The core and the plugin have texts as well.
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        check_commands(COMMANDS, &anna(), &english(), source);
        check_random_lines(
            COMMANDS,
            &anna(),
            &[
                "soulguard",
                "version",
                "rg",
                "load",
                "save",
                "-w",
                "-f",
                "world",
            ],
        );
    }
}
