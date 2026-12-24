//! Who may come in besides what `entry` says: what only the server knows of a player, and the
//! places in regions that take only so many.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use soulguard_core::decide::{Acting, Why};
use soulguard_core::flag::{ENTRY_MIN_LEVEL, ENTRY_PERMISSION, Flag, Level, Value};
use soulguard_core::rule::entering::{self, Crowd, Guest, Limit, Now};
use soulguard_core::rule::movement::At;
use soulguard_core::set::RegionNo;
use soulguard_core::view::World;
use soulkit::message::Message;
use soulkit_protect_server::movement::{Place, Step, Way};
use soulkit_server::sdk::scheduler::run_on;
use soulkit_server::sdk::{Ctx, Owner, Player, Uuid, error};
use soulkit_server::{trouble, worlds};

use crate::bypass::Bypass;
use crate::contract::placeholders;
use crate::movement::{Movement, at};
use crate::worlds::key;

/// So long the answer of a placeholder counts, so that walking does not ask at every step.
const KEPT: Duration = Duration::from_secs(1);
/// So many placeholders without a number are named on the console.
const NAMED: usize = 1000;

/// What is kept for all players. Copies share it.
#[derive(Clone, Debug, Default)]
pub struct Entering(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    crowd: Mutex<Crowd>,
    /// The placeholders the console knows to say no number.
    silent: Mutex<HashSet<Arc<str>>>,
}

/// What placeholders have just said about a player online.
#[derive(Debug, Default)]
pub struct Numbers(Mutex<Vec<Said>>);

/// A placeholder, when it was asked and its number.
type Said = (Arc<str>, Instant, Option<i64>);

/// What is behind a lock is whole at any time.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Numbers {
    /// Asks again next time.
    pub fn forget(&self) {
        lock(&self.0).clear();
    }

    /// The number of a placeholder, asked with `ask` unless that was a moment ago.
    fn get(&self, of: &Arc<str>, now: Instant, ask: impl FnOnce() -> Option<i64>) -> Option<i64> {
        let is_new = |at: Instant| now.saturating_duration_since(at) < KEPT;
        let known = lock(&self.0)
            .iter()
            .find(|(name, at, _)| name == of && is_new(*at))
            .map(|(_, _, number)| *number);
        known.unwrap_or_else(|| {
            // Asks other plugins, so without the lock.
            let number = ask();
            let mut all = lock(&self.0);
            all.retain(|(name, at, _)| name != of && is_new(*at));
            all.push((Arc::clone(of), now, number));
            number
        })
    }
}

/// Somebody who wants to come into a region.
struct Somebody<'a> {
    bypass: &'a Bypass,
    entering: &'a Entering,
    /// `None` if another plugin only asks, from any thread.
    ctx: Option<&'a Ctx<'a>>,
    player: u128,
    world: &'a World,
}

impl Somebody<'_> {
    fn uuid(&self) -> Uuid {
        Uuid::from_u128(self.player)
    }

    /// The number a level is compared with; `None` if nobody knows it.
    fn number(&self, level: &Level) -> Option<i64> {
        let Some(of) = &level.of else {
            return self.ctx?.player(self.uuid()).xp_level().ok();
        };
        let ask = || {
            let text = placeholders::ask(self.bypass, self.uuid(), of)?;
            text.trim().parse().ok()
        };
        let online = self.bypass.known.kept().players.get(self.player);
        let number = match online {
            Some(online) => online.own.numbers.get(of, Instant::now(), ask),
            None => ask(),
        };
        if number.is_none() {
            self.tell_silent(of);
        }
        number
    }

    /// Names a placeholder that says no number, once.
    #[cold]
    fn tell_silent(&self, of: &Arc<str>) {
        let mut silent = lock(&self.entering.0.silent);
        let is_new = silent.len() < NAMED && silent.insert(Arc::clone(of));
        drop(silent);
        if is_new {
            let what = Message::new("store.no-number").arg(&**of);
            self.bypass.worlds.warn_of_regions(&self.world.name, what);
        }
    }
}

impl Guest for Somebody<'_> {
    fn is_at(&self, level: &Level, fits: fn(i64, i64) -> bool) -> bool {
        // The server says the level of experience only where the player ticks. The step itself
        // asks for it in any case.
        level.of.is_none() && self.ctx.is_none()
            || self
                .number(level)
                .is_some_and(|has| fits(has, level.number))
    }

    /// Asks as the server knows it: these permissions are not ours.
    fn has(&self, permission: &str) -> bool {
        let player = Player::new(self.uuid());
        player.has_permission(permission).unwrap_or(false)
    }
}

impl Movement {
    /// Whether level, permission and the number of players let somebody take this step. Whoever
    /// comes into a region with a limit has their place there from now on, so that two at once do
    /// not get the last one.
    pub fn admits(&self, ctx: &Ctx<'_>, player: u128, step: &Step) -> Result<(), Why> {
        self.admits_from(Some(ctx), player, step)
    }

    /// The same for another plugin that only asks whether somebody could come there.
    pub fn would_admit(&self, player: u128, to: Place) -> bool {
        let position = Player::new(Uuid::from_u128(player)).position().ok();
        let step = Step {
            from: position.map(|at| Place {
                world: at.world,
                block: worlds::block(at.pos),
            }),
            to,
            way: Way::Walk,
        };
        self.admits_from(None, player, &step).is_ok()
    }

