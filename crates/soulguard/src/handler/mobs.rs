//! Lightning, beings that become others, and what settings say about single mobs.

use soulguard_core::view::World;
use soulkit_protect::catalog::Harm;
use soulkit_protect::{Action, Being, Case, Origin, Subject, What};
use soulkit_protect_server::{Protects as _, Wake, refuse};
use soulkit_server::sdk::event::{
    EntityTransform, Event as _, LightningEvent, LightningStrike, PreCreatureSpawn, PreSpawnEvent,
    TransformEvent, VehicleEnter, VehicleEvent,
};
use soulkit_server::sdk::{Concurrent, Ctx, Key, Load, Result};
use soulkit_server::worlds;

use super::{Topic, add};
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// With `mobs.block-above-ground-slimes` slimes appear only below this height.
const GROUND: i32 = 60;
const SLIME: &str = "minecraft:slime";

pub(super) fn register(
    load: &mut Load<SoulGuard, Concurrent>,
    wake: &mut Wake<Topic>,
) -> Result<()> {
    add::<LightningStrike>(load, wake, Topic::Lightning, strike)?;
    add::<EntityTransform>(load, wake, Topic::Transform, transform)?;
    add::<VehicleEnter>(load, wake, Topic::Board, board)?;
    add::<PreCreatureSpawn>(load, wake, Topic::Slimes, attempt)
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
    let being = Being {
        kind: catalog.kind(number),
        number,
        id: event.new_entity().to_u128(),
    };
    drop(catalog);
    let old = ctx.entity(event.entity());
    let Ok(place) = old.location() else {
        return;
    };
    let origin = if old.tamed().unwrap_or(false) {
        Origin::Tame
    } else {
        Origin::Nature
    };
    let case = Case::new(Action::Appear(origin), What::Being(being));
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
