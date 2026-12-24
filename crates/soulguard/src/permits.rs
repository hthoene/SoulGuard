//! Build permissions: a second set of rules for the shared handlers. They are asked after the
//! regions and the blacklist, and rest as long as no world has them switched on.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use soulguard_core::blacklist::log::in_words;
use soulguard_core::decide::Why;
use soulguard_core::permits::{Class, Deed, Firsts, Need, deed};
use soulguard_core::view::World;
use soulkit::message::Message;
use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::catalog::Held;
use soulkit_protect::{Action, BlockState, Case, Ground, Spot, Subject, What};
use soulkit_protect_server::handler::{self, Topic};
use soulkit_protect_server::{Handlers, Holds, Kept, Protects, Refusal, Told, Wake};
use soulkit_server::sdk::abi::block_state;
use soulkit_server::sdk::abi::events::interact;
use soulkit_server::sdk::event::{Event as _, InteractEvent, PlayerInteract};
use soulkit_server::sdk::{
    self, Concurrent, Ctx, Key, Load, Result, Uuid, WorldHandle, block_type, item_type, raw,
    registry_entries,
};
use soulkit_server::worlds;

use crate::handler::uses_block;
use crate::identity::{Known, Own};
use crate::plugin::SoulGuard;
use crate::worlds::{Worlds, key};
use crate::{messages, nodes};

/// What a fire is called that somebody lights.
const FIRE: &str = "minecraft:fire";
/// How the names of eggs end that a being comes out of at once.
const EGG: &str = "_spawn_egg";

/// What a handler is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    /// One of the shared ones.
    Shared(Topic),
    /// Using items.
    Items,
}

impl From<Topic> for For {
    fn from(topic: Topic) -> Self {
        Self::Shared(topic)
    }
}

/// Whether what a handler is for can need a permission: only what players do themselves.
const fn is_wanted(what: For) -> bool {
    match what {
        For::Items => true,
        For::Shared(topic) => matches!(
            topic,
            Topic::Break
                | Topic::Place
                | Topic::Bucket
                | Topic::Fertilize
                | Topic::Use
                | Topic::UseBeing
                | Topic::TakeBook
                | Topic::OpenMount
                | Topic::Copy
                | Topic::Frame
                | Topic::Thing
                | Topic::Hurt
                | Topic::Shoot
                // Flint and steel, also where it lights a portal.
                | Topic::Ignite
        ),
    }
}

/// Subscribes to all of them. Belongs into `load`, after all other handlers.
pub fn register(load: &mut Load<SoulGuard, Concurrent>, wake: &mut Wake<For>) -> Result<()> {
    add_all(Handlers::new(load, wake))?;
    wake.rest(|_| false);
    Ok(())
}

/// All of them; [`register`] takes them in.
pub fn add_all(handlers: Handlers<'_, Permits, For, SoulGuard>) -> Result<()> {
    let mut handlers = handlers.only(is_wanted);
    handler::add_beside(&mut handlers)?;
    handlers.add::<PlayerInteract>(For::Items, use_item)
}

impl Holds<Permits> for SoulGuard {
    #[inline]
    fn rules(&self) -> Option<&Permits> {
        self.permits.gate.is_open().then_some(&self.permits)
    }
}

/// Whether any world needs permissions, and what is known only then. Copies share it.
#[derive(Clone, Debug)]
pub struct Gate(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    is_open: AtomicBool,
    /// The first state of each block; they stay the same as long as the server runs.
    firsts: OnceLock<Firsts>,
    /// Answers are as old as this clock says.
    start: Instant,
}

impl Gate {
    /// Closed.
    pub fn new() -> Self {
        Self(Arc::new(Inner {
            is_open: AtomicBool::new(false),
            firsts: OnceLock::new(),
            start: Instant::now(),
        }))
    }

    #[inline]
    fn is_open(&self) -> bool {
        self.0.is_open.load(Ordering::Acquire)
    }

    /// Belongs before the state that needs permissions, and reads the blocks the first time.
    pub fn open(&self) {
        self.0.firsts.get_or_init(read_firsts);
        self.0.is_open.store(true, Ordering::Release);
    }

    /// Belongs after the state that needs none.
    pub fn close(&self) {
        self.0.is_open.store(false, Ordering::Release);
    }

    fn block(&self, state: BlockState) -> u32 {
        let firsts = self.0.firsts.get();
        firsts.map_or(state.0, |firsts| firsts.of(state.0))
    }

    /// Begins again after 49 days, which [`Answers`](soulguard_core::permits::Answers) can stand.
    #[allow(clippy::cast_possible_truncation, reason = "it may begin again at 0")]
    fn now_ms(&self) -> u32 {
        self.0.start.elapsed().as_millis() as u32
    }
}

