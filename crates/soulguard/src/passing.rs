//! What extra flags do to players on the way and inside: commands that run, teleports, ender pearls
//! that vanish, sounds and commands that repeat.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use soulguard_core::decide::{Acting, Why};
use soulguard_core::flag::{self, Flag, Sound, repeat};
use soulguard_core::region::RegionId;
use soulguard_core::rule::movement::At;
use soulguard_core::rule::passing::{self, Chain, Repeats, Timers};
use soulguard_core::view::{View, World};
use soulkit::message::Message;
use soulkit_protect_server::Follows as _;
use soulkit_protect_server::movement::{Cause, Place, Step, Way};
use soulkit_server::sdk::nbt::Compound;
use soulkit_server::sdk::scheduler::{TaskId, every, run_on};
use soulkit_server::sdk::{
    Ctx, Key, Location, Owner, Player, Result, Sender, Uuid, Vec3, WorldHandle, debug, error, raw,
    run_console,
};
use soulkit_server::{by_target, trouble, worlds};

use crate::around;
use crate::handler::halt::everything;
use crate::movement::Movement;
use crate::worlds::{Worlds, handle, key};

const PEARL: &str = "minecraft:ender_pearl";
/// So many places without a world are named on the console.
const NAMED: usize = 1000;

/// What is kept for all players. Copies share it.
#[derive(Clone, Debug)]
pub struct Passing(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    /// Times count from here.
    started: Instant,
    repeats: Mutex<Repeats>,
    /// The flags the console knows to lead into a world that is not there.
    gone: Mutex<HashSet<(Arc<str>, RegionId, Flag)>>,
}

/// What is kept of a player online.
#[derive(Debug, Default)]
pub struct Passed {
    chain: Mutex<Chain>,
    sounds: Mutex<Vec<Playing>>,
    repeats: Mutex<Vec<Arc<str>>>,
    timers: Mutex<Timers>,
}

/// A sound that is played to a player.
#[derive(Debug)]
struct Playing {
    entry: Arc<str>,
    sound: Sound,
    /// Plays it again.
    again: Option<TaskId>,
}

/// What is behind a lock is whole at any time.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for Passing {
    fn default() -> Self {
        Self(Arc::new(Shared {
            started: Instant::now(),
            repeats: Mutex::default(),
            gone: Mutex::default(),
        }))
    }
}

impl Passing {
    fn now(&self) -> Duration {
        self.0.started.elapsed()
    }

    /// Where a flag of a region leads. If that world is not there, the console hears of it once.
    pub fn target(
        &self,
        worlds: &Worlds,
        view: &View,
        (world, region, flag): (&World, &RegionId, Flag),
        place: &flag::Place,
    ) -> Option<Location> {
        if let Some(there) = view.find(&place.world) {
            let [x, y, z] = place.at;
            return Some(Location {
                world: handle(there.key),
                pos: Vec3 { x, y, z },
                yaw: place.yaw,
                pitch: place.pitch,
            });
        }
        let mut gone = lock(&self.0.gone);
        let is_new =
            gone.len() < NAMED && gone.insert((Arc::clone(&world.name), region.clone(), flag));
        drop(gone);
        if is_new {
            let what = Message::new("store.gone-world").arg(flag.name());
            let what = what.arg(region.as_str()).arg(&*place.world);
            worlds.warn_of_regions(&world.name, what);
        }
        None
    }
}

impl Passed {
    /// Whether commands repeat for the player.
    pub fn repeats(&self) -> bool {
        !lock(&self.repeats).is_empty() || !lock(&self.timers).is_empty()
    }
}

/// Runs a command as the console.
fn run(line: &str) {
    if let Err(error) = run_console(line) {
        debug!("the console does not run {line:?}: {error}");
    }
}

fn play(ctx: &Ctx<'_>, player: Uuid, sound: &Sound) {
    let done = ctx.entity(player).location().and_then(|at| {
        let (volume, pitch) = (sound.volume, sound.pitch);
        Player::new(player).sound(&sound.name, sound.source, at.pos, volume, pitch)
    });
    if let Err(error) = done {
        debug!("the sound {} is not played: {error}", sound.name);
    }
}

