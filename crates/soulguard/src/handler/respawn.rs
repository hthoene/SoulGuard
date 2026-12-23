//! Where players come back to life.

use soulguard_core::flag::{SPAWN, Value};
use soulkit_server::sdk::abi::events::respawn_reason;
use soulkit_server::sdk::event::PlayerRespawnLocation;
use soulkit_server::sdk::{Location, Result, Vec3};

use super::{Handlers, Topic};
use crate::worlds::handle;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<PlayerRespawnLocation>(Topic::Respawn, |plugin, ctx, event| {
        // Whoever comes from the End has not died.
        if event.reason() == respawn_reason::END_PORTAL {
            return;
        }
        let Ok(at) = ctx.entity(event.player()).location() else {
            return;
        };
        let spawn = plugin.at_player(&at, event.player().to_u128(), |at, acting| {
            match at.here().value(SPAWN, acting) {
                Some(Value::Place(place)) => Some(place.clone()),
                _ => None,
            }
        });
        let Some(place) = spawn.flatten() else {
            return;
        };
        // A world that is gone sends nobody anywhere.
        let world = plugin
            .worlds
            .look(|view| Some(view.find(&place.world)?.key));
        if let Some(world) = world {
            let [x, y, z] = place.at;
            event.set_location(Location {
                world: handle(world),
                pos: Vec3 { x, y, z },
                yaw: place.yaw,
                pitch: place.pitch,
            });
        }
    })
}
