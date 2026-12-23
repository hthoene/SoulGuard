//! SoulGuard's commands. They answer with what should happen instead of calling the server, so
//! everything here is tested without one.
//!
//! A new command is one file in the folder of its area plus its name in the `area!` list there;
//! its texts go into `lang/<area>/`.

#![forbid(unsafe_code)]

mod admin;

use std::convert::Infallible;

use soulkit::command::{self, App};

/// The plugin, as its commands and their argument types see it.
#[derive(Clone, Copy, Debug)]
pub struct SoulGuard;

impl App for SoulGuard {
    type Own = ();
    /// No command needs the server for more than its answer yet.
    type Effect = Infallible;
}

/// A command of SoulGuard.
pub type Command = command::Command<SoulGuard>;

/// Commands that share a first word.
pub type Group = command::Group<SoulGuard>;

/// The commands of each area, which has a folder here and in `lang/`.
pub const COMMANDS: command::Commands<SoulGuard> = &[admin::COMMANDS];

#[cfg(test)]
mod tests {
    use soulkit::testing::{English, Somebody, check_commands, check_random_lines};

    use super::*;

    #[test]
    fn descriptions_and_texts_are_complete() {
        let english = English::read(
            "soulguard",
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang"),
        );
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let anna = Somebody::player(());
        check_commands(COMMANDS, &anna, &english, source);
        check_random_lines(COMMANDS, &anna, &["soulguard", "version"]);
    }
}
