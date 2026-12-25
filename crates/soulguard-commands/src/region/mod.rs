//! `/region`: the regions of a world.

use std::fmt::Debug;
use std::sync::Arc;

use soulkit::command::Caller;

use crate::{Command, Group, SoulGuard};

mod area;
pub(crate) mod kind;
mod people;
pub mod rights;
mod wand;

soulkit::area! {
    Command:
    define, redefine, claim, remove,
    addowner, addmember, removeowner, removemember,
    flag, flags, info, list,
    setpriority, setparent,
    select, teleport, bypass,
    load, save, takeback, migrateheights, migrateuuid,
}

pub use bypass::{bypass_node, bypass_status, may_bypass};
pub use flag::not_kept;
pub use migrateuuid::{Migrated, migrate_uuids};
pub use wand::ask_block;

/// The permission of commands that only show something, so a click may run them.
pub const SHOWS: &str = info::NODE;

const REGION: Group = Group::new(&["region", "rg"]);

/// The worlds a command is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Worlds {
    /// All of them.
    All,
    /// The one with this name.
    Named(Arc<str>),
    /// The one with this dimension, in which the sender is.
    Here(String),
}

impl Worlds {
    /// The named world, else the sender's, else all.
    fn new(named: Option<Arc<str>>, caller: &dyn Caller<SoulGuard>) -> Self {
        let here = || caller.world().map(Self::Here);
        named.map(Self::Named).or_else(here).unwrap_or(Self::All)
    }
}