    fn admits_from(&self, ctx: Option<&Ctx<'_>>, player: u128, step: &Step) -> Result<(), Why> {
        // Before the state, so that what is counted before a change counts as old.
        let change = self.bypass.worlds.changes();
        // For longer than a question, because other plugins are asked meanwhile.
        let view = self.bypass.worlds.view();
        let Some(to) = at(&view, &step.to) else {
            return Ok(());
        };
        let is_teleport = matches!(step.way, Way::Teleport(_));
        if is_teleport && !to.world.settings.use_player_teleports {
            return Ok(());
        }
        let acting = Acting::player(player, &self.bypass.known);
        let guest = Somebody {
            bypass: &self.bypass,
            entering: &self.entering,
            ctx,
            player,
            world: to.world,
        };
        let here = to.here();
        let is_full = || {
            let limit = Limit::at(&here, &to, &acting)?;
            let from = step.from.and_then(|from| at(&view, &from));
            if !limit.is_crossed(from.as_ref(), &to) {
                return None;
            }
            let now = Now {
                change,
                view: &view,
            };
            let mut crowd = lock(&self.entering.0.crowd);
            let has_room = crowd.has_room(now, player, to.world, &limit);
            if has_room && ctx.is_some() {
                crowd.put(now, player, Some((to.world.key, to.block)));
                drop(crowd);
                self.look_soon(player);
            }
            (!has_room).then(|| limit.why())
        };
        let refused = entering::admits(&here, &acting, &guest);
        match refused.err().or_else(is_full) {
            Some(why) if self.bypass.is_held_up(player, to.world) => Err(why),
            _ => Ok(()),
        }
    }

    /// Remembers where a player is, as far as a limit there needs it; `None`: they leave.
    pub fn is_there(&self, player: u128, at: Option<&Place>) {
        let change = self.bypass.worlds.changes();
        self.bypass.worlds.look(|view| {
            let at = at.map(|at| (key(at.world), at.block));
            lock(&self.entering.0.crowd).put(Now { change, view }, player, at);
        });
    }

    /// Another plugin can still refuse the step for which somebody has got a place in a region. So
    /// where they really are counts as soon as the step is over.
    fn look_soon(&self, player: u128) {
        let (of, uuid) = (self.clone(), Uuid::from_u128(player));
        let started = run_on(Owner::of_entity(uuid), 1, move |ctx| {
            // Whoever has left meanwhile is nowhere, and that is known already.
            if of.bypass.known.kept().players.is_online(player)
                && let Ok(at) = ctx.entity(uuid).location()
            {
                let block = worlds::block(at.pos);
                let world = at.world;
                of.is_there(player, Some(&Place { world, block }));
            }
            Ok(())
        });
        if let Err(error) = started {
            trouble::note("seeing who is inside a region", &error);
            error!("somebody can count as inside a region who is not: {error}");
        }
    }

    /// What is told to whoever may not come in because of one of these flags.
    pub fn wanted(
        &self,
        ctx: &Ctx<'_>,
        player: u128,
        to: &At<'_>,
        (flag, region): (Flag, RegionNo),
    ) -> Message {
        let set = &to.world.regions;
        let value = set.get(region).and_then(|region| region.flags.value(flag));
        match value {
            Some(Value::Level(level)) => {
                let guest = Somebody {
                    bypass: &self.bypass,
                    entering: &self.entering,
                    ctx: Some(ctx),
                    player,
                    world: to.world,
                };
                let Some(has) = guest.number(level) else {
                    return Message::new("refused.number.unknown");
                };
                let text = match (flag == ENTRY_MIN_LEVEL, level.of.is_none()) {
                    (true, true) => "refused.level.min",
                    (false, true) => "refused.level.max",
                    (true, false) => "refused.number.min",
                    (false, false) => "refused.number.max",
                };
                Message::new(text).arg(level.number).arg(has)
            }
            Some(Value::Text(node)) if flag == ENTRY_PERMISSION => {
                Message::new("refused.permission.lacks").arg(&**node)
            }
            Some(Value::Text(node)) => Message::new("refused.permission.has").arg(&**node),
            Some(Value::Whole(most)) => Message::new("refused.count").arg(*most),
            // The flag was changed in this moment.
            _ => Message::new("refused.entry"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_placeholder_is_asked_once_per_second() {
        let (numbers, start) = (Numbers::default(), Instant::now());
        let (one, other): (Arc<str>, Arc<str>) = ("%a_b%".into(), "%c_d%".into());
        let get = |of, ms, says| numbers.get(of, start + Duration::from_millis(ms), || says);
        assert_eq!(get(&one, 0, Some(1)), Some(1));
        assert_eq!(get(&other, 500, None), None);
        assert_eq!(
            (get(&one, 999, Some(2)), get(&other, 999, Some(9))),
            (Some(1), None)
        );
        assert_eq!(get(&one, 1000, Some(2)), Some(2));
        numbers.forget();
        assert_eq!(get(&one, 1000, Some(3)), Some(3));
        get(&other, 9000, None);
        assert_eq!(lock(&numbers.0).len(), 1);
    }
}
