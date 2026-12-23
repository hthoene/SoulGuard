//! Regions as the ones who answer the handlers of the shared protection.

use std::time::Duration;

use soulguard_core::decide::{Protection, Why};
use soulguard_core::settings::Settings;
use soulguard_core::view::World;
use soulkit_protect::catalog::Machine;
use soulkit_protect::{Action, BlockState, Subject};
use soulkit_protect_server::{Kept, Protects, Refusal, Told};
use soulkit_server::sdk::abi::blocks::destroy_flag;
use soulkit_server::sdk::{
    self, Ctx, EntityMut, Location, Player, Uuid, Vec3, WorldHandle, abi, error, raw,
};

use crate::identity::Own;
use crate::messages;
use crate::plugin::SoulGuard;
use crate::worlds::key;

impl Protects for SoulGuard {
    type Why = Why;
    type Ground<'a> = Protection<'a>;
    type Own = Own;

    fn kept(&self) -> &Kept<Self> {
        self.known.kept()
    }

    #[inline]
    fn ground<R>(&self, world: WorldHandle, ask: impl FnOnce(&Protection<'_>) -> R) -> Option<R> {
        self.bypass.ground(world, ask)
    }

    fn overrule(&self, player: u128, refusal: &Refusal<'_, Why>) -> bool {
        self.bypass.overrules(player, refusal)
    }

    fn is_let(&self, ctx: &Ctx<'_>, refusal: &Refusal<'_, Why>) -> bool {
        self.events.is_let(ctx, &self.worlds.view(), refusal)
    }

    fn place_of(&self, being: &EntityMut<'_>) -> Option<Location> {
        let place = being.location().ok()?;
        let by_origin = |world: &World| world.settings.regions.use_entity_origin;
        if self.worlds.with(key(place.world), by_origin) != Some(true) {
            return Some(place);
        }
        // One whose origin nobody knows counts where it is.
        let origin = being.origin().ok().flatten();
        Some(origin.map_or(place, |pos| Location { pos, ..place }))
    }

    /// A hopper that may not move something breaks, or it would try again in every tick. One whose
    /// world has no regions yet stays.
    fn refused(&self, ctx: &Ctx<'_>, refusal: &Refusal<'_, Why>) {
        let Subject::Place(at) = refusal.case.subject else {
            return;
        };
        if refusal.case.action != Action::MoveItem || refusal.why == Why::Closed {
            return;
        }
        let breaks = |world: &World| world.settings.event_handling.break_hoppers_on_denied_move;
        if !self
            .worlds
            .with(key(refusal.world), breaks)
            .unwrap_or(false)
        {
            return;
        }
        let at = sdk::BlockPos {
            x: at.x,
            y: at.y,
            z: at.z,
        };
        let state = ctx.world(refusal.world).block(at);
        let machine = state.map(|state| self.kept().catalog().machine(BlockState(state.0)));
        if !matches!(machine, Ok(Some((Machine::Hopper, _)))) {
            return;
        }
        let tool = abi::item_stack::EMPTY;
        let how = destroy_flag::DROP_ITEMS | destroy_flag::EFFECTS;
        if let Err(error) = raw::blocks::destroy(ctx, refusal.world, at, tool, Uuid::NIL, how) {
            error!("a hopper does not break: {error}");
        }
    }

    fn tells(&self, refusal: &Refusal<'_, Why>, last: Option<Told<Why>>) -> bool {
        let settings = |settings: &Settings| {
            let after = settings.refusals.repeat_after_ms;
            last.is_none_or(|last| last.ago >= Duration::from_millis(after.into()))
        };
        self.worlds
            .with(key(refusal.world), |world| settings(&world.settings))
            .unwrap_or(false)
    }

    fn tell(&self, ctx: &Ctx<'_>, player: u128, refusal: &Refusal<'_, Why>) {
        // For longer than a question, because the server is asked meanwhile.
        let view = self.worlds.view();
        let Some(world) = view.world(key(refusal.world)) else {
            return;
        };
        let uuid = Uuid::from_u128(player);
        let to = Player::new(uuid);
        let told = messages::Told {
            texts: self.kit.texts(),
            known: &self.known,
            ctx,
            player,
            world: &world.name,
        };
        if let Some(message) = messages::refused(self, &told, world, refusal) {
            told.show(world.settings.refusals.show, &message);
        }
        if world.settings.use_particle_effects
            && let Some(at) = refusal.places.first()
        {
            let vec = |[x, y, z]: [f64; 3]| Vec3 { x, y, z };
            let at = vec([at.x, at.y, at.z].map(|block| f64::from(block) + 0.5));
            let spread = vec([0.4; 3]);
            let _ = to.particles("minecraft:smoke", at, spread, 0.0, 12);
        }
    }
}
