//! Permissions of players, and whether operators have all of ours by themselves.

use soulguard_commands::COMMANDS;
use soulguard_core::settings::Settings;
use soulkit::command::spec::all;
use soulkit_server::sdk::abi::commands::permission_default;
use soulkit_server::sdk::{Concurrent, Load, PermissionDefault, Player, Result, Uuid, raw};

use crate::plugin::SoulGuard;

/// With `op-permissions = false` the commands are not for operators any more. Belongs into `load`,
/// after the commands have named their permissions themselves.
pub fn register(load: &mut Load<SoulGuard, Concurrent>, settings: &Settings) -> Result<()> {
    if settings.op_permissions {
        return Ok(());
    }
    for command in all(COMMANDS) {
        load.permission(command.permission, PermissionDefault::False)?;
    }
    Ok(())
}

/// Operators have every permission the server does not know, such as that for a single region.
/// With `op-permissions = false` it gets to know each of them right before it is asked for.
pub fn know(settings: &Settings, node: &str) {
    if !settings.op_permissions {
        // Fails only in a sandbox that has named thousands of them already.
        let _ = raw::commands::register_permission(node, permission_default::FALSE);
    }
}

/// Whether a player has a permission.
pub fn may(settings: &Settings, player: u128, node: &str) -> bool {
    know(settings, node);
    let player = Player::new(Uuid::from_u128(player));
    player.has_permission(node).unwrap_or(false)
}
