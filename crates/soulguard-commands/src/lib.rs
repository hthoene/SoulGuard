//! SoulGuard's commands. They answer with what should happen instead of calling the server, so
//! everything here is tested without one.
//!
//! A new command is one file in the folder of its area plus its name in the `area!` list there;
//! its texts go into `lang/<area>/`.

#![forbid(unsafe_code)]

mod access;
mod admin;
mod look;
mod player;
#[cfg(test)]
mod reference;
mod region;
mod running;
pub mod seen;
mod similar;
#[cfg(test)]
mod testing;
pub mod value;

use std::sync::Arc;

use soulguard_core::region::Shape;
use soulguard_core::view::WorldKey;
use soulkit::command::caller::OnlinePlayer;
use soulkit::command::{self, App, Caller, Outcome, Sender, run};
use soulkit::message::Message;
use soulkit::pos::BlockBox;

pub use admin::{Asked, Decided, Found, Question, Sight, cleared, explain, may_any, reason};
pub use player::{Deed, Pile, join};
pub use region::rights;
pub use region::{
    Migrated, Worlds, ask_block, bypass_node, bypass_status, may_bypass, migrate_uuids, not_kept,
};
pub use running::{Running, Work};
pub use seen::{Location, Seen, Server};

/// Declares the modules of commands that are words of their own and exist below `/soulguard` as
/// well, in case another plugin has the word. Lists the `COMMAND` of each as `COMMANDS`.
macro_rules! both_ways {
    ($($name:ident),* $(,)?) => {
        $(mod $name;)*

        /// The commands of this area.
        pub const COMMANDS: &[&$crate::Command] = &[$(
            &$name::COMMAND,
            &$name::COMMAND.within(&$crate::admin::SOULGUARD),
        )*];
    };
}
pub(crate) use both_ways;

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
    /// Gives a world the regions that were put aside for another one of its name.
    TakeBack {
        /// Its name.
        world: Arc<str>,
        /// The folder they are in; the last one without.
        which: Option<String>,
    },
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
    /// Does something to players, then answers with [`Deed::answer`].
    Do {
        /// What.
        deed: Deed,
        /// To whom.
        players: Vec<OnlinePlayer>,
        /// Whether those of them who have not typed the command are told.
        is_told: bool,
    },
    /// Removes from all worlds what `/stoplag` is about, then answers with these lines and with
    /// [`cleared`] for each world.
    Clear(Vec<Message>),
    /// Puts equal items of this player together, as [`join`] does.
    Stack(u128),
    /// Points a player's compass to where another one is now, or to the spawn of the world they
    /// are in. It stays there until they die or change the world.
    Point {
        /// Whose compass.
        who: u128,
        /// To whom, or to the spawn.
        to: Option<u128>,
    },
    /// Explains what would happen, with [`explain`].
    Why(Question),
}

/// A command of SoulGuard.
pub type Command = command::Command<SoulGuard>;

/// What a command gets besides its arguments.
type Call<'a> = run::Call<'a, SoulGuard>;

/// How a command ends.
type Answer = run::Answer<SoulGuard>;

/// Work off the tick that `/soulguard running` shows as long as it takes.
fn later(
    seen: &Seen,
    what: Message,
    job: impl FnOnce(&dyn Caller<SoulGuard>) -> Answer + Send + 'static,
) -> Outcome<SoulGuard> {
    let work = seen.running.begin(what);
    Outcome::later(move |caller| {
        let _work = work;
        job(caller)
    })
}

/// Whether the sender counts as the console but does not sit there, such as an RCON client: what
/// everybody and the console are told, they read only as an answer.
fn reads_only_answers(caller: &dyn Caller<SoulGuard>) -> bool {
    caller.sender() == Sender::Console && caller.attended() == Some(false)
}

/// Commands that share a first word.
pub type Group = command::Group<SoulGuard>;

/// The commands of each area, which has a folder here and in `lang/`.
pub const COMMANDS: command::Commands<SoulGuard> = &[
    admin::COMMANDS,
    admin::FIRE,
    admin::LAG,
    player::COMMANDS,
    region::COMMANDS,
];

#[cfg(test)]
mod tests {
    use soulkit::testing::{check_commands, check_languages, check_random_lines};

    use super::*;
    use crate::testing::{anna, english};

    #[test]
    fn languages_fit() {
        check_languages(concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang"));
    }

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
                "god",
                "why",
                "break",
                "#near",
                "*",
                "stopfire",
                "stoplag",
                "confirm",
            ],
        );
    }
}
