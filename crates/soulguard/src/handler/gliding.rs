//! The flag `glide`: elytra that do not work, and gliding without them.

use soulguard_core::flag::Glide;
use soulkit_protect::BlockState;
use soulkit_protect_server::Kept;
use soulkit_server::sdk::abi::events::toggle_kind;
use soulkit_server::sdk::event::{EntityToggle, Event as _, PlayersMoved};
use soulkit_server::sdk::{Ctx, Result, Uuid};
use soulkit_server::worlds;

use super::{Handlers, Topic};
use crate::plugin::SoulGuard;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<EntityToggle>(Topic::Glide, |plugin, ctx, event| {
        if event.toggle() != toggle_kind::GLIDE {
            return;
        }
        let is_refused = match glides(plugin, event.entity()) {
            Some(Glide::Deny) => event.on(),
            // The game ends it in each tick for whoever has no elytra.
            Some(Glide::Force) => {
                !event.on() && is_airborne(plugin.known.kept(), ctx, event.entity())
            }
            Some(Glide::Allow) | None => false,
        };
        if is_refused {
            event.cancel();
        }
    })?;
    handlers.add::<PlayersMoved>(Topic::Glide, |plugin, ctx, event| {
        for one in event.moves() {
            if glides(plugin, one.player) == Some(Glide::Force) {
                glide(plugin.known.kept(), ctx, one.player, Glide::Force);
            }
        }
    })
}

/// What the regions around a player say about gliding.
#[inline]
fn glides(plugin: &SoulGuard, player: Uuid) -> Option<Glide> {
    let online = plugin.known.kept().players.get(player.to_u128())?;
    online.own.glides()
}

/// Lets a player in the air glide, or ends it.
pub fn glide(kept: &Kept<SoulGuard>, ctx: &Ctx<'_>, player: Uuid, how: Glide) {
    let being = ctx.entity(player);
    let glides = match how {
        Glide::Allow => return,
        Glide::Deny => false,
        Glide::Force => true,
    };
    if being.gliding().is_ok_and(|now| now != glides) && (!glides || is_airborne(kept, ctx, player))
    {
        // Whoever is gone does not glide anyway.
        let _ = being.set_gliding(glides);
    }
}

/// Whether nothing holds a player: no ground, no water, no vehicle, and they do not fly.
fn is_airborne(kept: &Kept<SoulGuard>, ctx: &Ctx<'_>, player: Uuid) -> bool {
    let being = ctx.entity(player);
    let is_held = || -> Result<bool> {
        if being.on_ground()? || ctx.player(player).flying()? || being.vehicle()?.is_some() {
            return Ok(true);
        }
        let at = being.location()?;
        let feet = worlds::sdk_block(worlds::block(at.pos));
        let feet = ctx.world(at.world).block(feet)?;
        Ok(kept.catalog().is_fluid(BlockState(feet.0)))
    };
    is_held().is_ok_and(|is_held| !is_held)
}
