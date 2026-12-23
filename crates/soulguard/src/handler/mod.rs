//! Events only SoulGuard answers. What other plugins need as well is in `soulkit-protect-server`.

mod blocks;
mod mobs;
mod players;

pub use players::Causes;

use soulguard_core::flag::{FALL_DAMAGE, INVINCIBLE};
use soulguard_core::settings::PlayerDamage;
use soulguard_core::view::World;
use soulkit_protect::{Action, Origin};
use soulkit_protect_server::{Wake, handler};
use soulkit_server::sdk::event::EventKind;
use soulkit_server::sdk::{Concurrent, Ctx, Load, Priority, Result};

use crate::plugin::SoulGuard;

/// What a handler is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// One of the shared topics.
    Shared(handler::Topic),
    /// Sand and gravel that do not fall.
    Hang,
    /// The blocks lava flows over.
    LavaSpread,
    /// The blocks snow settles on.
    SnowFall,
    /// Players who cannot be hurt, and wolves.
    Safety,
    /// God mode on joining.
    Joining,
    /// Messages about deaths.
    Deaths,
    /// Lightning.
    Lightning,
    /// Beings that become others.
    Transform,
    /// Mobs that get into boats and minecarts.
    Board,
    /// Slimes above the ground.
    Slimes,
}

impl From<handler::Topic> for Topic {
    fn from(topic: handler::Topic) -> Self {
        Self::Shared(topic)
    }
}

impl Topic {
    /// Whether its handlers have something to do in this world.
    pub fn is_needed(self, world: &World) -> bool {
        match self {
            Self::Shared(topic) => topic.actions().iter().any(|&action| world.asks(action)),
            Self::Hang => !world.blocks.hang.is_empty(),
            Self::LavaSpread => !world.blocks.below_lava.is_empty(),
            Self::SnowFall => !world.blocks.below_snow.is_empty(),
            Self::Safety => is_anybody_safe(world),
            Self::Joining => is_anybody_a_god(world),
            Self::Deaths => world.settings.player_damage.disable_death_messages,
            Self::Lightning => world.asks(Action::LightByLightning),
            Self::Transform => world.asks(Action::Appear(Origin::Nature)),
            Self::Board => world.settings.mobs.block_vehicle_entry,
            Self::Slimes => world.settings.mobs.block_above_ground_slimes,
        }
    }
}

/// Whether players get god mode by themselves.
fn is_anybody_a_god(world: &World) -> bool {
    world.settings.auto_invincible || world.settings.auto_invincible_group
}

/// Whether something in this world keeps harm from players or their wolves.
fn is_anybody_safe(world: &World) -> bool {
    let (flags, settings) = (world.regions.used(), &world.settings);
    // Mobs are asked about elsewhere, and the messages come afterwards.
    let others = PlayerDamage {
        disable_mob_damage: false,
        disable_death_messages: false,
        ..settings.player_damage.clone()
    };
    flags.has(INVINCIBLE)
        || flags.has(FALL_DAMAGE)
        || settings.mobs.anti_wolf_dumbness
        || others != PlayerDamage::default()
        || is_anybody_a_god(world)
}

/// Subscribes to all events, also to the shared ones. The handlers rest until they are needed.
pub fn register(load: &mut Load<SoulGuard, Concurrent>, wake: &mut Wake<Topic>) -> Result<()> {
    blocks::register(load, wake)?;
    players::register(load, wake)?;
    mobs::register(load, wake)?;
    handler::register(load, wake)
}

/// Registers a handler as the shared ones are: early, and not for what is prevented already.
fn add<E: EventKind>(
    load: &mut Load<SoulGuard, Concurrent>,
    wake: &mut Wake<Topic>,
    topic: Topic,
    handle: impl Fn(&SoulGuard, &Ctx<'_>, &mut E::Event<'_>) + Send + Sync + 'static,
) -> Result<()> {
    let on = load.on::<E>().priority(Priority::LOW).ignore_cancelled();
    let subscription = on.handle(move |plugin, ctx, event| {
        handle(plugin, ctx, event);
        Ok(())
    })?;
    wake.add(topic, subscription);
    Ok(())
}
