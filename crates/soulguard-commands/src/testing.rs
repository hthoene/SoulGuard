//! Senders and texts for the tests of the commands.

use std::sync::Arc;

use soulguard_core::view::{View, World, WorldKey};
use soulkit::testing::{English, Somebody, type_line};

use crate::{COMMANDS, Effect, SoulGuard};

/// The texts as players see them.
pub fn english() -> English {
    English::read(
        "soulguard",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang"),
    )
}

/// The worlds `world` and `world_nether`.
fn view() -> Arc<View> {
    let mut view = View::default();
    for (index, name) in (0..).zip(["world", "world_nether"]) {
        let key = WorldKey {
            index,
            generation: 1,
        };
        view.insert(World::closed(key, name));
    }
    Arc::new(view)
}

/// A player in `world` with all permissions.
pub fn anna() -> Somebody<SoulGuard> {
    Somebody::player(view())
}

pub fn console() -> Somebody<SoulGuard> {
    Somebody::console(view())
}

/// The answer to a line.
pub fn lines(line: &str, who: &Somebody<SoulGuard>) -> Vec<String> {
    type_line(COMMANDS, line, who, &english()).lines
}

/// What a line wants to happen.
pub fn effect(line: &str, who: &Somebody<SoulGuard>) -> Option<Effect> {
    type_line(COMMANDS, line, who, &english()).effect
}
