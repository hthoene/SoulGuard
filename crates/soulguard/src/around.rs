//! The server as the commands see it: worlds, players, and what other plugins know of them.

use soulguard_commands::seen::{Edit, Location, NoPlayer};
use soulguard_commands::{Server, as_selection};
use soulguard_core::decide::Identity;
use soulguard_core::region::Shape;
use soulguard_core::view::WorldKey;
use soulkit::message::{Message, Tone};
use soulkit::pos::BlockBox;
use soulkit::selection::Request;
use soulkit_server::sdk::services::{self, Contract, Groups};
use soulkit_server::sdk::{Ctx, Owner, Player, Result, Uuid, World, WorldHandle, raw, scheduler};
use soulkit_server::{Reply, worlds as server_worlds};

use crate::bypass::Bypass;
use crate::identity::Known;
use crate::names;
use crate::worlds::{Worlds, handle, key};

/// The plugin that keeps selections.
const EDITOR: &str = "souledit";
/// The event that asks it to set one. It marks the event as cancelled when that is done.
pub const SELECT: &str = "souledit:select";

/// Everything commands ask for besides the regions themselves.
#[derive(Clone, Debug)]
pub struct Around {
    pub worlds: Worlds,
    /// Who the players are.
    pub known: Known,
    pub bypass: Bypass,
}

impl Identity for Around {
    fn is_named(&self, player: u128, name: &str) -> bool {
        self.known.is_named(player, name)
    }

    fn is_in_group(&self, player: u128, group: &str) -> bool {
        self.known.is_in_group(player, group)
    }
}

/// What the plugin for selections says about a player.
fn asked(what: &str, player: u128) -> Option<String> {
    let answer = services::placeholder(EDITOR, what, Some(Uuid::from_u128(player)));
    answer.ok().flatten()
}

impl Server for Around {
    fn world(&self, id: &str) -> Option<WorldKey> {
        server_worlds::find(id).map(|world| key(world.0))
    }

    fn change(&self, world: WorldKey, edit: Edit<'_>) -> std::result::Result<(), Message> {
        self.worlds.change(world, edit)
    }

    fn selection(&self, player: u128) -> Option<String> {
        asked("selection", player)
    }

    fn chosen_world(&self, player: u128) -> Option<String> {
        asked("world", player).filter(|id| !id.is_empty())
    }

    fn location(&self, player: u128) -> Option<Location> {
        let at = Player::new(Uuid::from_u128(player)).position().ok()?;
        Some(Location {
            world: key(at.world),
            at: [at.pos.x, at.pos.y, at.pos.z],
            yaw: at.yaw,
            pitch: at.pitch,
        })
    }

    fn find_player(&self, name: &str) -> std::result::Result<u128, NoPlayer> {
        names::find(name)
    }

    fn player_name(&self, player: u128) -> Option<String> {
        names::known(player)
    }

    fn look_up_name(&self, player: u128) -> Option<String> {
        names::look_up(player)
    }

    fn bypass(&self, player: u128) -> bool {
        self.bypass.is_on(player)
    }

    fn set_bypass(&self, player: u128, is_on: bool) {
        self.bypass.set(player, is_on);
    }

    fn groups(&self) -> Option<Vec<String>> {
        let providers = services::providers(Contract::Groups).ok()?;
        (!providers.is_empty()).then(|| Groups::all().unwrap_or_default())
    }
}

/// Answers, with a word about it if the game itself protects the spawn in this area. The world has
/// to be asked where its spawn is, so the answer can come a tick later.
pub fn tell_of_spawn(
    world: WorldKey,
    area: BlockBox,
    mut lines: Vec<Message>,
    reply: Reply,
) -> Result<()> {
    let world = handle(world);
    let radius = raw::server::spawn_protection().unwrap_or(0);
    let is_spawn_world =
        raw::server::respawn_world().is_ok_and(|spawn| World(spawn) == World(world));
    let Ok(radius @ 1..) = u32::try_from(radius) else {
        reply.send(lines);
        return Ok(());
    };
    if !is_spawn_world {
        reply.send(lines);
        return Ok(());
    }
    scheduler::run_on(Owner::World(world), 0, move |ctx| {
        if is_at_spawn(ctx, world, &area.grown(radius)) {
            lines.push(Message::new("region.area.spawn").tone(Tone::Quiet));
        }
        reply.send(lines);
        Ok(())
    })?;
    Ok(())
}

/// Whether the column of the spawn goes through this area.
fn is_at_spawn(ctx: &Ctx<'_>, world: WorldHandle, area: &BlockBox) -> bool {
    let Ok(spawn) = ctx.world(world).spawn_point() else {
        return false;
    };
    let at = server_worlds::block(spawn.pos);
    (area.min().x..=area.max().x).contains(&at.x) && (area.min().z..=area.max().z).contains(&at.z)
}

/// Said if nothing keeps selections.
pub fn cannot_select() -> Message {
    Message::new("region.select.missing").tone(Tone::Error)
}

/// Lets the plugin for selections select a region for a player. Answers whether it did.
pub fn select(ctx: &Ctx<'_>, event: u32, player: u128, world: WorldKey, shape: &Shape) -> bool {
    let Some(name) = server_worlds::name(World(handle(world))) else {
        return false;
    };
    let selection = as_selection(shape, &name.id);
    let request = Request { player, selection }.to_string();
    ctx.fire(event, request.as_bytes()).unwrap_or(false)
}
