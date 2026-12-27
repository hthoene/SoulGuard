//! Who may join, and what operators may do.

use std::collections::BTreeMap;

use soulkit::config::{Switch, Table, Text};
use soulkit::settings;

/// The address somebody has to join with, by their name or UUID.
pub type HostKeys = BTreeMap<String, String>;

/// How they are read.
pub(super) const HOST_KEYS: Table<Text> = Table(Text, 1000);

settings! {
    /// Only here, not for single worlds.
    pub struct Security {
        /// Whether everybody who joins loses the rights of an operator. In the WASM build only with
        /// /wasm grant soulguard server.access.
        deop_everyone_on_join: bool = false => Switch; mark(power),
        /// Whether players cannot make anybody an operator with /op. The console still can. In the WASM
        /// build only with /wasm grant soulguard commands.watch.
        block_in_game_op_command: bool = false => Switch; mark(power),
    }
}
