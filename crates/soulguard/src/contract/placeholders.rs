//! The placeholders `%soulguard_…%`. They answer from any thread, from what is known already.

use soulguard_core::outside::{Asked, Placeholder, players_in};
use soulguard_core::rule::movement::At;
use soulkit_server::sdk::services::{self, ServicePriority};
use soulkit_server::sdk::{Player, Result, Uuid, World};
use soulkit_server::worlds;

use crate::bypass::Bypass;
use crate::names;
use crate::worlds::key;

const NAMESPACE: &str = "soulguard";

/// Belongs into `load`.
pub fn register(bypass: Bypass) -> Result<()> {
    let answer = move |player: Option<Uuid>, name: &str| answer(&bypass, player, name);
    services::register_placeholders(NAMESPACE, ServicePriority::Normal, answer)
}

/// `text`, a single placeholder, for one of our own settings. Ours are answered at once: the WASM
/// layer does not call a plugin that is just running.
pub fn ask(bypass: &Bypass, player: Uuid, text: &str) -> Option<String> {
    let name = text
        .strip_prefix('%')
        .and_then(|text| text.strip_suffix('%'));
    let ours = name.and_then(|name| name.strip_prefix(NAMESPACE)?.strip_prefix('_'));
    match ours {
        Some(name) => answer(bypass, Some(player), name),
        None => services::resolve_placeholders(Some(player), text).ok(),
    }
}

/// `name` is without `soulguard_`. `None`: there is no such placeholder.
fn answer(bypass: &Bypass, player: Option<Uuid>, name: &str) -> Option<String> {
    let places = || {
        let all = Player::positions().unwrap_or_default().into_iter();
        all.map(|at| (key(at.world), worlds::block(at.pos)))
    };
    if let Some(count) = players_in(name, &bypass.worlds.view(), places) {
        return Some(count.to_string());
    }
    let placeholder = Placeholder::find(name)?;
    // Nobody else would answer for us, so nothing is an answer too.
    Some(read(bypass, player, placeholder).unwrap_or_default())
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
        world_id: &|| worlds::name(World(place.world)).map(|name| name.id),
        passes: &|| !bypass.is_held_up(player, world),
        count: &|| {
            known.owned(player, (change, world.key), || {
                Asked::count(world, player, known)
            })
        },
    };
    Some(placeholder.read(&asked))
}
