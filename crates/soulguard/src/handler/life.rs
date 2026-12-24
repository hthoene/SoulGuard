//! Items that do not wear out, breathing under water, and conduits.

use soulguard_core::decide::Identity as _;
use soulguard_core::flag;
use soulkit_server::sdk::abi::events::effect_cause;
use soulkit_server::sdk::event::{
    ActionEvent, EntityAirChange, EntityPotionEffect, Event as _, ItemDamage,
};
use soulkit_server::sdk::{Ctx, Key, Result, Uuid};

use super::{Handlers, Topic};
use crate::plugin::SoulGuard;

/// Its members breathe under water with `auto-no-drowning-group`.
const DIVERS: &str = "wg-amphibious";
const HEAD: &str = "armor.head";
const PUMPKIN: &str = "minecraft:carved_pumpkin";

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<ItemDamage>(Topic::Wear, |plugin, ctx, event| {
        if is_player(plugin, event.entity()) && lasts(plugin, ctx, event.entity()) {
            event.cancel();
        }
    })?;
    handlers.add::<EntityAirChange>(Topic::Breathe, breathe)?;
    handlers.add::<EntityPotionEffect>(Topic::Conduit, |plugin, ctx, event| {
        if event.cause() == effect_cause::CONDUIT
            && event.has_new()
            && plugin.is_set_around(ctx, event.entity(), |settings| {
                settings.gameplay.disable_conduit_effects
            })
        {
            event.cancel();
        }
    })
}

fn is_player(plugin: &SoulGuard, being: Uuid) -> bool {
    plugin.known.kept().players.is_online(being.to_u128())
}

/// Whether what a player wears and holds does not wear out where they are.
fn lasts(plugin: &SoulGuard, ctx: &Ctx<'_>, player: Uuid) -> bool {
    let Ok(at) = ctx.entity(player).location() else {
        return false;
    };
    let player = player.to_u128();
    let lasts = plugin.at_player(&at, player, |at, acting| {
        !at.world.settings.protection.item_durability
            || at.refuses(flag::ITEM_DURABILITY, acting)
                && plugin.bypass.is_held_up(player, at.world)
    });
    lasts.unwrap_or(false)
}

/// Whoever would lose air gets all of it instead, so that they do not drown with the last bit.
fn breathe(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut ActionEvent<'_>) {
    let player = event.entity();
    if !is_player(plugin, player) {
        return;
    }
    let diver = ctx.entity(player);
    let Ok(air) = diver.air() else {
        return;
    };
    if i64::from(event.value()) >= air {
        return;
    }
    let is_in_group = || {
        plugin.worlds.settings().auto_no_drowning_group
            && plugin.known.is_in_group(player.to_u128(), DIVERS)
    };
    let has_pumpkin = || {
        let head = diver.slot(HEAD).and_then(|head| head.kind());
        head.and_then(Key::name).is_ok_and(|head| head == PUMPKIN)
    };
    let is_scuba = || {
        plugin.is_set_around(ctx, player, |settings| settings.default.pumpkin_scuba)
            && has_pumpkin()
    };
    if (is_in_group() || is_scuba())
        && let Ok(all) = diver.max_air()
        && let Ok(all) = i32::try_from(all)
    {
        event.set_value(all);
    }
}
