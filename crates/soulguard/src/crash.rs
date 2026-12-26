//! What stays refused while the WASM build starts again after a crash. The sandbox knows only
//! kinds of events, so `cancel-on-crash` in `package/wasm-plugin.toml` names them; it cancels each
//! of these events that a handler which is awake would have been asked about. The list follows from
//! all handlers, and the test here fails when it lacks one.

use soulguard_core::blacklist::On;
use soulkit_protect_server::handlers::Listed;
use soulkit_protect_server::{Handlers, handler as shared};
use soulkit_server::sdk::event::{EventKind, GameplayAction};

use crate::handler::{self, Topic};
use crate::needs::Need;
use crate::permits;
use crate::plugin::SoulGuard;

const MANIFEST: &str = include_str!("../../../package/wasm-plugin.toml");

/// Events that would do harm if all of them were refused.
const HARMFUL: [&str; 2] = [
    // Sand and gravel that land would be gone, everywhere.
    "ENTITY_CHANGE_BLOCK",
    // Also what falls to the ground, such as everything a dead player had.
    "ENTITY_SPAWN",
];

/// Whether what a handler is for stays refused.
const fn stays_refused(need: Need) -> bool {
    match need {
        Need::Shared(_) => true,
        // Nobody could take a step any more.
        Need::Movement(_) => false,
        Need::Own(topic) => match topic {
            // Somebody else could join with the name of an operator.
            Topic::Login
            | Topic::PlayerTramples
            | Topic::CreatureTramples
            | Topic::Strike
            | Topic::StrikeFire
            | Topic::StruckBeing
            | Topic::StruckCreeper
            | Topic::Hang
            | Topic::LavaSpread
            | Topic::SnowFall
            | Topic::Safety
            | Topic::Lightning
            | Topic::Transform
            | Topic::Slimes
            | Topic::DropListed
            | Topic::PickUpListed
            | Topic::Throw
            | Topic::OpenBench
            | Topic::PlaceBench
            | Topic::CraftInHand => true,
            // What is worn already cannot be refused.
            Topic::Blacklist(on) => !matches!(on, On::Equip),
            // Admins need commands to repair things, and nothing else here protects something.
            // Refusing what makes blocks hold or stops lag would stop the whole game.
            Topic::Rope
            | Topic::Frameless
            | Topic::Halt
            | Topic::Chat
            | Topic::ChatLine
            | Topic::Command
            | Topic::Operator
            | Topic::Respawn
            | Topic::Glide
            | Topic::Hide
            | Topic::Regenerate
            | Topic::Hunger
            | Topic::Experience
            | Topic::Deop
            | Topic::Potion
            | Topic::Conduit
            | Topic::Wear
            | Topic::Breathe
            | Topic::Weather
            | Topic::Joining
            // Whoever dies then drops what they have; refused, they would not die at all.
            | Topic::Dying
            | Topic::Deaths
            | Topic::Board
            // Nobody would come home from the End.
            | Topic::ExitPortal
            | Topic::Appear
            // Totems would save nobody. Clicks and hits are refused for others.
            | Topic::UseDisabled => false,
        },
    }
}

/// `BlockBreak` is `BLOCK_BREAK` for the sandbox, which does not tell actions apart.
fn name<T>(handler: &Listed<T>) -> String {
    if handler.kind == GameplayAction::KIND {
        return "GAMEPLAY_ACTION".into();
    }
    let mut name = String::new();
    for letter in handler.event.chars() {
        if letter.is_uppercase() && !name.is_empty() {
            name.push('_');
        }
        name.push(letter.to_ascii_uppercase());
    }
    name
}

#[test]
fn the_manifest_names_every_event_that_stays_refused() {
    let mut handlers = Vec::new();
    let mut listing = Handlers::<SoulGuard, Need>::listing(&mut handlers);
    shared::add_all(&mut listing).unwrap();
    handler::add_all(&mut listing).unwrap();
    let mut permits = Vec::new();
    permits::add_all(Handlers::listing(&mut permits)).unwrap();
    let refused = handlers
        .iter()
        .filter(|handler| stays_refused(handler.topic));
    let mut names: Vec<String> = refused
        .map(name)
        .chain(permits.iter().map(name))
        .filter(|name| !HARMFUL.contains(&name.as_str()))
        .collect();
    names.sort();
    names.dedup();
    let names = names.join("\",\n    \"");
    let wanted = format!("\ncancel-on-crash = [\n    \"{names}\",\n]\n");
    assert!(
        MANIFEST.contains(&wanted),
        "package/wasm-plugin.toml needs this:\n{wanted}"
    );
}