impl Movement {
    /// The player has reached a place where other regions are: runs the commands of those left and
    /// entered, and sends the player on.
    pub(crate) fn pass(
        &self,
        view: &View,
        player: u128,
        (from, to): (Option<&At<'_>>, &At<'_>),
        way: Way,
    ) {
        let Some(online) = self.bypass.known.kept().players.get(player) else {
            return;
        };
        let chain = &online.own.passed.chain;
        // Asked first, because whoever gets off for it arrives as somebody who rides.
        let is_sent = lock(chain).reach(to);
        // Whoever was seen nowhere before has not come from anywhere.
        let Some(from) = from else {
            return;
        };
        let acting = Acting::player(player, &self.bypass.known);
        let mut own = Vec::new();
        let runs = passing::runs(from, to, &acting);
        for (runs, world) in runs.into_iter().zip([from.world, to.world]) {
            if runs.is_empty() || !self.bypass.is_held_up(player, world) {
                continue;
            }
            let fill = |line: &Arc<str>| {
                let line = line.strip_prefix('/').unwrap_or(line);
                passing::fill(line, online.name(), player)
            };
            own.extend(
                runs.player
                    .into_iter()
                    .flat_map(|list| list.iter())
                    .map(fill),
            );
            let lines = runs.console.into_iter().flat_map(|list| list.iter());
            lines.for_each(|line| run(&fill(line)));
        }
        if !own.is_empty() {
            run_as(player, own);
        }
        let leaves = !is_sent && matches!(way, Way::Walk | Way::Ride)
            || !view.settings.extra_flags.teleport_on_exit_ignores_teleports;
        for lead in passing::leads(from, to, leaves, &acting) {
            if !self.bypass.is_held_up(player, lead.world) {
                continue;
            }
            let Some(region) = lead.world.regions.get(lead.region) else {
                continue;
            };
            let whose = (lead.world, &region.id, lead.flag);
            let target = self
                .passing
                .target(&self.bypass.worlds, view, whose, lead.place);
            if let Some(target) = target
                && lock(chain).takes(&lead, key(target.world), worlds::block(target.pos))
            {
                self.send_on(player, target);
                return;
            }
        }
    }

    /// Removes the ender pearls the player has thrown, in all worlds. Those of an earlier time
    /// online are there again, too, so nothing is kept about them.
    pub(crate) fn take_pearls(&self, ctx: &Ctx<'_>, player: u128, at: &At<'_>) {
        remove_pearls(ctx, handle(at.world.key), player);
        let view = self.bypass.worlds.view();
        for world in view.worlds().filter(|world| world.key != at.world.key) {
            let world = handle(world.key);
            let started = run_on(Owner::World(world), 0, move |ctx| {
                remove_pearls(ctx, world, player);
                Ok(())
            });
            if let Err(error) = started {
                debug!("ender pearls in another world stay: {error}");
            }
        }
    }

    /// Teleports the player in the next tick, behind everything else that comes of this step.
    fn send_on(&self, player: u128, to: Location) {
        let (of, uuid) = (self.clone(), Uuid::from_u128(player));
        let started = run_on(Owner::of_entity(uuid), 1, move |ctx| {
            let being = ctx.entity(uuid);
            // A WASM build does not hear of players it moves itself, so it asks here.
            if by_target(false, true) {
                let place = |at: &Location| Place {
                    world: at.world,
                    block: worlds::block(at.pos),
                };
                let step = Step {
                    from: Some(place(&being.location()?)),
                    to: place(&to),
                    way: Way::Teleport(Cause::Plugin),
                };
                if let Err(why) = of.enter(ctx, player, &step) {
                    of.refuse(ctx, player, &step, why);
                    return Ok(());
                }
            }
            if being.vehicle()?.is_some() {
                being.dismount()?;
            }
            Player::new(uuid).move_to(&to)?;
            if by_target(false, true) {
                let worlds = of.bypass.worlds.clone();
                around::arrived(player, to, around::WAY, move |_| worlds.look_at(player))?;
            }
            Ok(())
        });
        if let Err(error) = started {
            trouble::note("teleporting a player", &error);
            error!("a player is not teleported by a region: {error}");
        }
    }

    /// Tells the player why they may not take a step, as for any other.
    fn refuse(&self, ctx: &Ctx<'_>, player: u128, step: &Step, why: Why) {
        let online = self.bypass.known.kept().players.get(player);
        if online.is_some_and(|online| {
            online.is_told(Instant::now(), why, |last| self.tells(step, last))
        }) {
            self.tell(ctx, player, step, why);
        }
    }

    /// The player has come back to life or to another world, where the client knows no sound and
    /// each time begins afresh.
    pub(crate) fn begin_afresh(&self, player: u128) {
        if let Some(online) = self.bypass.known.kept().players.get(player) {
            lock(&online.own.passed.timers).hold(Vec::new(), Duration::ZERO);
            for one in std::mem::take(&mut *lock(&online.own.passed.sounds)) {
                one.stop(player);
            }
        }
    }

