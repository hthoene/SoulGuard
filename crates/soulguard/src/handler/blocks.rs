//! Settings that name blocks: which do not fall, and what lava and snow come to lie on.

use soulguard_core::settings::{BlockSet, Blocks};
use soulkit_protect::catalog::Kind;
use soulkit_protect::{Action, BlockState};
use soulkit_protect_server::{Protects as _, Wake};
use soulkit_server::sdk::event::{BlockFluidFlow, BlockForm, EntityChangeBlock, Event as _};
use soulkit_server::sdk::{BlockPos, Concurrent, Ctx, Load, Result, WorldHandle};

use super::{Topic, add};
use crate::plugin::SoulGuard;
use crate::worlds::key;

pub(super) fn register(
    load: &mut Load<SoulGuard, Concurrent>,
    wake: &mut Wake<Topic>,
) -> Result<()> {
    // A block that begins to fall leaves air or a fluid behind.
    add::<EntityChangeBlock>(load, wake, Topic::Hang, |plugin, ctx, event| {
        let catalog = plugin.kept().catalog();
        let begins = catalog.kind(event.kind()) == Kind::FallingBlock
            && catalog.is_passable(BlockState(event.state()));
        if begins && plugin.lists(ctx, event.world(), event.pos(), |blocks| &blocks.hang) {
            event.cancel();
        }
    })?;
    add::<BlockFluidFlow>(load, wake, Topic::LavaSpread, |plugin, ctx, event| {
        let new = BlockState(event.new_state());
        let is_lava = plugin.kept().catalog().flows(new) == Some(Action::FlowLava);
        let below = below(event.pos());
        if is_lava && !plugin.may_lie(ctx, event.world(), below, |blocks| &blocks.below_lava) {
            event.cancel();
        }
    })?;
    add::<BlockForm>(load, wake, Topic::SnowFall, |plugin, ctx, event| {
        let new = BlockState(event.new_state());
        let is_snow = plugin.kept().catalog().appears(new) == Some(Action::SettleSnow);
        let below = below(event.pos());
        if is_snow && !plugin.may_lie(ctx, event.world(), below, |blocks| &blocks.below_snow) {
            event.cancel();
        }
    })
}

const fn below(at: BlockPos) -> BlockPos {
    BlockPos { y: at.y - 1, ..at }
}

impl SoulGuard {
    /// Whether the block at a place is in a list of its world.
    fn lists(
        &self,
        ctx: &Ctx<'_>,
        world: WorldHandle,
        at: BlockPos,
        list: impl Fn(&Blocks) -> &BlockSet,
    ) -> bool {
        let is_in = |state| {
            let has = |world: &soulguard_core::view::World| list(&world.blocks).has(state);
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
