//! The events only SoulGuard needs, one file per topic: event in, question to the core, answer
//! out. Those it shares with other plugins are in `soulkit-protect-server`.

pub mod access;
mod blacklist;
mod blocks;
mod chat;
mod dying;
mod experience;
pub mod gliding;
pub mod halt;
mod health;
mod items;
mod life;
mod line;
mod mobs;
mod players;
mod potions;
mod respawn;
mod trampling;
pub mod weather;

pub use blacklist::uses_block;
pub use players::Causes;

use soulguard_core::blacklist::On;
use soulguard_core::decide::Acting;
use soulguard_core::flag::Flag;
use soulguard_core::rule::movement::At;
use soulguard_core::settings::Settings;
use soulguard_core::view::World;
use soulkit::pos::BlockPos;
use soulkit_protect_server::Wake;
use soulkit_server::sdk::{Concurrent, Ctx, Load, Location, Result, Uuid, WorldHandle};
use soulkit_server::worlds;

use crate::needs::Need;
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// What a handler is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    /// Chat messages.
    Chat,
    /// What stands around them.
    ChatLine,
    /// Commands of players.
    Command,
    /// Where players come back to life.
    Respawn,
    /// Where players who join appear.
    Appear,
    /// Gliding with elytra or without.
    Glide,
    /// Players who join while somebody is hidden, or where they are hidden themselves.
    Hide,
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
    /// Ladders without a wall.
    Rope,
    /// Portals without a frame.
    Frameless,
    /// Everything `/stoplag` stops.
    Halt,
    /// The blocks lava flows over.
    LavaSpread,
    /// The blocks snow settles on.
    SnowFall,
    /// Players who cannot be hurt, and wolves.
    Safety,
    /// God mode on joining.
    Joining,
    /// What whoever dies keeps.
    Dying,
    /// Messages about deaths.
    Deaths,
    /// Lightning.
    Lightning,
    /// Beings that become others.
    Transform,
    /// Mobs that get into boats and minecarts.
    Board,
    /// The way out of the End.
    ExitPortal,
    /// Slimes above the ground.
    Slimes,
    /// Dropping items a list names.
    DropListed,
    /// Picking them up.
    PickUpListed,
    /// Using items that do nothing, hitting with them, and totems.
    UseDisabled,
    /// Throwing.
    Throw,
    /// The menus of workstations.
    OpenBench,
    /// Placing workstations.
    PlaceBench,
    /// Crafting in the inventory.
    CraftInHand,
    /// What a blacklist is about.
    Blacklist(On),
}

/// Subscribes to all of them. They rest until something needs them. One that rests is called all the
/// same while another handler of its event is awake, so each asks its flags and settings itself.
pub fn register(load: &mut Load<SoulGuard, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    add_all(&mut Handlers::new(load, wake))?;
    wake.rest(|_| false);
    Ok(())
}

/// All of them; [`register`] takes them in.
pub fn add_all(handlers: &mut Handlers<'_>) -> Result<()> {
    chat::register(handlers)?;
    line::register(handlers)?;
    dying::register(handlers)?;
    respawn::register(handlers)?;
    gliding::register(handlers)?;
    crate::hiding::register(handlers)?;
    health::register(handlers)?;
    experience::register(handlers)?;
    players::register(handlers)?;
    mobs::register(handlers)?;
    access::register(handlers)?;
    blocks::register(handlers)?;
    life::register(handlers)?;
    potions::register(handlers)?;
    trampling::register(handlers)?;
    weather::register(handlers)?;
    halt::register(handlers)?;
    items::register(handlers)?;
    // The last, so that nobody hears of what is refused already.
    blacklist::register(handlers)
}

/// Where the topics register their handlers.
pub type Handlers<'a> = soulkit_protect_server::Handlers<'a, SoulGuard, Need>;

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
