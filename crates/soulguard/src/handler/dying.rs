//! What whoever dies in a region keeps.

use soulguard_core::flag::{Flag, KEEP_EXP, KEEP_INVENTORY, Value};
use soulkit_server::sdk::abi::events::level_fate;
use soulkit_server::sdk::abi::game_mode;
use soulkit_server::sdk::event::{PlayerDeath, PlayerDeathEvent};
use soulkit_server::sdk::{Ctx, Result};

use super::{Handlers, Topic};
use crate::plugin::SoulGuard;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<PlayerDeath>(Topic::Dying, keep)
}

fn keep(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut PlayerDeathEvent<'_>) {
    let player = ctx.player(event.player());
    let Ok(at) = ctx.entity(event.player()).location() else {
        return;
    };
    let wanted = plugin.at_player(&at, event.player().to_u128(), |at, acting| {
        let here = at.here();
        let wanted = |flag: Flag| match here.value(flag, acting) {
            Some(Value::Switch(keeps)) => Some(*keeps),
            _ => None,
        };
        (wanted(KEEP_INVENTORY), wanted(KEEP_EXP))
    });
    let Some((items, levels)) = wanted else {
        return;
    };
    if items.is_none() && levels.is_none() {
        return;
    }
    // Spectators keep everything, whatever the game rule says.
    if player.game_mode().ok() == Some(i64::from(game_mode::SPECTATOR)) {
        return;
    }
    let (fate, had_items) = (event.level_fate(), event.keep_inventory());
    let follows_items = fate == level_fate::WITH_INVENTORY;
    let had_levels = fate == level_fate::KEEP || follows_items && had_items;
    let (items, levels) = (items.unwrap_or(had_items), levels.unwrap_or(had_levels));
    event.set_keep_inventory(items);
    // What another plugin has decided about the levels stays unless a flag says otherwise.
    if levels == had_levels && (items == had_items || !follows_items) {
        return;
    }
    if items == levels {
        event.set_level_fate(level_fate::WITH_INVENTORY);
    } else if levels {
        event.set_level_fate(level_fate::KEEP);
    } else {
        event.set_level_fate(level_fate::RESET);
        event.set_new_level(0);
        event.set_new_total_experience(0);
        event.set_new_experience(0);
    }
    if levels {
        event.set_experience(0);
    } else if had_levels && items {
        // Kept experience was none to drop: as much as the game lets fall otherwise.
        let level = player.xp_level().unwrap_or(0);
        let falls = level.saturating_mul(7).clamp(0, 100);
        event.set_experience(i32::try_from(falls).unwrap_or(100));
    }
}
