//! The events only SoulGuard needs, one file per topic: event in, question to the core, answer
//! out. Those it shares with other plugins are in `soulkit-protect-server`.

pub mod access;
mod blocks;
mod chat;
mod experience;
mod health;
mod life;
mod mobs;
mod players;
mod potions;
mod respawn;
mod trampling;
pub mod weather;

pub use players::Causes;

use soulguard_core::decide::Acting;
use soulguard_core::flag::Flag;
use soulguard_core::rule::movement::At;
use soulguard_core::settings::Settings;
use soulguard_core::view::World;
use soulkit::pos::BlockPos;
use soulkit_protect_server::Wake;
use soulkit_server::sdk::event::EventKind;
use soulkit_server::sdk::{Concurrent, Ctx, Load, Location, Priority, Result, Uuid, WorldHandle};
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
    /// The address somebody joins with.
    Login,
    /// Operators who join.
    Deop,
    /// Commands that make operators.
    Operator,
    /// Potions and arrows with effects nobody may use.
    Potion,
    /// What conduits do.
    Conduit,
    /// Items that wear out.
    Wear,
    /// The air of players.
    Breathe,
    /// Players on farmland and eggs.
    PlayerTramples,
    /// Animals and monsters there.
    CreatureTramples,
    /// Rain and thunder.
    Weather,
    /// Where lightning strikes.
    Strike,
    /// Fire from lightning.
    StrikeFire,
    /// Pigs and villagers struck by it.
    StruckBeing,
    /// Creepers struck by it.
    StruckCreeper,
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

/// Subscribes to all of them. They rest until something needs them. One that rests is called all the
/// same while another handler of its event is awake, so each asks its flags and settings itself.
pub fn register(load: &mut Load<SoulGuard, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    let mut handlers = Handlers { load, wake };
    chat::register(&mut handlers)?;
    respawn::register(&mut handlers)?;
    health::register(&mut handlers)?;
    experience::register(&mut handlers)?;
    access::register(&mut handlers)?;
    blocks::register(&mut handlers)?;
    life::register(&mut handlers)?;
    mobs::register(&mut handlers)?;
    players::register(&mut handlers)?;
    potions::register(&mut handlers)?;
    trampling::register(&mut handlers)?;
    weather::register(&mut handlers)?;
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

    /// Whether the world of a being has a setting.
    fn is_set_around(
        &self,
        ctx: &Ctx<'_>,
        being: Uuid,
        is_set: impl FnOnce(&Settings) -> bool,
    ) -> bool {
        let at = ctx.entity(being).location();
        let is_set = |at: Location| {
            self.worlds
                .with(key(at.world), |world| is_set(&world.settings))
        };
        at.ok().and_then(is_set).unwrap_or(false)
    }

    /// Whether a flag refuses something where a player is.
    fn refuses(&self, at: &Location, player: u128, flag: Flag) -> bool {
        self.at_player(at, player, |at, acting| at.refuses(flag, acting))
            .unwrap_or(false)
    }
}
