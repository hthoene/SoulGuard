//! What `/stoplag` does as long as it holds: beings and lying items are removed, also as chunks
//! load, and neither fluids nor blocks react to anything.

use std::sync::{Arc, Mutex, PoisonError};

use soulguard_commands::cleared;
use soulguard_core::rule::halt::{THINGS, keeps_out, removes};
use soulkit::message::Message;
use soulkit_protect::catalog::Kind;
use soulkit_server::Reply;
use soulkit_server::sdk::abi::entities::EntityInfo;
use soulkit_server::sdk::abi::events::spawn_reason;
use soulkit_server::sdk::event::{
    BlockDestroy, BlockFluidFlow, BlockPhysics, EntitiesLoad, EntitySpawn, Event as _,
};
use soulkit_server::sdk::{Ctx, Key, Owner, Result, Uuid, Vec3, WorldHandle, raw, scheduler, warn};

use super::blocks::survives;
use super::{Handlers, Topic};
use crate::around::Around;
use crate::identity::Known;
use crate::plugin::SoulGuard;
use crate::worlds::handle;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<BlockPhysics>(Topic::Halt, |plugin, _, event| {
        if plugin.is_halted() {
            event.cancel();
        }
    })?;
    handlers.add::<BlockFluidFlow>(Topic::Halt, |plugin, _, event| {
        if plugin.is_halted() {
            event.cancel();
        }
    })?;
    // A torch whose wall is gone stays, as nothing else reacts either.
    handlers.add::<BlockDestroy>(Topic::Halt, |plugin, ctx, event| {
        if plugin.is_halted() && !survives(ctx, event.world(), event.pos(), event.old_state()) {
            event.cancel();
        }
    })?;
    handlers.add::<EntitySpawn>(Topic::Halt, |plugin, _, event| {
        // Whoever comes through a portal would be lost.
        let is_new = event.reason() != spawn_reason::DIMENSION_TRAVEL;
        if is_new
            && plugin.is_halted()
            && keeps_out(plugin.known.kept().catalog().harm(event.kind()))
        {
            event.cancel();
        }
    })?;
    handlers.add::<EntitiesLoad>(Topic::Halt, |plugin, ctx, event| {
        if !plugin.is_halted() {
            return;
        }
        let beings = event.entities().iter().copied();
        let beings = beings.filter_map(|one| Some((one, ctx.entity(one).kind().ok()?.raw())));
        remove(ctx, &plugin.known, &beings.collect::<Vec<_>>());
    })
}

impl SoulGuard {
    /// Handlers that rest are called all the same while others of their event are awake.
    fn is_halted(&self) -> bool {
        self.worlds.look(|view| view.is_halted)
    }
}

/// Removes those of these beings that `/stoplag` is about, given with their kinds. Answers how
/// many.
fn remove(ctx: &Ctx<'_>, known: &Known, all: &[(Uuid, u32)]) -> usize {
    let things = THINGS.map(|name| Key::of(name).map_or(0, Key::raw));
    let catalog = known.kept().catalog();
    let is_doomed = |&&(being, kind): &&(Uuid, u32)| {
        let is_tame = || ctx.entity(being).tamed().unwrap_or(false);
        catalog.kind(kind) != Kind::Player
            && removes(catalog.harm(kind), things.contains(&kind), is_tame)
    };
    let doomed: Vec<_> = all.iter().filter(is_doomed).collect();
    // Others may hear of the removal and ask the catalog as well.
    drop(catalog);
    let removed = doomed.into_iter().filter(|(being, _)| {
        // Fails only for one that is gone already.
        ctx.entity(*being).remove().is_ok()
    });
    removed.count()
}

/// Everything in a world, or everything of one type; 0 for any.
pub fn everything(ctx: &Ctx<'_>, world: WorldHandle, kind: u32) -> Result<Vec<(Uuid, u32)>> {
    let nobody = EntityInfo {
        uuid: Uuid::NIL,
        pos: Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        yaw: 0.0,
        pitch: 0.0,
        kind: 0,
    };
    let mut found = vec![nobody; 1024];
    loop {
        let count = raw::entities::all_into(ctx, world, kind, &mut found)? as usize;
        if count <= found.len() {
            let found = found.iter().take(count);
            return Ok(found.map(|one| (one.uuid, one.kind)).collect());
        }
        found.resize(count, nobody);
    }
}

/// Collects what was removed where, and answers as soon as all worlds are done.
struct Cleared {
    /// What stands in front of it in the answer.
    lines: Vec<Message>,
    counts: Mutex<Vec<(Arc<str>, usize)>>,
    reply: Reply,
}

impl Drop for Cleared {
    fn drop(&mut self) {
        let counts = self
            .counts
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        counts.sort();
        let mut lines = std::mem::take(&mut self.lines);
        lines.extend(
            counts
                .iter()
                .filter_map(|(world, count)| cleared(world, *count)),
        );
        self.reply.send(lines);
    }
}

impl Around {
    /// Removes everything `/stoplag` is about from all worlds, each while nothing else happens
    /// there, and answers with `lines` and how much it was.
    pub fn clear(&self, lines: Vec<Message>, reply: Reply) -> Result<()> {
        let cleared = Arc::new(Cleared {
            lines,
            counts: Mutex::default(),
            reply,
        });
        for world in self.worlds.view().worlds() {
            let (name, world) = (Arc::clone(&world.name), handle(world.key));
            let (cleared, known) = (Arc::clone(&cleared), self.known.clone());
            scheduler::run_on(Owner::World(world), 0, move |ctx| {
                match everything(ctx, world, 0) {
                    Ok(all) => {
                        let count = remove(ctx, &known, &all);
                        let counts = cleared.counts.lock();
                        let mut counts = counts.unwrap_or_else(PoisonError::into_inner);
                        counts.push((name, count));
                    }
                    Err(error) => warn!("nothing was removed from {name}: {error}"),
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}
