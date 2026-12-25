//! Lightning, beings that become others, the way out of the End, and what settings say about
//! single mobs.

use soulguard_core::view::World;
use soulkit_protect::catalog::Harm;
use soulkit_protect::{Action, Being, Case, Origin, Subject, What};
use soulkit_protect_server::{Protects as _, refuse};
use soulkit_server::sdk::abi::events::portal_kind;
use soulkit_server::sdk::event::{
    EntityTransform, Event as _, LightningEvent, LightningStrike, PortalCreate, PortalCreateEvent,
    PreCreatureSpawn, PreSpawnEvent, TransformEvent, VehicleEnter, VehicleEvent,
};
use soulkit_server::sdk::{Ctx, Key, Result, raw};
use soulkit_server::worlds;

use super::{Handlers, Topic};
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// With `mobs.block-above-ground-slimes` slimes appear only below this height.
const GROUND: i32 = 60;
const SLIME: &str = "minecraft:slime";
const END_PORTAL: &str = "minecraft:end_portal";

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<LightningStrike>(Topic::Lightning, strike)?;
    handlers.add::<EntityTransform>(Topic::Transform, transform)?;
    handlers.add::<VehicleEnter>(Topic::Board, board)?;
    handlers.add::<PortalCreate>(Topic::ExitPortal, open)?;
    handlers.add::<PreCreatureSpawn>(Topic::Slimes, attempt)
}

fn strike(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut LightningEvent<'_>) {
    let (world, at) = (event.world(), [worlds::block(event.pos())]);
    let case = Case::new(Action::LightByLightning, What::Nothing);
    refuse::all(plugin, ctx, event, world, case, &at, || Subject::Unknown);
}

/// The new being appears where the old one is. If it may not, nothing changes.
fn transform(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut TransformEvent<'_>) {
    let catalog = plugin.kept().catalog();
    let number = event.new_kind();
    if !catalog.harm(number).is_alive() {
        return;
    }
    let being = Being::new(&catalog, number, event.new_entity().to_u128());
    drop(catalog);
    let old = ctx.entity(event.entity());
    let Ok(place) = old.location() else {
        return;
    };
    let is_tame = old.tamed().unwrap_or(false);
    let origin = if is_tame {
        Origin::Tame
    } else {
        Origin::Nature
    };
    let case = Case::new(Action::Appear(origin), What::Being(being.tamed(is_tame)));
    let at = [worlds::block(place.pos)];
    refuse::all(plugin, ctx, event, place.world, case, &at, || {
        Subject::Unknown
    });
}

/// Mobs that get into boats and minecarts. Players are asked with the click.
fn board(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut VehicleEvent<'_>) {
    let mob = ctx.entity(event.passenger());
    let (Ok(kind), Ok(place)) = (mob.kind(), mob.location()) else {
        return;
    };
    let Ok(vehicle) = ctx.entity(event.vehicle()).kind() else {
        return;
    };
    let catalog = plugin.kept().catalog();
    let is_about =
        catalog.harm(kind.raw()).is_alive() && catalog.harm(vehicle.raw()) == Harm::Vehicle;
    drop(catalog);
    let is_blocked = |world: &World| world.settings.mobs.block_vehicle_entry;
    if is_about && plugin.worlds.with(key(place.world), is_blocked) == Some(true) {
        event.cancel();
    }
}

/// The exit portal is also built closed, as when somebody comes to the End for the first time. It
/// opens when the dragon dies, and when nobody goes on calling a new one.
fn open(plugin: &SoulGuard, _: &Ctx<'_>, event: &mut PortalCreateEvent<'_>) {
    if event.kind() != portal_kind::END {
        return;
    }
    let is_blocked = |world: &World| world.settings.mobs.block_enderdragon_portal_creation;
    let is_portal =
        |&state: &u32| raw::blocks::state_text(state).is_ok_and(|text| text == END_PORTAL);
    if plugin.worlds.with(key(event.world()), is_blocked) == Some(true)
        && event.states().iter().any(is_portal)
    {
        event.cancel();
    }
}

fn attempt(plugin: &SoulGuard, _: &Ctx<'_>, event: &mut PreSpawnEvent<'_>) {
    let at = event.at();
    let is_blocked = |world: &World| {
        let mobs = &world.settings.mobs;
        mobs.block_above_ground_slimes && worlds::block(at.pos).y >= GROUND
    };
    let is_slime = || Key::of(SLIME).is_ok_and(|slime| slime.raw() == event.kind());
    if plugin.worlds.with(key(at.world), is_blocked) == Some(true) && is_slime() {
        event.cancel();
    }
}
