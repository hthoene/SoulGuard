//! Rain and thunder as the settings of a world want them, and what lightning does.

use soulguard_core::rule::weather::{self, Sky};
use soulkit::pos::BlockPos;
use soulkit_protect::BlockState;
use soulkit_server::sdk::abi::events::{ignite_cause, power_cause, transform_reason};
use soulkit_server::sdk::abi::worlds::{environment, weather as code};
use soulkit_server::sdk::event::action::CreeperPower;
use soulkit_server::sdk::event::{
    BlockIgnite, EntityTransform, Event as _, LightningEvent, LightningStrike, TransformEvent,
    WeatherChange, WeatherChangeEvent,
};
use soulkit_server::sdk::{Ctx, Key, Owner, Result, World, WorldHandle, scheduler};
use soulkit_server::worlds;

use super::{Handlers, Topic};
use crate::plugin::SoulGuard;
use crate::worlds::{Worlds, key};

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<WeatherChange>(Topic::Weather, |plugin, _, event| change(plugin, event))?;
    handlers.add::<LightningStrike>(Topic::Strike, strike)?;
    handlers.add::<BlockIgnite>(Topic::StrikeFire, |plugin, _, event| {
        let world = key(event.world());
        if event.cause() == ignite_cause::LIGHTNING
            && plugin.worlds.with(world, |world| {
                world.settings.weather.disable_lightning_strike_fire
            }) == Some(true)
        {
            event.cancel();
        }
    })?;
    handlers.add::<EntityTransform>(Topic::StruckBeing, transform)?;
    handlers.add::<CreeperPower>(Topic::StruckCreeper, |plugin, ctx, event| {
        if event.cause() == power_cause::LIGHTNING
            && plugin.is_set_around(ctx, event.entity(), |settings| {
                settings.weather.disable_powered_creepers
            })
        {
            event.cancel();
        }
    })
}

const fn sky(weather: u32) -> Sky {
    match weather {
        code::THUNDER => Sky::Thunder,
        code::RAIN => Sky::Rain,
        _ => Sky::Clear,
    }
}

/// What may not come is refused. If something else has to come instead, such as rain without
/// thunder, it does as soon as the server is done with this change.
fn change(plugin: &SoulGuard, event: &mut WeatherChangeEvent<'_>) {
    let (world, new) = (event.world(), sky(event.to()));
    let wanted =
        |world: &soulguard_core::view::World| weather::wanted(&world.settings.weather, new);
    let Some(wanted) = plugin.worlds.with(key(world), wanted) else {
        return;
    };
    if wanted == new {
        return;
    }
    event.cancel();
    if wanted != sky(event.from()) {
        settle(&plugin.worlds, world);
    }
}

/// Makes the weather of a world what its settings want, if they want anything.
pub fn settle(worlds: &Worlds, world: WorldHandle) {
    let is_set = |world: &soulguard_core::view::World| weather::is_set(&world.settings.weather);
    if worlds.with(key(world), is_set) != Some(true) {
        return;
    }
    let worlds = worlds.clone();
    // Fails only when the server stops.
    let _ = scheduler::run_on(Owner::Global, 0, move |_| {
        let place = World(world);
        let mut has_weather = false;
        place.info(|info| {
            has_weather = !matches!(info.environment, environment::NETHER | environment::THE_END);
        })?;
        if !has_weather {
            return Ok(());
        }
        let now = sky(place.weather()?.weather);
        let wanted = worlds.with(key(world), |world| {
            weather::wanted(&world.settings.weather, now)
        });
        let new = match wanted {
            Some(wanted) if wanted != now => wanted,
            _ => return Ok(()),
        };
        let new = match new {
            Sky::Clear => code::CLEAR,
            Sky::Rain => code::RAIN,
            Sky::Thunder => code::THUNDER,
        };
        place.set_weather(new, 0)
    });
}

/// The bolt ends in the block above the one it hits.
fn strike(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut LightningEvent<'_>) {
    let world = event.world();
    let at = worlds::block(event.pos());
    let state = |at: BlockPos| {
        let state = ctx.world(world).block(worlds::sdk_block(at));
        state.ok().map(|state| BlockState(state.0))
    };
    let hit = [state(at), state(at.offset([0, -1, 0]))];
    let is_spared = |world: &soulguard_core::view::World| {
        let blocks = &world.blocks.lightning_proof;
        hit.into_iter().flatten().any(|state| blocks.has(state))
    };
    if plugin.worlds.with(key(world), is_spared) == Some(true) {
        event.cancel();
    }
}

fn transform(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut TransformEvent<'_>) {
    if event.reason() != transform_reason::LIGHTNING {
        return;
    }
    let is = |name: &str| Key::of(name).is_ok_and(|kind| kind.raw() == event.kind());
    let is_set = |settings: &soulguard_core::settings::Settings| {
        let weather = &settings.weather;
        weather.disable_pig_zombification && is("minecraft:pig")
            || weather.disable_villager_witchification && is("minecraft:villager")
    };
    if plugin.is_set_around(ctx, event.entity(), is_set) {
        event.cancel();
    }
}
