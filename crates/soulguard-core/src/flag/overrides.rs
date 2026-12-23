//! Flags that change what the region itself counts for.

use super::list::{About, Default, flags};
use super::{Entries, Kind, State};

flags! {
    after 0;
    /// Allow: the region protects nothing, its other flags still work.
    PASSTHROUGH = About::new("passthrough", Kind::State, Default::State(State::Deny));
    /// Regions with a common name share their things: pistons and water work across their border.
    NONPLAYER_PROTECTION_DOMAINS = About::new(
        "nonplayer-protection-domains", Kind::List(Entries::Names), Default::Nothing,
    );
}
