//! Healing and getting hungry by itself.

use soulguard_core::flag::{NATURAL_HEALTH_REGEN, NATURAL_HUNGER_DRAIN};
use soulkit_server::sdk::Result;
use soulkit_server::sdk::abi::events::regain_reason;
use soulkit_server::sdk::event::{EntityExhaustion, EntityRegainHealth, Event as _};

use super::{Handlers, Topic};

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<EntityRegainHealth>(Topic::Regenerate, |plugin, ctx, event| {
        let is_natural = matches!(
            event.reason(),
            regain_reason::REGEN | regain_reason::SATIATED
        );
        let player = event.entity().to_u128();
        if is_natural
            && plugin.known.kept().players.is_online(player)
            && let Ok(at) = ctx.entity(event.entity()).location()
            && plugin.refuses(&at, player, NATURAL_HEALTH_REGEN)
        {
            event.cancel();
        }
    })?;
    handlers.add::<EntityExhaustion>(Topic::Hunger, |plugin, ctx, event| {
        if let Ok(at) = ctx.entity(event.player()).location()
            && plugin.refuses(&at, event.player().to_u128(), NATURAL_HUNGER_DRAIN)
        {
            event.cancel();
        }
    })
}
