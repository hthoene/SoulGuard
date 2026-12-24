//! SoulGuard's own events, which any plugin can hear by name.
//!
//! Changes of regions and refused hits are rare and always told. Players are followed for others
//! only while somebody listens.

use soulguard_core::decide::Why;
use soulguard_core::outside::{
    CROSS, CROSSED, PVP, REGION, all_regions, crossing, one_region, pvp,
};
use soulguard_core::rule::movement::At;
use soulguard_core::set::RegionSet;
use soulguard_core::view::{View, WorldKey};
use soulkit_protect::{Subject, What};
use soulkit_protect_server::Refusal;
use soulkit_protect_server::movement::{Place, Step, Way};
use soulkit_server::sdk::{
    Concurrent, ConcurrentPlugin, Ctx, Load, Owner, Result, World, WorldHandle, error,
    has_handlers, scheduler,
};
use soulkit_server::worlds;

use crate::worlds::{handle, key};

/// So many regions are told one by one after a change. If it is more, one event stands for all of
/// them, so that a change of the whole world does not hold up a tick.
const TOLD: usize = 100;

/// The server's numbers for the events.
#[derive(Clone, Copy, Debug)]
pub struct Events {
    region: u32,
    cross: u32,
    crossed: u32,
    pvp: u32,
}

/// The id of a world, as other plugins know it.
fn id(world: WorldHandle) -> Option<String> {
    Some(worlds::name(World(world))?.id)
}

impl Events {
    /// Belongs into `load`.
    pub fn new<P: ConcurrentPlugin>(load: &mut Load<P, Concurrent>) -> Result<Self> {
        Ok(Self {
            region: load.event_kind(REGION)?,
            cross: load.event_kind(CROSS)?,
            crossed: load.event_kind(CROSSED)?,
            pvp: load.event_kind(PVP)?,
        })
    }

    /// Tells what is different in the regions of a world, a moment later: `by` this plugin, if it was
    /// one.
    pub fn changed(self, world: WorldKey, old: &RegionSet, new: &RegionSet, by: Option<&str>) {
        let Some(id) = id(handle(world)) else {
            return;
        };
        let texts = match old.changes(new, TOLD) {
            Some(changes) => {
                let texts = changes.into_iter();
                texts
                    .filter_map(|change| one_region(&id, change, (old, new), by))
                    .collect()
            }
            None => vec![all_regions(&id, by)],
        };
        self.tell(texts);
    }

    /// Tells that all regions of a world were read.
    pub fn read(self, world: WorldKey) {
        if let Some(id) = id(handle(world)) {
            self.tell(vec![all_regions(&id, None)]);
        }
    }

    fn tell(self, texts: Vec<String>) {
        if texts.is_empty() {
            return;
        }
        let told = scheduler::run_on(Owner::Global, 0, move |ctx| {
            for text in &texts {
                ctx.fire(self.region, text.as_bytes())?;
            }
            Ok(())
        });
        if let Err(error) = told {
            error!("other plugins do not hear of changed regions: {error}");
        }
    }

    /// Whether another plugin hears who comes into regions and leaves them.
    pub fn has_listeners(self) -> bool {
        is_heard(self.cross) || is_heard(self.crossed)
    }

    /// Whether another plugin keeps the player from a step that leads into a region or out of one.
    pub fn is_kept_back(self, ctx: &Ctx<'_>, view: &View, player: u128, step: &Step) -> bool {
        if !is_heard(self.cross) {
            return false;
        }
        let text = step_text(view, player, step);
        // If it cannot be asked, there is nobody who refuses.
        text.is_some_and(|text| ctx.fire(self.cross, text.as_bytes()).unwrap_or(false))
    }

    /// Tells that the player has taken such a step.
    pub fn crossed(self, ctx: &Ctx<'_>, view: &View, player: u128, step: &Step) {
        if is_heard(self.crossed)
            && let Some(text) = step_text(view, player, step)
            && let Err(error) = ctx.fire(self.crossed, text.as_bytes())
        {
            error!("other plugins do not hear who enters and leaves regions: {error}");
        }
    }

    /// Whether another plugin lets a hit happen that a region refuses.
    pub fn is_let(self, ctx: &Ctx<'_>, view: &View, refusal: &Refusal<'_, Why>) -> bool {
        let region = match refusal.why {
            Why::Flag { region, .. } | Why::NotMember { region } => Some(region),
            // Nobody knows what is protected there.
            Why::Closed => return false,
            Why::Setting | Why::Outside | Why::Plugin => None,
        };
        let (Subject::Player(attacker), What::Being(victim), [at, ..]) =
            (refusal.case.subject, refusal.case.what, refusal.places)
        else {
            return false;
        };
        let (Some(id), Some(world)) = (id(refusal.world), view.world(key(refusal.world))) else {
            return false;
        };
        let text = pvp((attacker, victim.id), &id, *at, (&world.regions, region));
        ctx.fire(self.pvp, text.as_bytes()).unwrap_or(false)
    }
}

/// Whether another plugin has a handler for one of our events.
fn is_heard(kind: u32) -> bool {
    has_handlers(kind).unwrap_or(false)
}

/// `None` if the step leads into no region and out of none.
fn step_text(view: &View, player: u128, step: &Step) -> Option<String> {
    let at = |place: &Place| {
        let world = view.world(key(place.world))?;
        let block = place.block;
        Some((At { world, block }, id(place.world)?))
    };
    let way = match step.way {
        Way::Walk => "walk",
        Way::Ride => "ride",
        Way::Teleport(_) => "teleport",
        Way::Respawn => "respawn",
    };
    let (to, from) = (at(&step.to)?, step.from.as_ref().and_then(at));
    let from = from.as_ref().map(|(from, id)| (from, id.as_str()));
    crossing(player, way, from, (&to.0, &to.1))
}
