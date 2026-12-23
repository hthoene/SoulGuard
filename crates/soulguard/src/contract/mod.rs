//! What SoulGuard offers other plugins: answers to the server's question whether something may
//! be, placeholders, and events of its own. `docs/for-developers.md` describes it for them.

pub mod events;
pub mod placeholders;

use soulguard_core::decide::{Acting, Protection, Why};
use soulguard_core::rule::movement::{self, At, How};
use soulkit::pos::BlockPos;
use soulkit_protect_server::contract::{Answers, Contract, Yes};
use soulkit_protect_server::{Kept, Refusal};
use soulkit_server::sdk::WorldHandle;
use soulkit_server::sdk::services::ServicePriority;

use crate::bypass::Bypass;
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// Regions as the ones who answer other plugins.
#[derive(Clone, Debug)]
pub struct Answering(Bypass);

/// What is registered at the server as long as something is protected. Regions also permit, and
/// then nobody below is asked. So the highest priority is left to plugins that only refuse.
pub const fn contract(bypass: Bypass) -> Contract<Answering> {
    Contract::new(Answering(bypass), ServicePriority::High, Yes::Allowed)
}

impl Answers for Answering {
    type Plugin = SoulGuard;

    fn kept(&self) -> &Kept<SoulGuard> {
        self.0.known.kept()
    }

    fn ground<R>(&self, world: WorldHandle, ask: impl FnOnce(&Protection<'_>) -> R) -> Option<R> {
        self.0.ground(world, ask)
    }

    fn overrule(&self, player: u128, refusal: &Refusal<'_, Why>) -> bool {
        self.0.overrules(player, refusal)
    }

    /// Only the flag `entry` counts, because nobody says where the player comes from.
    fn may_enter(&self, player: u128, world: WorldHandle, block: BlockPos) -> bool {
        let Bypass { worlds, known } = &self.0;
        let may = worlds.with(key(world), |world| {
            let (to, acting) = (At { world, block }, Acting::player(player, known));
            movement::enter(None, &to, How::Step, &acting).is_ok()
                || !self.0.is_held_up(player, world)
        });
        may.unwrap_or(true)
    }
}
