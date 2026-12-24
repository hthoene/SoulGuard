//! Experience from beings, blocks, furnaces, grindstones, fishing, bottles, breeding and trading.
//! Orbs that lie there already are left alone.

use soulguard_core::decide::Acting;
use soulguard_core::flag::EXP_DROPS;
use soulkit::pos::BlockPos;
use soulkit_server::sdk::abi::entities::xp_orb_reason;
use soulkit_server::sdk::abi::events::spawn_reason;
use soulkit_server::sdk::event::{
    BlockBreak, BlockExp, EntityDrops, EntitySpawn, EntitySpawnEvent, Event as _, FurnaceExtract,
    PlayerFish, action::ExpBottle,
};
use soulkit_server::sdk::{Ctx, Result, Uuid, WorldHandle, abi};
use soulkit_server::worlds;

use super::{Handlers, Topic};
use crate::plugin::SoulGuard;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<EntityDrops>(Topic::Experience, |plugin, ctx, event| {
        if event.experience() > 0 && is_none_from(plugin, ctx, event.entity(), event.killer()) {
            event.set_experience(0);
        }
    })?;
    handlers.add::<BlockBreak>(Topic::Experience, |plugin, _, event| {
        let at = block(event.pos());
        if event.experience() > 0 && is_none(plugin, event.world(), at, event.player()) {
            event.set_experience(0);
        }
    })?;
    handlers.add::<FurnaceExtract>(Topic::Experience, |plugin, ctx, event| {
        if event.experience() > 0
            && let Ok(at) = ctx.entity(event.player()).location()
            && is_none(plugin, at.world, block(event.pos()), event.player())
        {
            event.set_experience(0);
        }
    })?;
    // Grindstones, broken furnaces and results a number key takes.
    handlers.add::<BlockExp>(Topic::Experience, |plugin, _, event| {
        let at = block(event.pos());
        if event.experience() > 0 && is_none(plugin, event.world(), at, event.player()) {
            event.set_experience(0);
        }
    })?;
    handlers.add::<PlayerFish>(Topic::Experience, |plugin, ctx, event| {
        if event.experience() > 0 && is_none_from(plugin, ctx, event.player(), event.player()) {
            event.set_experience(0);
        }
    })?;
    handlers.add::<ExpBottle>(Topic::Experience, |plugin, ctx, event| {
        if event.value() > 0 && is_none_from(plugin, ctx, event.entity(), Uuid::NIL) {
            event.set_value(0);
        }
    })?;
    handlers.add::<EntitySpawn>(Topic::Experience, orb)
}

/// Refuses the orb itself where no event before it names the experience, and for trades: without the
/// experience of `PLAYER_TRADE` a villager would never reach the next level.
fn orb(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut EntitySpawnEvent<'_>) {
    if event.reason() != spawn_reason::DEFAULT {
        return;
    }
    let orb = ctx.entity(event.entity());
    // Fails for all that is no orb.
    let Ok(reason) = orb.xp_orb_reason() else {
        return;
    };
    let who = orb.xp_orb_trigger().ok().flatten().unwrap_or(Uuid::NIL);
    let is_asked = match u32::try_from(reason).unwrap_or(xp_orb_reason::UNKNOWN) {
        xp_orb_reason::BREED | xp_orb_reason::VILLAGER_TRADE => true,
        // With a player BLOCK_BREAK has asked.
        xp_orb_reason::BLOCK_BREAK => who.is_nil(),
        _ => false,
    };
    if !is_asked {
        return;
    }
    let at = event.at();
    if is_none(plugin, at.world, worlds::block(at.pos), who) {
        event.cancel();
    }
}

const fn block(at: abi::BlockPos) -> BlockPos {
    BlockPos::new(at.x, at.y, at.z)
}

/// The same where a being is.
fn is_none_from(plugin: &SoulGuard, ctx: &Ctx<'_>, being: Uuid, who: Uuid) -> bool {
    let at = ctx.entity(being).location();
    at.is_ok_and(|at| is_none(plugin, at.world, worlds::block(at.pos), who))
}

/// Whether nothing gives experience at this block. `who` gets it, if anybody is known.
fn is_none(plugin: &SoulGuard, world: WorldHandle, at: BlockPos, who: Uuid) -> bool {
    let answer = plugin.at_block(world, at, |at| {
        let acting = if who.is_nil() {
            Acting::nature()
        } else {
            Acting::player(who.to_u128(), &plugin.known)
        };
        at.world.settings.protection.disable_xp_orb_drops || at.refuses(EXP_DROPS, &acting)
    });
    answer.unwrap_or(false)
}
