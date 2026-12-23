//! The events only SoulGuard needs, one file per topic: event in, question to the core, answer
//! out. Those it shares with other plugins are in `soulkit-protect-server`.

mod blocks;
mod chat;
mod experience;
mod health;
mod mobs;
mod players;
mod respawn;

pub use players::Causes;

use soulguard_core::decide::Acting;
use soulguard_core::flag::Flag;
use soulguard_core::rule::movement::At;
use soulguard_core::view::World;
use soulkit::pos::BlockPos;
use soulkit_protect_server::Wake;
use soulkit_server::sdk::event::EventKind;
use soulkit_server::sdk::{Concurrent, Ctx, Load, Location, Priority, Result, WorldHandle};
use soulkit_server::worlds;

use crate::needs::Need;
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// What a handler is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// Chat messages.
    Chat,
    /// Commands of players.
    Command,
    /// Where players come back to life.
    Respawn,
    /// Healing by itself.
    Regenerate,
    /// Getting hungry.
    Hunger,
    /// Experience from anything.
    Experience,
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

/// Subscribes to all of them. They rest until something needs them.
pub fn register(load: &mut Load<SoulGuard, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    let mut handlers = Handlers { load, wake };
    blocks::register(&mut handlers)?;
    chat::register(&mut handlers)?;
    respawn::register(&mut handlers)?;
    health::register(&mut handlers)?;
    experience::register(&mut handlers)?;
    players::register(&mut handlers)?;
    mobs::register(&mut handlers)?;
    wake.rest(|_| false);
    Ok(())
}

/// Where the topics register their handlers.
struct Handlers<'a> {
    load: &'a mut Load<SoulGuard, Concurrent>,
    wake: &'a mut Wake<Need>,
}

impl Handlers<'_> {
    fn add<E: EventKind>(
        &mut self,
        topic: Topic,
        handle: impl Fn(&SoulGuard, &Ctx<'_>, &mut E::Event<'_>) + Send + Sync + 'static,
    ) -> Result<()> {
        let on = self.load.on::<E>();
        let on = on.priority(Priority::LOW).ignore_cancelled();
        let subscription = on.handle(move |plugin, ctx, event| {
            handle(plugin, ctx, event);
            Ok(())
        })?;
        self.wake.add(Need::Own(topic), subscription);
        Ok(())
    }
}

impl SoulGuard {
    /// Runs `ask` on the place of a player.
    fn at_player<R>(
        &self,
        at: &Location,
        player: u128,
        ask: impl FnOnce(&At<'_>, &Acting<'_>) -> R,
    ) -> Option<R> {
        self.at_block(at.world, worlds::block(at.pos), |at| {
            ask(at, &Acting::player(player, &self.known))
        })
    }

    fn at_block<R>(
        &self,
        world: WorldHandle,
        block: BlockPos,
        ask: impl FnOnce(&At<'_>) -> R,
    ) -> Option<R> {
        self.worlds
            .with(key(world), |world: &World| ask(&At { world, block }))
    }

    /// Whether a flag refuses something where a player is.
    fn refuses(&self, at: &Location, player: u128, flag: Flag) -> bool {
        self.at_player(at, player, |at, acting| at.refuses(flag, acting))
            .unwrap_or(false)
    }
}
