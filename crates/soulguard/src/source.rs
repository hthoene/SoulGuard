//! The names, tags and numbers of the server, for what a blacklist names.

use soulkit_protect::catalog::{self, Life};
use soulkit_server::sdk::{Key, raw, registry_entries, tag_entries};

/// The server this plugin runs on.
#[derive(Clone, Copy, Debug)]
pub struct Source;

impl catalog::Source for Source {
    fn states(&self) -> impl Iterator<Item = String> {
        (0..).map_while(|state| raw::blocks::state_text(state).ok())
    }

    fn names(&self, registry: &str) -> Vec<String> {
        registry_entries(registry).unwrap_or_default()
    }

    fn tag(&self, registry: &str, tag: &str) -> Option<Vec<String>> {
        tag_entries(registry, tag).ok()
    }

    fn key(&self, name: &str) -> Option<u32> {
        Key::of(name).ok().map(Key::raw)
    }

    /// A blacklist does not name beings.
    fn life(&self, _: &str) -> Life {
        Life::Nothing
    }
}
