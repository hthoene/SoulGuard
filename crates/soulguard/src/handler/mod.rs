//! Events only SoulGuard answers. What other plugins need as well is in `soulkit-protect-server`.

mod blocks;

use soulguard_core::view::World;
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
        }
    }
}

/// Subscribes to all events, also to the shared ones. The handlers rest until they are needed.
pub fn register(load: &mut Load<SoulGuard, Concurrent>, wake: &mut Wake<Topic>) -> Result<()> {
    blocks::register(load, wake)?;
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
