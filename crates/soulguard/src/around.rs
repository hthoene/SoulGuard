//! The server as the commands see it: worlds, players, and what other plugins know of them.

use std::path::PathBuf;
use std::sync::Arc;

use soulguard_api::NewFlags;
use soulguard_commands::Server;
use soulguard_commands::seen::{Edit, Location, NoPlayer, Renewed, Whereabouts};
use soulguard_core::decide::Identity;
use soulguard_core::flag::Entries;
use soulguard_core::region::Shape;
use soulguard_core::say;
use soulguard_core::types::Types;
use soulguard_core::view::WorldKey;
use soulkit::command::Sender;
use soulkit::files::{self, Problem};
use soulkit::message::{Message, Tone};
use soulkit::pos::BlockBox;
use soulkit::report::{AboutServer, Troubles};
use soulkit::selection::Request;
use soulkit_server::api::Extensions;
use soulkit_server::sdk::abi::game_mode;
use soulkit_server::sdk::services::{self, Contract, Groups};
use soulkit_server::sdk::{
    self, Ctx, Owner, Player, Result, Uuid, Vec3, World, WorldHandle, raw, scheduler,
};
use soulkit_server::target::plugins_folder;
use soulkit_server::{Reply, grants, trouble, who, worlds as server_worlds};

use crate::bypass::Bypass;
use crate::identity::Known;
use crate::worlds::{Worlds, handle, key};
use crate::{messages, names, nodes};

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
    /// The plugins that add flags.
    pub flags: Extensions<NewFlags>,
    /// Who types the command.
    pub sender: Sender,
}

impl Identity for Around {
    fn is_named(&self, player: u128, name: &str) -> bool {
        self.known.is_named(player, name)
    }

    fn is_in_group(&self, player: u128, group: &str) -> bool {
        self.known.is_in_group(player, group)
    }

