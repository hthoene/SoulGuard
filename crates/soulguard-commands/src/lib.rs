//! SoulGuard's commands. They answer with what should happen instead of calling the server, so
//! everything here is tested without one.
//!
//! A new command is one file in the folder of its area plus its name in the `area!` list there;
//! its texts go into `lang/<area>/`.

#![forbid(unsafe_code)]

mod access;
mod admin;
mod look;
mod region;
pub mod seen;
mod similar;
#[cfg(test)]
mod testing;
mod value;

use std::sync::Arc;

use soulguard_core::region::Shape;
use soulguard_core::view::WorldKey;
use soulkit::command::{self, App, run};
use soulkit::message::Message;
use soulkit::pos::BlockBox;

pub use admin::may_any;
pub use region::{
    Migrated, Worlds, as_selection, ask_block, bypass_node, bypass_status, may_bypass,
    migrate_uuids,
};
pub use seen::{Location, Seen, Server};

/// The plugin, as its commands and their argument types see it.
#[derive(Clone, Copy, Debug)]
pub struct SoulGuard;

impl App for SoulGuard {
    type Own = Seen;
    type Effect = Effect;
}

/// What a command can want besides an answer. The plugin does it.
#[derive(Clone, Debug, PartialEq)]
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
    /// Tells about a region that was made or moved, and adds a word if the game itself protects
    /// the spawn there.
    AtSpawn {
        /// In which world.
        world: WorldKey,
        /// The box around the region.
        area: BlockBox,
        /// The answer so far.
        lines: Vec<Message>,
    },
    /// Selects a region for the player, then answers.
    Select {
        /// In which world.
        world: WorldKey,
        /// What to select.
        shape: Shape,
        /// The answer.
        lines: Vec<Message>,
    },
    /// Takes the player somewhere. Others can refuse that, then there is no answer.
    Teleport {
        /// Where to.
        to: Location,
        /// The answer.
        line: Message,
        /// What the region says instead of it; empty for silence.
        text: Option<Arc<str>>,
    },
}

/// A command of SoulGuard.
pub type Command = command::Command<SoulGuard>;

/// What a command gets besides its arguments.
type Call<'a> = run::Call<'a, SoulGuard>;

/// How a command ends.
type Answer = run::Answer<SoulGuard>;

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
                "flag",
                "inn",
                "pvp",
                "deny",
                "g:",
                "-b",
                "0,0,0,1,1,1",
                "-g",
                "all",
                "define",
                "list",
            ],
        );
    }
}
