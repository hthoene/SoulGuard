//! Farmland and eggs nobody tramples in a whole world. What regions say about it is asked with the
//! other steps on blocks.

use soulguard_core::settings::{Settings, Trampling};
use soulkit_protect::{Action, BlockState};
use soulkit_server::sdk::abi::events::interact;
use soulkit_server::sdk::event::action::EntityInteract;
use soulkit_server::sdk::event::{Event as _, PlayerInteract};
use soulkit_server::sdk::{Result, WorldHandle, raw};

use super::{Handlers, Topic};
use crate::plugin::SoulGuard;
use crate::worlds::key;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<PlayerInteract>(Topic::PlayerTramples, |plugin, _, event| {
        if event.action() == interact::PHYSICAL
            && is_spared(plugin, event.world(), event.state(), |settings| {
                settings.disable_player_trampling
            })
        {
            event.cancel();
        }
    })?;
    handlers.add::<EntityInteract>(Topic::CreatureTramples, |plugin, ctx, event| {
        if let Ok(at) = ctx.entity(event.entity()).location()
            && let Ok(state) = ctx.world(at.world).block(event.pos())
            && is_spared(plugin, at.world, state.0, |settings| {
                settings.disable_creature_trampling
            })
        {
            event.cancel();
        }
    })
}

fn is_spared(
    plugin: &SoulGuard,
    world: WorldHandle,
    state: u32,
    is_set: fn(&Trampling) -> bool,
) -> bool {
    let steps = plugin.known.kept().catalog().stepped(BlockState(state));
    if steps != Some(Action::Trample) {
        return false;
    }
    let name = raw::blocks::state_text(state).unwrap_or_default();
    let name = name.split('[').next().unwrap_or_default();
    let is_spared = |settings: &Settings| match name {
        "minecraft:farmland" => is_set(&settings.crops),
        "minecraft:turtle_egg" => is_set(&settings.turtle_egg),
        "minecraft:sniffer_egg" => is_set(&settings.sniffer_egg),
        _ => false,
    };
    plugin
        .worlds
        .with(key(world), |world| is_spared(&world.settings))
        == Some(true)
}