    fn find_types(&self, of: Entries, names: &[Arc<str>]) -> Option<Arc<Types>> {
        self.known.find_types(of, names)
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
        self.worlds.change(self.sender, world, edit)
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

    fn is_spectator(&self, player: u128) -> bool {
        let about = Player::new(Uuid::from_u128(player)).info();
        about.is_ok_and(|about| about.game_mode == game_mode::SPECTATOR)
    }

    fn heights(&self, world: WorldKey) -> Option<[i32; 2]> {
        let mut heights = None;
        let read = World(handle(world)).info(|about| {
            let height = i32::try_from(about.height).unwrap_or(i32::MAX);
            heights = Some([about.min_y, about.min_y.saturating_add(height - 1)]);
        });
        read.ok().and(heights)
    }

    fn back_up(&self, world: WorldKey) -> std::result::Result<(), Message> {
        self.worlds.back_up(world)
    }

    fn folder(&self) -> PathBuf {
        self.worlds.folder().to_owned()
    }

    fn plugins(&self) -> Option<PathBuf> {
        plugins_folder(&self.folder())
    }

    fn may_read(&self, folder: &str) -> bool {
        grants::has(&format!("files.read.{folder}"))
    }

    fn renew_settings(&self) -> Renewed {
        let renewed = self.worlds.renew_settings();
        if renewed.problems.is_empty() {
            // The operator may let other plugins in now.
            self.flags.look_soon();
        }
        renewed
    }

    fn renew_regions(&self) -> Vec<Message> {
        self.worlds.renew_regions()
    }

    fn stop_fire(&self, world: WorldKey, is_stopped: bool) -> bool {
        self.worlds.stop_fire(world, is_stopped)
    }

    fn halt(&self, is_halted: bool) {
        self.worlds.halt(is_halted);
    }

    fn announce(&self, line: Message) {
        let players = self.known.kept().players.all().into_iter();
        for to in players.map(Sender::Player).chain([Sender::Console]) {
            self.worlds.send(to, vec![line.clone()]);
        }
    }

    fn announce_to(&self, node: &str, line: Message) {
        let players = self.known.kept().players.all().into_iter();
        let players = players.filter(|&player| self.bypass.may(player, node));
        for to in players.map(Sender::Player).chain([Sender::Console]) {
            self.worlds.send(to, vec![line.clone()]);
        }
    }

    fn whereabouts(&self) -> Vec<Whereabouts> {
        let places = Player::positions().unwrap_or_default().into_iter();
        let places = places.map(|at| Whereabouts {
            player: at.player.to_u128(),
            world: key(at.world),
            at: [at.pos.x, at.pos.y, at.pos.z],
        });
        places.collect()
    }

    fn flush(&self, players: &[u128]) {
        for &player in players {
            if let Some(online) = self.known.kept().players.get(player) {
                online.own.forget();
                online.forget_told();
            }
            self.worlds.look_at(player);
        }
    }

    fn about(&self) -> AboutServer {
        who::about_server()
    }

    fn troubles(&self) -> Troubles {
        trouble::last()
    }

    fn write(&self, file: &str, text: &str) -> std::result::Result<(), Message> {
        let written = files::write(&self.worlds.folder().join(file), text.as_bytes());
        written.map_err(|error| Problem::failed(file, &error).message())
    }

    fn write_report(&self, lines: &[Message]) -> std::result::Result<String, Message> {
        self.worlds.write_report(lines)
    }

    fn warn(&self, what: Message) {
        self.worlds.warn(what);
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

    fn know(&self, node: &str) {
        nodes::know(&self.worlds.settings(), node);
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
pub fn select(who: (Option<&Ctx<'_>>, Sender), event: u32, world: WorldKey, shape: &Shape) -> bool {
    let (Some(ctx), Sender::Player(player)) = who else {
        return false;
    };
    let Some(name) = server_worlds::name(World(handle(world))) else {
        return false;
    };
    let selection = shape.selection(&name.id);
    let request = Request { player, selection }.to_string();
    ctx.fire(event, request.as_bytes()).unwrap_or(false)
}

/// Ticks until a player who was sent somewhere has arrived, or somebody has refused it. The way to
/// another world can take some.
pub const WAY: u32 = 100;

impl Around {
    /// Takes a player somewhere and answers there. The server says to nobody that a handler has
    /// refused it, so no answer comes then: whoever refuses tells the player why.
    pub fn teleport(
        &self,
        player: u128,
        to: Location,
        line: Message,
        text: Option<Arc<str>>,
        reply: Reply,
    ) -> Result<()> {
        let [x, y, z] = to.at;
        let target = sdk::Location {
            world: handle(to.world),
            pos: Vec3 { x, y, z },
            yaw: to.yaw,
            pitch: to.pitch,
        };
        if Player::new(Uuid::from_u128(player))
            .move_to(&target)
            .is_err()
        {
            let line = Message::new("region.teleport.failed").tone(Tone::Error);
            reply.send(vec![line]);
            return Ok(());
        }
        let (known, worlds) = (self.known.clone(), self.worlds.clone());
        let name = self.worlds.with(to.world, |world| Arc::clone(&world.name));
        arrived(player, target, WAY, move |ctx| {
            let Some(text) = text else {
                reply.send(vec![line]);
                return;
            };
            if let Some(texts) = worlds.texts()
                && !text.is_empty()
            {
                let world = name.as_deref().unwrap_or_default();
                let value = |name: &str| messages::about(&known, ctx, player, world, name);
                messages::as_written(texts, player, say::fill(&text, value));
            }
        })
    }
}

/// Runs `then` as soon as the player is at a place; never, if they are not within so many ticks.
pub fn arrived(
    player: u128,
    place: sdk::Location,
    ticks: u32,
    then: impl FnOnce(&Ctx<'_>) + Send + 'static,
) -> Result<()> {
    let Some(left) = ticks.checked_sub(1) else {
        return Ok(());
    };
    let uuid = Uuid::from_u128(player);
    scheduler::run_on(Owner::of_entity(uuid), 1, move |ctx| {
        let now = ctx.entity(uuid).location()?;
        // They may have fallen or gone a little further by now.
        let near = |a: f64, b: f64| (a - b).abs() < 2.0;
        let is_there = World(now.world) == World(place.world)
            && near(now.pos.x, place.pos.x)
            && near(now.pos.y, place.pos.y)
            && near(now.pos.z, place.pos.z);
        if is_there {
            then(ctx);
            return Ok(());
        }
        arrived(player, place, left, then)
    })?;
    Ok(())
}
