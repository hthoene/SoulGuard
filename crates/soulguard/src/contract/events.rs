//! SoulGuard's own events, which any plugin can hear by name.
//!
//! Each has two forms: the lines made here, and fields under a second name, for plugins in Java and
//! other languages. Without a listener nothing is prepared for them, and players are followed for
//! others only while somebody hears who comes and goes.

use soulguard_api::{CROSS, CROSSED, Crossing, Fight, PVP, REGION, RegionChanged};
use soulguard_core::decide::Why;
use soulguard_core::outside::{all_regions, crossing, one_region, pvp};
use soulguard_core::rule::movement::At;
use soulguard_core::set::RegionSet;
use soulguard_core::view::{View, WorldKey};
use soulkit_protect::{Subject, What};
use soulkit_protect_server::Refusal;
use soulkit_protect_server::movement::{Place, Step, Way};
use soulkit_server::api::BothForms;
use soulkit_server::sdk::{Ctx, Result, World, WorldHandle};
use soulkit_server::worlds;

use crate::worlds::{handle, key};

/// So many regions are told one by one after a change. If it is more, one event stands for all of
/// them, so that a change of the whole world does not hold up a tick.
const TOLD: usize = 100;

/// The events as the server knows them.
#[derive(Clone, Copy, Debug)]
pub struct Events {
    region: BothForms<RegionChanged>,
    cross: BothForms<Crossing>,
    crossed: BothForms<Crossing>,
    pvp: BothForms<Fight>,
}

/// The id of a world, as other plugins know it.
fn id(world: WorldHandle) -> Option<String> {
    Some(worlds::name(World(world))?.id)
}

impl Events {
    /// Belongs into `load`.
    pub fn new() -> Result<Self> {
        Ok(Self {
            region: BothForms::new(&REGION)?,
            cross: BothForms::new(&CROSS)?,
            crossed: BothForms::new(&CROSSED)?,
            pvp: BothForms::new(&PVP)?,
        })
    }

    /// Tells what is different in the regions of a world, a moment later: `by` this plugin, if it was
    /// one.
    pub fn changed(self, world: WorldKey, old: &RegionSet, new: &RegionSet, by: Option<&str>) {
        if !self.region.is_heard() {
            return;
        }
        let Some(id) = id(handle(world)) else {
            return;
        };
        let texts = old.changes(new, TOLD).and_then(|changes| {
            let texts = changes.into_iter();
            let texts = texts.filter_map(|change| one_region(&id, change, (old, new), by));
            // The server takes no larger ones.
            let fits = |text: String| self.region.fits(&text).then_some(text);
            texts.map(fits).collect()
        });
        let texts: Vec<_> = texts.unwrap_or_else(|| vec![all_regions(&id, by)]);
        self.region.tell_soon(texts);
    }

    /// Tells that all regions of a world were read.
    pub fn read(self, world: WorldKey) {
        if self.region.is_heard()
            && let Some(id) = id(handle(world))
        {
            self.region.tell_soon(vec![all_regions(&id, None)]);
        }
    }

    /// Whether another plugin hears who comes into regions and leaves them.
    pub fn has_listeners(self) -> bool {
        self.cross.is_heard() || self.crossed.is_heard()
    }

    /// Whether another plugin keeps the player from a step that leads into a region or out of one.
    pub fn is_kept_back(self, ctx: &Ctx<'_>, view: &View, player: u128, step: &Step) -> bool {
        if !self.cross.is_heard() {
            return false;
        }
        let text = step_text(view, player, step);
        text.is_some_and(|text| self.cross.tell(ctx, &text))
    }

    /// Tells that the player has taken such a step.
    pub fn crossed(self, ctx: &Ctx<'_>, view: &View, player: u128, step: &Step) {
        if self.crossed.is_heard()
            && let Some(text) = step_text(view, player, step)
        {
            self.crossed.tell(ctx, &text);
        }
    }

    /// Whether another plugin lets a hit happen that a region refuses.
    pub fn is_let(self, ctx: &Ctx<'_>, view: &View, refusal: &Refusal<'_, Why>) -> bool {
        if !self.pvp.is_heard() {
            return false;
        }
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
        self.pvp.tell(ctx, &text)
    }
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
