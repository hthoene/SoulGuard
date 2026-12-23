//! The placeholders `%soulguard_…%`. They answer from any thread, from what is known already.

use soulguard_core::outside::{Asked, Placeholder};
use soulguard_core::rule::movement::At;
use soulkit_server::sdk::services::{self, ServicePriority};
use soulkit_server::sdk::{Player, Result, Uuid};
use soulkit_server::worlds;

use crate::bypass::Bypass;
use crate::names;
use crate::worlds::key;

/// Belongs into `load`.
pub fn register(bypass: Bypass) -> Result<()> {
    let answer = move |player: Option<Uuid>, name: &str| {
        let placeholder = Placeholder::find(name)?;
        // Nobody else would answer for us, so nothing is an answer too.
        Some(read(&bypass, player, placeholder).unwrap_or_default())
    };
    services::register_placeholders("soulguard", ServicePriority::Normal, answer)
}

/// `None` for somebody who is nowhere.
fn read(bypass: &Bypass, player: Option<Uuid>, placeholder: Placeholder) -> Option<String> {
    let uuid = player?;
    let player = uuid.to_u128();
    let Bypass { worlds, known } = bypass;
    let place = Player::new(uuid).position().ok()?;
    // Before the state, so that a change meanwhile makes what is counted count as old.
    let change = worlds.changes();
    let view = worlds.view();
    let world = view.world(key(place.world))?;
    let block = worlds::block(place.pos);
    let asked = Asked {
        at: At { world, block },
        player,
        identity: known,
        name_of: &names::known,
        passes: &|| !bypass.is_held_up(player, world),
        count: &|| {
            known.owned(player, (change, world.key), || {
                Asked::count(world, player, known)
            })
        },
    };
    Some(placeholder.read(&asked))
}
