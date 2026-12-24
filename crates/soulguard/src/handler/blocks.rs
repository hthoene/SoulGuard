//! Settings that name blocks: which do not fall, what lava and snow come to lie on, and what stays
//! without a wall or frame.

use soulguard_core::settings::{BlockSet, Blocks};
use soulguard_core::view::World;
use soulkit_protect::catalog::Kind;
use soulkit_protect::{Action, BlockState};
use soulkit_protect_server::Protects as _;
use soulkit_server::sdk::abi::blocks::destroy_flag;
use soulkit_server::sdk::abi::item_stack;
use soulkit_server::sdk::event::{
    BlockBreak, BlockDestroy, BlockFluidFlow, BlockForm, EntityChangeBlock, Event as _,
};
use soulkit_server::sdk::{BlockPos, Ctx, Owner, Result, Uuid, WorldHandle, raw, scheduler};

use super::{Handlers, Topic};
use crate::plugin::SoulGuard;
use crate::worlds::{Worlds, key};

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    // A block that begins to fall leaves air or a fluid behind.
    handlers.add::<EntityChangeBlock>(Topic::Hang, |plugin, ctx, event| {
        let catalog = plugin.kept().catalog();
        let begins = catalog.kind(event.kind()) == Kind::FallingBlock
            && catalog.is_passable(BlockState(event.state()));
        if begins && plugin.lists(ctx, event.world(), event.pos(), |blocks| &blocks.hang) {
            event.cancel();
        }
    })?;
    handlers.add::<BlockFluidFlow>(Topic::LavaSpread, |plugin, ctx, event| {
        let new = BlockState(event.new_state());
        let is_lava = plugin.kept().catalog().flows(new) == Some(Action::FlowLava);
        let below = below(event.pos());
        if is_lava && !plugin.may_lie(ctx, event.world(), below, |blocks| &blocks.below_lava) {
            event.cancel();
        }
    })?;
    handlers.add::<BlockForm>(Topic::SnowFall, |plugin, ctx, event| {
        let new = BlockState(event.new_state());
        let is_snow = plugin.kept().catalog().appears(new) == Some(Action::SettleSnow);
        let below = below(event.pos());
        if is_snow && !plugin.may_lie(ctx, event.world(), below, |blocks| &blocks.below_snow) {
            event.cancel();
        }
    })?;
    handlers.add::<BlockDestroy>(Topic::Rope, |plugin, ctx, event| {
        let (world, at, state) = (event.world(), event.pos(), event.old_state());
        if !plugin.is_rope(world, state) {
            return;
        }
        let is_rope = |state| plugin.is_rope(world, state);
        if !survives(ctx, world, at, state) && is_held_above(ctx, world, at, is_rope) {
            event.cancel();
        } else {
            let_go(&plugin.worlds, world, at);
        }
    })?;
    handlers.add::<BlockBreak>(Topic::Rope, |plugin, _, event| {
        if plugin.is_rope(event.world(), event.state()) {
            let_go(&plugin.worlds, event.world(), event.pos());
        }
    })?;
    handlers.add::<BlockDestroy>(Topic::Frameless, |plugin, _, event| {
        let state = BlockState(event.old_state());
        let stays = |world: &World| world.blocks.frameless.has(state);
        if plugin.worlds.with(key(event.world()), stays) == Some(true) {
            event.cancel();
        }
    })
}

/// Whether something holds a block where it is.
pub(super) fn survives(ctx: &Ctx<'_>, world: WorldHandle, at: BlockPos, state: u32) -> bool {
    raw::blocks::can_survive(ctx, world, at, state).unwrap_or(true)
}

/// Whether the topmost of the ladders right above a place has a wall.
fn is_held_above(
    ctx: &Ctx<'_>,
    world: WorldHandle,
    mut at: BlockPos,
    is_rope: impl Fn(u32) -> bool,
) -> bool {
    let mut top = None;
    loop {
        at.y += 1;
        match ctx.world(world).block(at) {
            Ok(state) if is_rope(state.0) => top = Some((at, state.0)),
            _ => break,
        }
    }
    top.is_some_and(|(at, state)| survives(ctx, world, at, state))
}

/// Once the ladder at this place is gone, those below fall down to the first one with a wall, which
/// is the topmost now. The game itself asks a ladder only when its wall changes.
fn let_go(worlds: &Worlds, world: WorldHandle, mut at: BlockPos) {
    let worlds = worlds.clone();
    // Fails only when the server stops.
    let _ = scheduler::run_on(Owner::Region(world, at), 0, move |ctx| {
        let ladder = |at| {
            let state = ctx.world(world).block(at).ok()?.0;
            let is_rope = worlds.with(key(world), |world| world.blocks.rope.has(BlockState(state)));
            (is_rope == Some(true)).then_some(state)
        };
        // Somebody has refused it.
        if ladder(at).is_some() {
            return Ok(());
        }
        loop {
            at = below(at);
            match ladder(at) {
                Some(state) if !survives(ctx, world, at, state) => {}
                _ => return Ok(()),
            }
            let how = destroy_flag::DROP_ITEMS | destroy_flag::EFFECTS;
            raw::blocks::destroy(ctx, world, at, item_stack::EMPTY, Uuid::NIL, how)?;
        }
    });
}

const fn below(at: BlockPos) -> BlockPos {
    BlockPos { y: at.y - 1, ..at }
}

impl SoulGuard {
    /// Whether a block is a ladder in a world where they hold each other.
    fn is_rope(&self, world: WorldHandle, state: u32) -> bool {
        let is_rope = |world: &World| world.blocks.rope.has(BlockState(state));
        self.worlds.with(key(world), is_rope) == Some(true)
    }

    /// Whether the block at a place is in a list of its world.
    fn lists(
        &self,
        ctx: &Ctx<'_>,
        world: WorldHandle,
        at: BlockPos,
        list: impl Fn(&Blocks) -> &BlockSet,
    ) -> bool {
        let is_in = |state| {
            let has = |world: &World| list(&world.blocks).has(state);
            self.worlds.with(key(world), has).unwrap_or(false)
        };
        let state = ctx.world(world).block(at);
        state.is_ok_and(|state| is_in(BlockState(state.0)))
    }

    /// Whether something may come to lie on the block at a place. An empty list names all blocks.
    fn may_lie(
        &self,
        ctx: &Ctx<'_>,
        world: WorldHandle,
        at: BlockPos,
        list: impl Fn(&Blocks) -> &BlockSet,
    ) -> bool {
        let names_all = self
            .worlds
            .with(key(world), |world| list(&world.blocks).is_empty());
        names_all.unwrap_or(true) || self.lists(ctx, world, at, list)
    }
}
