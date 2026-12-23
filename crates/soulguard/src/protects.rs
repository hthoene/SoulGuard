//! Regions as the ones who answer the handlers of the shared protection.

use std::time::Duration;

use soulguard_core::decide::{Protection, Why};
use soulguard_core::settings::{Settings, Show};
use soulguard_core::view::World;
use soulkit_protect::Action;
use soulkit_protect_server::{Kept, Protects, Refusal, Told};
use soulkit_server::sdk::{Ctx, Player, Uuid, Vec3, WorldHandle};

use crate::identity::Own;
use crate::messages;
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// Whoever has it lights fires although `ignition.block-lighter` is set.
const LIGHTER: &str = "soulguard.override.lighter";

impl Protects for SoulGuard {
    type Why = Why;
    type Ground<'a> = Protection<'a>;
    type Own = Own;

    fn kept(&self) -> &Kept<Self> {
        self.known.kept()
    }

    #[inline]
    fn ground<R>(&self, world: WorldHandle, ask: impl FnOnce(&Protection<'_>) -> R) -> Option<R> {
        self.worlds.with(key(world), |world| {
            ask(&Protection::new(world, &self.known))
        })
    }

    fn overrule(&self, player: u128, refusal: &Refusal<'_, Why>) -> bool {
        let player = Player::new(Uuid::from_u128(player));
        // What a setting forbids holds for admins as well.
        if refusal.why == Why::Setting {
            return refusal.case.action == Action::Light
                && player.has_permission(LIGHTER).unwrap_or(false);
        }
        let node = |world: &World| format!("soulguard.region.bypass.{}", world.name);
        let Some(node) = self.worlds.with(key(refusal.world), node) else {
            return false;
        };
        player.has_permission(&node).unwrap_or(false)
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
        let show = world.settings.refusals.show;
        if show != Show::Nowhere
            && let Some(message) = messages::refused(self, ctx, world, player, refusal)
        {
            let text = self.kit.texts().text(&message, Some(uuid));
            // Whoever leaves in this moment reads nothing.
            let _ = match show {
                Show::ActionBar => to.action_bar(text),
                Show::Chat | Show::Nowhere => to.send(text),
            };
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
