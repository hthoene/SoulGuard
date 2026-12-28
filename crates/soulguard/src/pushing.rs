//! The flag `disable-collision`: whoever is inside pushes nobody and is not pushed. The server moves
//! mobs, and the client of each player moves them away from others, so both are told.

use std::sync::atomic::{AtomicBool, Ordering};

use soulguard_core::decide::Acting;
use soulguard_core::rule::movement;
use soulkit_protect_server::movement::Place;
use soulkit_server::sdk::{Ctx, Result, Uuid};

use crate::movement::{Movement, at};

/// What we have switched off for a player. The server has one switch of each kind for all plugins, so
/// one that was off already is left to whoever did it.
#[derive(Debug, Default)]
pub struct Unpushed {
    by_server: AtomicBool,
    by_client: AtomicBool,
}

impl Movement {
    /// Keeps a player from being pushed where a region says so, and ends it elsewhere. `None`: they
    /// leave, or the plugin stops.
    pub(crate) fn keep_unpushed(&self, ctx: &Ctx<'_>, player: u128, place: Option<&Place>) {
        let Some(online) = self.bypass.known.kept().players.get(player) else {
            return;
        };
        let is_unpushed = place.is_some_and(|place| {
            self.bypass.worlds.look(|view| {
                at(view, place).is_some_and(|at| {
                    let acting = Acting::player(player, &self.bypass.known);
                    let is_held_up = || self.bypass.is_held_up(player, at.world);
                    movement::passes_through(&at, &acting, is_held_up)
                })
            })
        });
        let being = ctx.entity(Uuid::from_u128(player));
        let Unpushed {
            by_server,
            by_client,
        } = &online.own.unpushed;
        switch(
            by_server,
            is_unpushed,
            || being.collidable(),
            |on| being.set_collidable(on),
        );
        switch(
            by_client,
            is_unpushed,
            || being.pushed_on_client(),
            |on| being.set_pushed_on_client(on),
        );
    }
}

/// Switches it off if it is on, or on again if it was us. Whoever is gone has none.
fn switch(
    is_ours: &AtomicBool,
    is_off: bool,
    is_on: impl FnOnce() -> Result<bool>,
    set: impl FnOnce(bool) -> Result<()>,
) {
    if is_off {
        if is_on().is_ok_and(|on| on) && set(false).is_ok() {
            is_ours.store(true, Ordering::Relaxed);
        }
    } else if is_ours.swap(false, Ordering::Relaxed) {
        let _ = set(true);
    }
}
