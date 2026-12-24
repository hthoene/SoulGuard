//! Where players come back to life and where they appear on joining.

use std::sync::Arc;

use soulguard_core::decide::{Acting, Identity};
use soulguard_core::flag::{Entries, Flag, JOIN_LOCATION, RESPAWN_LOCATION, SPAWN, Value};
use soulguard_core::rule::movement::At;
use soulguard_core::types::Types;
use soulkit_server::sdk::abi::events::respawn_reason;
use soulkit_server::sdk::event::{PlayerRespawnLocation, PlayerSpawnLocation};
use soulkit_server::sdk::{Location, Result};
use soulkit_server::worlds;

use super::{Handlers, Topic};
use crate::identity::Known;
use crate::plugin::SoulGuard;
use crate::worlds::key;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<PlayerRespawnLocation>(Topic::Respawn, |plugin, ctx, event| {
        // Whoever comes from the End has not died.
        if event.reason() == respawn_reason::END_PORTAL {
            return;
        }
        let Ok(at) = ctx.entity(event.player()).location() else {
            return;
        };
        let acting = Acting::player(event.player().to_u128(), &plugin.known);
        if let Some(to) = lead(plugin, &at, &acting, &[SPAWN, RESPAWN_LOCATION]) {
            event.set_location(to);
        }
    })?;
    handlers.add::<PlayerSpawnLocation>(Topic::Appear, |plugin, _, event| {
        let arriving = Arriving {
            known: &plugin.known,
            name: event.name(),
        };
        let acting = Acting::player(event.player().to_u128(), &arriving);
        if let Some(to) = lead(plugin, &event.location(), &acting, &[JOIN_LOCATION]) {
            event.set_location(to);
        }
    })
}

/// Where the first of these flags leads that has a value at a place. A world that is gone sends
/// nobody anywhere.
fn lead(
    plugin: &SoulGuard,
    at: &Location,
    acting: &Acting<'_>,
    flags: &[Flag],
) -> Option<Location> {
    let view = plugin.worlds.view();
    let world = view.world(key(at.world))?;
    let block = worlds::block(at.pos);
    let here = At { world, block }.here();
    flags.iter().find_map(|&flag| {
        let (region, value) = here.source(flag, acting)?;
        let Value::Place(place) = value else {
            return None;
        };
        let whose = (world, &world.regions.get(region)?.id, flag);
        let passing = &plugin.movement.passing;
        passing.target(&plugin.worlds, &view, whose, place)
    })
}

/// Knows the name of a player who is not online yet.
struct Arriving<'a> {
    known: &'a Known,
    name: &'a str,
}

impl Identity for Arriving<'_> {
    fn is_named(&self, _: u128, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    fn is_in_group(&self, player: u128, group: &str) -> bool {
        self.known.is_in_group(player, group)
    }

    fn find_types(&self, of: Entries, names: &[Arc<str>]) -> Option<Arc<Types>> {
        self.known.find_types(of, names)
    }
}