    /// Sounds and repeated commands begin, go on or end where the player is. `None`: they leave.
    pub(crate) fn go_on(&self, ctx: &Ctx<'_>, player: u128, at: Option<&Place>) {
        let Some(online) = self.bypass.known.kept().players.get(player) else {
            return;
        };
        let own = &online.own.passed;
        let wanted = at.map(|place| {
            self.bypass.worlds.look(|view| {
                let Some(world) = view.world(key(place.world)) else {
                    return passing::Inside::default();
                };
                let block = place.block;
                let acting = Acting::player(player, &self.bypass.known);
                let is_held_up = || self.bypass.is_held_up(player, world);
                passing::inside(&At { world, block }, &acting, is_held_up)
            })
        });
        let wanted = wanted.unwrap_or_default();
        lock(&own.timers).hold(wanted.timers, self.passing.now());
        let begins = !wanted.repeats.is_empty();
        *lock(&own.repeats) = wanted.repeats;
        if begins {
            // Notes when they come first, and runs what has become due outside.
            self.run_due(ctx, player);
        }
        let before = std::mem::take(&mut *lock(&own.sounds));
        let (mut playing, over): (Vec<_>, Vec<_>) = before
            .into_iter()
            .partition(|one| wanted.sounds.contains(&one.entry));
        for one in over {
            one.stop(player);
        }
        for entry in wanted.sounds {
            if !playing.iter().any(|one| one.entry == entry) {
                playing.extend(Playing::start(ctx, player, entry));
            }
        }
        *lock(&own.sounds) = playing;
    }

    /// Runs the commands of a player that are due. Comes once per second.
    pub(crate) fn run_due(&self, ctx: &Ctx<'_>, player: u128) {
        let Some(online) = self.bypass.known.kept().players.get(player) else {
            return;
        };
        let (own, now) = (&online.own.passed, self.passing.now());
        let mut due = lock(&own.timers).due(now);
        let repeats = lock(&own.repeats).clone();
        if !repeats.is_empty() {
            let mut all = lock(&self.passing.0.repeats);
            let repeats = repeats.into_iter();
            due.extend(repeats.filter(|entry| all.is_due(player, entry, now)));
        }
        if due.is_empty() {
            return;
        }
        // Nothing comes to the dead.
        let health = ctx.player(Uuid::from_u128(player)).health();
        if health.is_ok_and(|health| health <= 0.0) {
            return;
        }
        for (_, line) in due.iter().filter_map(|entry| repeat(entry)) {
            run(&passing::fill(line, online.name(), player));
        }
    }
}

/// Removes the ender pearls of a player from a world.
fn remove_pearls(ctx: &Ctx<'_>, world: WorldHandle, player: u128) {
    let is_own = |pearl| {
        let data = raw::entities::nbt_bytes(ctx, pearl).ok()?;
        let data = Compound::from_bytes(&data).ok()?;
        Some(data.get("Owner")?.as_uuid()?.to_u128() == player)
    };
    let pearls = Key::of(PEARL).and_then(|kind| everything(ctx, world, kind.raw()));
    let pearls = pearls.unwrap_or_else(|error| {
        debug!("ender pearls stay: {error}");
        Vec::new()
    });
    for (pearl, _) in pearls {
        if is_own(pearl) == Some(true) {
            // Fails only for one that is gone already.
            let _ = ctx.entity(pearl).remove();
        }
    }
}

/// Lets a player run commands, each no matter how the one before has ended.
fn run_as(player: u128, lines: Vec<String>) {
    let uuid = Uuid::from_u128(player);
    let started = run_on(Owner::of_entity(uuid), 0, move |ctx| {
        for line in &lines {
            // The one before can have taken them to another world.
            let done = ctx.entity(uuid).location().and_then(|at| {
                let world = ctx.world(at.world);
                world.run_command(Sender::Player(uuid), line)
            });
            if let Err(error) = done {
                debug!("a player does not run {line:?}: {error}");
            }
        }
        Ok(())
    });
    if let Err(error) = started {
        trouble::note("running the commands of a region", &error);
        error!("a player does not run the commands of a region: {error}");
    }
}

impl Playing {
    fn start(ctx: &Ctx<'_>, player: u128, entry: Arc<str>) -> Option<Self> {
        let sound = Sound::parse(&entry)?;
        let uuid = Uuid::from_u128(player);
        play(ctx, uuid, &sound);
        let again = sound.every.map(|ticks| -> Result<TaskId> {
            let sound = sound.clone();
            let ticks = ticks.into();
            every(Owner::of_entity(uuid), ticks, ticks, move |ctx| {
                play(ctx, uuid, &sound);
                Ok(())
            })
        });
        let again = again.transpose().unwrap_or_else(|error| {
            trouble::note("repeating a sound", &error);
            error!("the sound {} is played only once: {error}", sound.name);
            None
        });
        Some(Self {
            entry,
            sound,
            again,
        })
    }

    fn stop(self, player: u128) {
        if let Some(again) = self.again {
            // It can have ended with the player.
            let _ = again.cancel();
        }
        let player = Player::new(Uuid::from_u128(player));
        // Whoever has left hears nothing anyway.
        let _ = player.stop_sound(&self.sound.name, self.sound.source);
    }
}