fn read_firsts() -> Firsts {
    let blocks = registry_entries("minecraft:block").unwrap_or_default();
    let first = |name: &String| {
        let block = Key::of(name).and_then(block_type);
        block.ok().map(|block| block.first_state)
    };
    Firsts::new(blocks.iter().filter_map(first))
}

/// Who may do what by permission.
#[derive(Clone, Debug)]
pub struct Permits {
    pub worlds: Worlds,
    pub known: Known,
    pub gate: Gate,
    kept: Arc<Kept<Self>>,
}

/// The permissions of a world as long as a question takes.
#[derive(Debug)]
pub struct Asked<'a> {
    permits: &'a Permits,
    keep_ms: u32,
}

impl Permits {
    pub fn new(worlds: Worlds, known: Known, gate: Gate) -> Self {
        let kept = Arc::new(known.kept().beside());
        Self {
            worlds,
            known,
            gate,
            kept,
        }
    }

    /// `None`: nobody needs any in this world.
    fn asked(&self, world: WorldHandle) -> Option<Asked<'_>> {
        let keep_ms = |world: &World| {
            let set = &world.settings.build_permission_nodes;
            set.enable.then_some(set.keep_answers_ms)
        };
        let keep_ms = self.worlds.with(key(world), keep_ms).flatten()?;
        Some(Asked {
            permits: self,
            keep_ms,
        })
    }

    /// The permission a player would need for something and has not; `None`: nothing is missing.
    pub fn lacks(&self, world: WorldHandle, case: &Case) -> Option<String> {
        let asked = self.asked(world)?;
        let (Subject::Player(player), Some(need)) = (case.subject, self.need(case)) else {
            return None;
        };
        (!asked.has(player, need)).then(|| {
            let [node, _] = need.nodes(&name(need));
            node
        })
    }

    /// What somebody needs a permission for.
    fn need(&self, case: &Case) -> Option<Need> {
        let (deed, class, number) = match (deed(case.action)?, case.what) {
            // Of what is lit only campfires and the like are named; anywhere else a fire is placed.
            (_, What::Block(state)) if case.action == Action::Light => {
                (Deed::Interact, Class::Block, self.gate.block(state))
            }
            (deed, What::Nothing) if case.action == Action::Light => {
                let fire = sdk::BlockState::parse(FIRE).ok()?;
                (deed, Class::Block, self.gate.block(BlockState(fire.0)))
            }
            (deed, What::Block(state)) => (deed, Class::Block, self.gate.block(state)),
            (deed, What::Being(being)) => (deed, Class::Entity, being.number),
            (_, What::Nothing) => return None,
        };
        Some(Need {
            deed,
            class,
            number,
        })
    }

    /// Tells a player what they lack a permission for.
    fn tell_lack(
        &self,
        ctx: &Ctx<'_>,
        player: u128,
        world: WorldHandle,
        (deed, name): (Deed, &str),
    ) {
        // For longer than a question, because the server is asked meanwhile.
        let view = self.worlds.view();
        let (Some(world), Some(texts)) = (view.world(key(world)), self.worlds.texts()) else {
            return;
        };
        let told = messages::Told {
            texts,
            known: &self.known,
            ctx,
            player,
            world: &world.name,
        };
        let thing = in_words(name);
        let text = &world.settings.build_permission_nodes.deny_message;
        let message = if text.is_empty() {
            messages::ours(Message::new(refusal(deed)).arg(thing))
        } else {
            Message::markup(told.fill(text, Some(&Message::text(thing))))
        };
        told.show(world.settings.refusals.show, &message);
    }
}

/// Our own text for whoever lacks a permission.
const fn refusal(deed: Deed) -> &'static str {
    match deed {
        Deed::Place => "refused.permit.place",
        Deed::Remove => "refused.permit.remove",
        Deed::Interact => "refused.permit.interact",
        Deed::Damage => "refused.permit.damage",
        Deed::Use => "refused.permit.use",
    }
}

/// The name of what a permission is needed for. Without one nobody has it.
fn name(need: Need) -> String {
    let name = if need.class == Class::Block {
        raw::blocks::state_text(need.number)
    } else {
        Key::from_raw(need.number).name()
    };
    let name = name.unwrap_or_default();
    // A block without its state.
    name.split('[').next().unwrap_or_default().to_owned()
}

impl Asked<'_> {
    /// Whether a player has the permission. Asks the server only if no answer is kept, and only
    /// then makes the names.
    fn has(&self, player: u128, need: Need) -> bool {
        let Permits {
            worlds,
            known,
            gate,
            ..
        } = self.permits;
        let online = known.kept().players.get(player);
        let now_ms = gate.now_ms();
        let answers = online.as_ref().map(|online| &online.own.permits);
        if let Some(answer) = answers.and_then(|kept| kept.get(need, now_ms, self.keep_ms)) {
            return answer;
        }
        let name = name(need);
        if name.is_empty() {
            return false;
        }
        let settings = worlds.settings();
        let mut nodes = need.nodes(&name).into_iter();
        let answer = nodes.any(|node| nodes::may(&settings, player, &node));
        if let Some(answers) = answers.filter(|_| self.keep_ms > 0) {
            answers.keep(need, now_ms, answer);
        }
        answer
    }
}

