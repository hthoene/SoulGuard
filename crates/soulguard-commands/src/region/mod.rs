//! `/region`: the regions of a world.

use std::fmt::Debug;
use std::sync::Arc;

use soulkit::command::{Caller, Fault, Kind, Offers};
use soulkit::message::Message;

use crate::{Command, Group, SoulGuard};

soulkit::area! { Command: load, save }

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

/// A world by the name SoulGuard and its files give it.
#[derive(Clone, Copy, Debug)]
struct World;

impl Kind<SoulGuard> for World {
    type Value = Arc<str>;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulGuard>) -> Result<Arc<str>, Fault> {
        let world = caller.own().find(text);
        world
            .map(|world| Arc::clone(&world.name))
            .ok_or_else(|| Fault::all(text, Message::new("common.unknown-world")))
    }

    fn suggest(&self, caller: &dyn Caller<SoulGuard>, offers: &mut Offers<'_>) {
        for world in caller.own().worlds() {
            offers.add(&world.name);
        }
    }

    fn explain(&self) -> Message {
        Message::new("common.kind.world")
    }
}
