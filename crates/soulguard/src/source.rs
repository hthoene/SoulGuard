//! The names, tags and numbers of the server, for what blacklists and lists of flags name.

use soulguard_core::types::Source;
use soulkit_protect::BlockState;
use soulkit_protect::catalog::{self, Life};
use soulkit_server::sdk::{self, Key, raw, registry_entries, tag_entries};

/// The server this plugin runs on.
#[derive(Clone, Copy, Debug)]
pub struct Server;

impl catalog::Source for Server {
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

    /// Neither a blacklist nor a list of a flag asks for it.
    fn life(&self, _: &str) -> Life {
        Life::Nothing
    }
}

impl Source for Server {
    fn block(&self, name: &str) -> Option<BlockState> {
        let state = sdk::BlockState::parse(name).ok()?;
        Some(BlockState(state.0))
    }
}
