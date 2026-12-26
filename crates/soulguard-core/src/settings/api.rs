//! What other plugins may do with the functions of SoulGuard.

use soulkit::api_settings;

api_settings! {
    /// Only here, not for single worlds. What other plugins may do through the functions SoulGuard
    /// offers them. There are no orders so far, so max-open-orders limits nothing yet.
    pub struct Api {
        /// Whether plugins in the sandbox (WASM) may give regions the flags that run commands, such as
        /// console-command-on-entry. Allowed to change regions, they could type anything on the console
        /// that way.
        commands_from_sandbox: bool = false => soulkit::config::Switch; mark(locked),
    }
}
