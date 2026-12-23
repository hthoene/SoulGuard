//! The region wand: a right click on a block tells which regions are there.

use soulguard_commands::ask_block;
use soulkit::command::Sender;
use soulkit::pos::BlockPos;
use soulkit_server::sdk::abi::events::interact;
use soulkit_server::sdk::abi::hand;
use soulkit_server::sdk::event::{Event as _, InteractEvent, PlayerInteract};
use soulkit_server::sdk::{
    Concurrent, Ctx, Key, Load, PermissionDefault, Player, Priority, Result,
};

use crate::plugin::SoulGuard;
use crate::worlds::key;

const NODE: &str = "soulguard.region.wand";
const MAIN_HAND: &str = "weapon.mainhand";

/// Belongs into `load`. It comes before the protection, which the click never reaches.
pub fn register(load: &mut Load<SoulGuard, Concurrent>) -> Result<()> {
    load.permission(NODE, PermissionDefault::Op)?;
    let on = load.on::<PlayerInteract>();
    let on = on.priority(Priority::LOWEST).ignore_cancelled();
    on.handle(click)?;
    Ok(())
}

fn click(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut InteractEvent<'_>) -> Result<()> {
    if event.action() != interact::USE_ON_BLOCK {
        return Ok(());
    }
    let view = plugin.worlds.view();
    let Some(world) = view.world(key(event.world())) else {
        return Ok(());
    };
    let player = event.player();
    let is_wand = |kind: Result<Key>| {
        let wand = Key::of(&world.settings.regions.wand);
        kind.is_ok_and(|kind| wand.is_ok_and(|wand| wand == kind))
    };
    let is_first = event.hand() == hand::MAIN;
    // The other hand clicks as well, but the wand alone counts.
    let kind = if is_first {
        event.item().kind()
    } else {
        ctx.entity(player).slot(MAIN_HAND)?.kind()
    };
    let to = Player::new(player);
    if !is_wand(kind) || !to.has_permission(NODE)? {
        return Ok(());
    }
    event.cancel();
    if is_first {
        let at = event.pos();
        let at = BlockPos::new(at.x, at.y, at.z);
        let may = |node: &str| to.has_permission(node).unwrap_or(false);
        let player = player.to_u128();
        let lines = ask_block(world, &plugin.known, player, at, may);
        plugin.kit.send(Sender::Player(player), lines);
    }
    Ok(())
}
