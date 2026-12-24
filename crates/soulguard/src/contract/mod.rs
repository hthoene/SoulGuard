//! What SoulGuard offers other plugins: answers to the server's question whether something may
//! be, placeholders, and events of its own. `docs/for-developers.md` describes it for them.

pub mod events;
pub mod placeholders;

use soulguard_core::decide::{self, Acting, Protection, Why};
use soulguard_core::rule::entering;
use soulguard_core::rule::movement::{self, At, How};
use soulkit::pos::BlockPos;
use soulkit_protect_server::contract::{Answers, Area, Contract, Edit, Parts, Yes};
use soulkit_protect_server::movement::Place;
use soulkit_protect_server::{Kept, Refusal};
use soulkit_server::sdk::WorldHandle;
use soulkit_server::sdk::services::ServicePriority;

use crate::bypass::Bypass;
use crate::movement::Movement;
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// Regions as the ones who answer other plugins.
#[derive(Clone, Debug)]
pub struct Answering(Movement);

/// What is registered at the server as long as something is protected. Regions also permit, and
/// then nobody below is asked. So the highest priority is left to plugins that only refuse.
pub const fn contract(movement: Movement) -> Contract<Answering> {
    Contract::new(Answering(movement), ServicePriority::High, Yes::Allowed)
}

impl Answers for Answering {
    type Plugin = SoulGuard;

    fn kept(&self) -> &Kept<SoulGuard> {
        self.0.bypass.known.kept()
    }

    fn ground<R>(&self, world: WorldHandle, ask: impl FnOnce(&Protection<'_>) -> R) -> Option<R> {
        self.0.bypass.ground(world, ask)
    }

    fn overrule(&self, player: u128, refusal: &Refusal<'_, Why>) -> bool {
        self.0.bypass.overrules(player, refusal)
    }

    /// Stricter than for hands with the setting `edits-only-inside-regions` and the flag
    /// `worldedit`.
    fn edit(&self, edit: &Edit, parts: Option<Parts<'_>>) -> Area {
        let bypass = &self.0.bypass;
        let overrules = edit
            .player
            .map(|player| bypass.overrules_tools(player, edit.world));
        let passes = |why| overrules.as_ref().is_some_and(|overrules| overrules(why));
        let asked = bypass.ground(edit.world, |ground| {
            ground.area(&edit.case(), edit.within, &passes, parts)
        });
        match asked {
            None | Some(decide::Area::Nothing) => Area::Open,
            Some(decide::Area::Allowed) => Area::Allowed,
            Some(decide::Area::Refused(_)) => Area::Refused,
            Some(decide::Area::Mixed) => Area::Mixed,
        }
    }

    /// `exit` does not count, because nobody says where the player comes from.
    fn may_enter(&self, player: u128, world: WorldHandle, block: BlockPos) -> bool {
        let Bypass { worlds, known } = &self.0.bypass;
        let asked = worlds.with(key(world), |world| {
            let (to, acting) = (At { world, block }, Acting::player(player, known));
            let may = movement::enter(None, &to, How::Step, &acting).is_ok()
                || !self.0.bypass.is_held_up(player, world);
            (may, to.uses_any(&entering::ALL))
        });
        let Some((may, has_more)) = asked else {
            return true;
        };
        may && (!has_more || self.0.would_admit(player, Place { world, block }))
    }
}
