//! Whether regions hold up a player: the permission to pass them, and `/rg bypass`.

use std::sync::atomic::{AtomicU8, Ordering};

use soulguard_commands::{bypass_node, bypass_status, may_bypass};
use soulguard_core::view::World;
use soulkit::message::Message;

use crate::identity::Known;
use crate::nodes;
use crate::worlds::Worlds;

/// What a player has chosen with `/rg bypass` since they came.
#[derive(Debug, Default)]
pub struct Chosen(AtomicU8);

const ON: u8 = 1;
const OFF: u8 = 2;

impl Chosen {
    fn get(&self) -> Option<bool> {
        match self.0.load(Ordering::Relaxed) {
            ON => Some(true),
            OFF => Some(false),
            _ => None,
        }
    }

    fn set(&self, is_on: bool) {
        self.0
            .store(if is_on { ON } else { OFF }, Ordering::Relaxed);
    }
}

/// Who passes regions. Copies share it.
#[derive(Clone, Debug)]
pub struct Bypass {
    pub worlds: Worlds,
    pub known: Known,
}

impl Bypass {
    /// Whether the player passes regions where they have the permission to.
    pub fn is_on(&self, player: u128) -> bool {
        let online = self.known.kept().players.get(player);
        let chosen = online.and_then(|online| online.own.bypass.get());
        chosen.unwrap_or_else(|| !self.worlds.settings().regions.disable_bypass_by_default)
    }

    /// Changes that until the player leaves.
    pub fn set(&self, player: u128, is_on: bool) {
        if let Some(online) = self.known.kept().players.get(player) {
            online.own.bypass.set(is_on);
        }
    }

    /// Whether the regions of a world hold this player up. Asks for a permission, so only after
    /// a refusal.
    pub fn is_held_up(&self, player: u128, world: &World) -> bool {
        !self.is_on(player) || !self.may(player, &bypass_node(world))
    }

    /// What somebody who has joined is told; `None` unless an admin wants that and they may pass
    /// any regions.
    pub fn announcement(&self, player: u128) -> Option<Message> {
        let is_told = self.worlds.settings().regions.announce_bypass_status
            && may_bypass(&self.worlds.view(), |node| self.may(player, node));
        is_told.then(|| bypass_status(self.is_on(player)))
    }

    /// Whether a player has a permission.
    pub fn may(&self, player: u128, node: &str) -> bool {
        nodes::may(self.worlds.settings(), player, node)
    }
}
