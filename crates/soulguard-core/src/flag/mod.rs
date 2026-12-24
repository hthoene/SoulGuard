//! Flags: what a region permits, refuses or changes beyond membership.
//!
//! | Module | For |
//! |---|---|
//! | `list` | [`Flag`] and what is known about each one |
//! | `foreign` | flags of other plugins, which come while the server runs |
//! | `overrides`, `protection`, `mobs`, `nature`, `movement`, `players`, `extra` | the flags themselves |
//! | `value`, `entries` | kinds of values and of entries of lists, reading and writing them |
//! | `group` | for whom a value holds |
//! | `set` | compact sets of flags |
//! | `table` | the flags of one region |
//!
//! A new flag is one line in the file of its section; its number, the constant and its place in
//! [`Flag::all`] come from that.
//!
//! ```
//! use soulguard_core::flag::{self, Flag, Flags, Group, State, Value};
//!
//! let chest = Flag::find("Chest-Access").unwrap();
//! assert_eq!(chest, flag::CHEST_ACCESS);
//!
//! let mut flags = Flags::default();
//! let value = Value::parse(chest.kind(), "deny", "world").unwrap();
//! assert!(flags.set(chest, value) && flags.set_group(chest, Some(Group::Nonmembers)));
//! assert_eq!(flags.state(chest), Some(State::Deny));
//! assert_eq!(flags.group(chest), Group::Nonmembers);
//! ```

mod entries;
mod extra;
mod foreign;
mod group;
mod list;
mod mobs;
mod movement;
mod nature;
mod overrides;
mod players;
mod protection;
mod set;
mod table;
mod value;

pub use entries::{Effect, Entries, Sound, repeat};
pub use extra::*;
#[cfg(test)]
pub(crate) use foreign::testing::hundred;
pub use foreign::{KINDS, MAX_NAME, New, NotAdded};
pub use group::{Group, Standing};
pub use list::{Default, Flag, Note};
pub use mobs::*;
pub use movement::*;
pub use nature::*;
pub use overrides::*;
pub use players::*;
pub use protection::*;
pub use set::FlagSet;
pub use table::{Flags, Unread};
pub use value::{
    GameMode, Glide, Kind, Level, List, MAX_ENTRIES, Place, State, Value, Weather, Wrong,
};
