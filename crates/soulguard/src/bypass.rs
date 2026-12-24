//! Whether regions hold up a player: the permission to pass them, and `/rg bypass`.

use std::cell::OnceCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use soulguard_commands::{bypass_node, bypass_status, may_bypass};
use soulguard_core::decide::{Protection, Why};
use soulguard_core::view::World;
use soulguard_core::{flag, rule};
use soulkit::message::Message;
use soulkit_protect::{Action, What};
use soulkit_protect_server::Refusal;
use soulkit_server::sdk::{Key, WorldHandle, raw};

use crate::identity::Known;
use crate::nodes;
use crate::worlds::{Worlds, key};

/// What a player has chosen with `/rg bypass` since they came.
#[derive(Debug, Default)]
pub struct Chosen(AtomicU8);

const ON: u8 = 1;
const OFF: u8 = 2;

/// Whoever has it changes blocks with editing tools where the flag `worldedit` is deny.
const EDITOR: &str = "soulguard.worldedit.bypass";

/// Whoever has it lights fires although `ignition.block-lighter` is set.
const LIGHTER: &str = "soulguard.override.lighter";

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
    /// Runs `ask` on the regions of a world; `None`: the world is not known.
    #[inline]
    pub fn ground<R>(
        &self,
        world: WorldHandle,
        ask: impl FnOnce(&Protection<'_>) -> R,
    ) -> Option<R> {
        self.worlds.with(key(world), |world| {
            ask(&Protection::new(world, &self.known))
        })
    }

    /// Whether the player may do it although it is refused.
    pub fn overrules(&self, player: u128, refusal: &Refusal<'_, Why>) -> bool {
        // What a setting forbids holds for admins as well.
        if refusal.why == Why::Setting {
            return refusal.case.action == Action::Light && self.may(player, LIGHTER);
        }
        // Whoever may do everything can still be hurt by mobs, and is not let into fights.
        let is_fight = matches!(
            refusal.why,
            Why::Flag {
                flag: flag::PVP,
                ..
            }
        );
        if refusal.case.action == Action::MobHurtsPlayer || is_fight {
            return false;
        }
        if self.is_whitelisted(refusal) {
            return true;
        }
        let passes = |world: &World| !self.is_held_up(player, world);
        let world = key(refusal.world);
        self.worlds.with(world, passes).unwrap_or(false)
    }

    /// The same for tools that change many blocks. Keeps the answers, so it is for one question
    /// from one player.
    pub fn overrules_tools(&self, player: u128, world: WorldHandle) -> impl Fn(Why) -> bool {
        let (regions, flag) = (OnceCell::new(), OnceCell::new());
        move |why| {
            let is_flag = matches!(why, Why::Flag { flag, .. } if flag == flag::WORLDEDIT);
            why != Why::Setting
                && (*regions.get_or_init(|| {
                    let passes = |world: &World| !self.is_held_up(player, world);
                    self.worlds.with(key(world), passes).unwrap_or(false)
                }) || is_flag
                    && *flag.get_or_init(|| self.is_on(player) && self.may(player, EDITOR)))
        }
    }

    /// Whether it only uses something from `event-handling.interaction-whitelist`.
    fn is_whitelisted(&self, refusal: &Refusal<'_, Why>) -> bool {
        if !rule::is_use(refusal.case.action) {
            return false;
        }
        let list = |world: &World| {
            let settings = &world.settings;
            let is_empty = settings.event_handling.interaction_whitelist.is_empty();
            (!is_empty).then(|| Arc::clone(settings))
        };
        let Some(settings) = self.worlds.with(key(refusal.world), list).flatten() else {
            return false;
        };
        let name = match refusal.case.what {
            What::Block(state) => raw::blocks::state_text(state.0).ok(),
            What::Being(being) => Key::from_raw(being.number).name().ok(),
            What::Nothing => None,
        };
        name.is_some_and(|name| {
            let name = name.split('[').next().unwrap_or_default();
            let mut list = settings.event_handling.interaction_whitelist.iter();
            list.any(|known| known == name)
        })
    }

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
        nodes::may(&self.worlds.settings(), player, node)
    }
}