impl Ground for Asked<'_> {
    type Why = Why;
    type Spot<'s>
        = &'s Self
    where
        Self: 's;

    #[inline]
    fn spot(&self, action: Action, _: BlockBox) -> Option<&Self> {
        deed(action).map(|_| self)
    }
}

impl Spot for &Asked<'_> {
    type Why = Why;

    fn may(&self, case: &Case, _: &[BlockPos]) -> std::result::Result<(), Why> {
        let (Subject::Player(player), Some(need)) = (case.subject, self.permits.need(case)) else {
            return Ok(());
        };
        if self.has(player, need) {
            Ok(())
        } else {
            Err(Why::Setting)
        }
    }

    /// Where it is does not matter.
    fn sift(
        &self,
        case: &Case,
        places: &[BlockPos],
        _: impl FnMut(usize),
    ) -> std::result::Result<(), Why> {
        self.may(case, places)
    }
}

impl Protects for Permits {
    type Why = Why;
    type Ground<'a> = Asked<'a>;
    type Own = Own;

    fn kept(&self) -> &Kept<Self> {
        &self.kept
    }

    fn ground<R>(&self, world: WorldHandle, ask: impl FnOnce(&Asked<'_>) -> R) -> Option<R> {
        self.asked(world).map(|asked| ask(&asked))
    }

    /// Passing regions is another permission.
    fn overrule(&self, _: u128, _: &Refusal<'_, Why>) -> bool {
        false
    }

    fn tells(&self, refusal: &Refusal<'_, Why>, last: Option<Told<Why>>) -> bool {
        self.tells_again(refusal.world, last)
    }

    fn tell(&self, ctx: &Ctx<'_>, player: u128, refusal: &Refusal<'_, Why>) {
        if let Some(need) = self.need(refusal.case) {
            self.tell_lack(ctx, player, refusal.world, (need.deed, &name(need)));
        }
        if let Some(&at) = refusal.places.first() {
            messages::smoke(&self.worlds, refusal.world, player, at);
        }
    }
}

impl Permits {
    /// Whether somebody is told again, after what they were told last.
    fn tells_again(&self, world: WorldHandle, last: Option<Told<Why>>) -> bool {
        let after = |world: &World| world.settings.refusals.repeat_after_ms;
        let after = self.worlds.with(key(world), after);
        after.is_some_and(|after| {
            last.is_none_or(|last| last.ago >= Duration::from_millis(after.into()))
        })
    }

    /// What somebody lacks a permission for who uses an item.
    fn lacks_for_item(&self, asked: &Asked<'_>, player: u128, item: Key) -> Option<Need> {
        let used = Need {
            deed: Deed::Use,
            class: Class::Item,
            number: item.raw(),
        };
        if !asked.has(player, used) {
            return Some(used);
        }
        if self.kept.catalog().held(item.raw()) != Held::SpawnEgg {
            return None;
        }
        // No event names the player whose egg a being comes from.
        let being = Key::of(name(used).strip_suffix(EGG)?).ok()?;
        let hatched = Need {
            deed: Deed::Place,
            class: Class::Entity,
            number: being.raw(),
        };
        (!asked.has(player, hatched)).then_some(hatched)
    }
}

/// A right click with an item. One that opens or switches the block does not use the item, and
/// placing a block is asked as that.
fn use_item(permits: &Permits, ctx: &Ctx<'_>, event: &mut InteractEvent<'_>) {
    let is_use = matches!(event.action(), interact::USE_ITEM | interact::USE_ON_BLOCK);
    if !is_use || event.refuses_block() || event.item().is_empty() {
        return;
    }
    let (world, player) = (event.world(), event.player());
    let Some(asked) = permits.asked(world) else {
        return;
    };
    let Ok(item) = event.item().kind() else {
        return;
    };
    let id = player.to_u128();
    let Some(need) = permits.lacks_for_item(&asked, id, item) else {
        return;
    };
    let is_block = || item_type(item).is_ok_and(|item| item.block_state != block_state::NONE);
    if is_block() || uses_block(&permits.kept.catalog(), ctx, event) {
        return;
    }
    event.cancel();
    let online = permits.kept.players.get(id);
    let is_told = online.is_some_and(|online| {
        online.is_told(Instant::now(), Why::Setting, |last| {
            permits.tells_again(world, last)
        })
    });
    if is_told {
        permits.tell_lack(ctx, id, world, (need.deed, &name(need)));
        if let Ok(at) = ctx.entity(Uuid::from_u128(id)).location()
            && event.action() == interact::USE_ITEM
        {
            messages::smoke(&permits.worlds, world, id, worlds::block(at.pos));
        }
    }
}
