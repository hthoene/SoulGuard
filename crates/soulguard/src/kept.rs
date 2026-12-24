//! Keeps the chunks loaded that the flag `chunk-unload` is about.
//!
//! [`Chunks::follow`] hears of every new state of the worlds. Where regions with the flag have
//! changed, a background thread looks which chunks they have now, and the world sets the tickets
//! that differ, some in each tick. The server drops them by itself with the world or the plugin.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use soulguard_commands::not_kept;
use soulguard_core::flag::CHUNK_UNLOAD;
use soulguard_core::kept::{Kept, Refused};
use soulguard_core::set::RegionSet;
use soulguard_core::view::{View, World, WorldKey};
use soulkit::message::Message;
use soulkit::pos::ChunkPos;
use soulkit_server::sdk::scheduler::{run_async, run_on};
use soulkit_server::sdk::{Ctx, Owner, Result, error, raw};
use soulkit_server::trouble;

use crate::worlds::{Worlds, handle};

/// Tickets that are set or taken back in one tick.
const PER_TICK: usize = 256;

/// The chunks of all worlds that are kept, or were. Copies share them.
#[derive(Clone, Debug, Default)]
pub struct Chunks(Arc<Mutex<HashMap<WorldKey, Held>>>);

/// What is kept in a world.
#[derive(Debug)]
struct Held {
    name: Arc<str>,
    /// The regions as they were last seen; none if none of them has the flag.
    regions: RegionSet,
    /// The setting `max-kept-chunks`.
    most: u32,
    /// Whether a background thread will look at them.
    is_due: bool,
    tickets: HashSet<ChunkPos>,
    /// What is still to be set or taken back, the next one last.
    left: Vec<(ChunkPos, bool)>,
    /// What the console knows not to be kept.
    told: (Vec<Refused>, bool),
}

impl Chunks {
    /// Belongs behind each change of the state.
    pub fn follow(&self, view: &View, worlds: &Worlds) {
        let is_used = |world: &World| world.used().has(CHUNK_UNLOAD);
        let mut due = Vec::new();
        let mut all = self.lock();
        if all.is_empty() && !view.worlds().any(is_used) {
            return;
        }
        all.retain(|key, _| view.world(*key).is_some());
        for world in view.worlds() {
            let regions = if is_used(world) {
                world.regions.clone()
            } else if all.contains_key(&world.key) {
                RegionSet::default()
            } else {
                continue;
            };
            let most = world.settings.extra_flags.max_kept_chunks;
            let held = all.entry(world.key).or_insert_with(|| Held {
                name: Arc::clone(&world.name),
                regions: RegionSet::default(),
                most,
                is_due: false,
                tickets: HashSet::new(),
                left: Vec::new(),
                told: Default::default(),
            });
            if held.regions.is_same(&regions) && held.most == most {
                continue;
            }
            held.regions = regions;
            held.most = most;
            if !std::mem::replace(&mut held.is_due, true) {
                due.push(world.key);
            }
        }
        drop(all);
        for world in due {
            let (chunks, worlds) = (self.clone(), worlds.clone());
            // Fails only when the server stops.
            let _ = run_async(move || chunks.look(world, &worlds));
        }
    }

    /// Finds out which chunks a world is to keep now.
    fn look(&self, world: WorldKey, worlds: &Worlds) {
        let seen = self.lock().get_mut(&world).map(|held| {
            held.is_due = false;
            (held.regions.clone(), held.most)
        });
        let Some((regions, most)) = seen else {
            return;
        };
        let kept = Kept::of(&regions, most);
        let mut all = self.lock();
        let Some(held) = all.get_mut(&world) else {
            return;
        };
        if !held.regions.is_same(&regions) || held.most != most {
            // Somebody else looks at what is newer.
            return;
        }
        held.want(&kept.chunks);
        let name = Arc::clone(&held.name);
        let now = (kept.refused.clone(), kept.is_global);
        let before = std::mem::replace(&mut held.told, now);
        drop(all);
        if kept.is_global && !before.1 {
            worlds.warn_of_regions(&name, Message::new("region.flag.kept-global"));
        }
        if kept.refused != before.0
            && let Some(what) = not_kept(&kept, most)
        {
            worlds.warn_of_regions(&name, what);
        }
        self.settle_in(world, 0);
    }

    /// Lets the world set what is left, after so many ticks.
    fn settle_in(&self, world: WorldKey, ticks: u64) {
        let chunks = self.clone();
        // Fails only when the server stops or the world is gone.
        let _ = run_on(Owner::World(handle(world)), ticks, move |ctx| {
            chunks.settle(ctx, world);
            Ok(())
        });
    }

    fn settle(&self, ctx: &Ctx<'_>, world: WorldKey) {
        let (next, has_more) = {
            let mut all = self.lock();
            let Some(held) = all.get_mut(&world) else {
                return;
            };
            let next = held.next();
            let has_more = !held.left.is_empty();
            if held.regions.is_empty() && held.tickets.is_empty() && !held.is_due {
                all.remove(&world);
            }
            (next, has_more)
        };
        for (at, &(chunk, is_held)) in next.iter().enumerate() {
            if let Err(failed) = set(ctx, world, chunk, is_held) {
                trouble::note("keeping chunks", &failed);
                error!("chunk-unload: the server does not keep more chunks: {failed}");
                if let Some(held) = self.lock().get_mut(&world) {
                    held.forget(&next[at..]);
                }
                return;
            }
        }
        if has_more {
            self.settle_in(world, 1);
        }
    }

    /// What is behind the lock is whole at any time.
    fn lock(&self) -> MutexGuard<'_, HashMap<WorldKey, Held>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn set(ctx: &Ctx<'_>, world: WorldKey, chunk: ChunkPos, is_held: bool) -> Result<()> {
    raw::chunks::set_ticket(ctx, handle(world), chunk.x, chunk.z, is_held)
}

impl Held {
    /// These chunks are to be kept, and no others.
    fn want(&mut self, chunks: &HashSet<ChunkPos>) {
        let new = chunks.difference(&self.tickets).map(|&chunk| (chunk, true));
        let old = self.tickets.difference(chunks).map(|&chunk| (chunk, false));
        // What goes is last and so comes first: a WASM plugin may hold only so many.
        self.left = new.chain(old).collect();
    }

    /// Takes out what this tick does.
    fn next(&mut self) -> Vec<(ChunkPos, bool)> {
        let next = self
            .left
            .split_off(self.left.len().saturating_sub(PER_TICK));
        for &(chunk, is_held) in &next {
            if is_held {
                self.tickets.insert(chunk);
            } else {
                self.tickets.remove(&chunk);
            }
        }
        // The last one was to be the first.
        next.into_iter().rev().collect()
    }

    /// These were not set after all, and nor will the rest be until something changes.
    fn forget(&mut self, failed: &[(ChunkPos, bool)]) {
        for (chunk, _) in failed {
            self.tickets.remove(chunk);
        }
        self.left.clear();
    }
}
