//! The flag `disable-collision`: whoever is inside pushes nobody and is not pushed. The server moves
//! mobs, and the client of each player moves them away from others, so both are told. Each plugin has
//! a say of its own there, which ends when the player leaves or the plugin stops.

use soulguard_core::decide::Acting;
use soulguard_core::rule::movement;
use soulkit_protect_server::movement::Place;
use soulkit_server::sdk::{Ctx, Uuid};

use crate::movement::{Movement, at};

impl Movement {
    /// Keeps a player from being pushed where a region says so, and ends it elsewhere. `None`: they
    /// leave, or the plugin stops. The server forgets what it was told then.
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
        if online.own.set_unpushed(is_unpushed) == is_unpushed || place.is_none() {
            return;
        }
        let being = ctx.entity(Uuid::from_u128(player));
        // Whoever is gone is not pushed anyway.
        let _ = being.set_pushed_on_server(!is_unpushed);
        let _ = being.set_pushed_on_client(!is_unpushed);
    }
}
