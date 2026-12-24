//! Old regions beside those of a world here.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use soulkit::message::Message;

use crate::flag::{Flag, Level, Note, Place, Value};
use crate::region::{Region, RegionId, Shape};
use crate::set::{Refused, RegionNo, RegionSet};

/// The beginning of the placeholder for the number of players in a region, at the add-on and here.
const PLAYERS_THERE: &str = "%wgefp_players_in_region_";
const PLAYERS_HERE: &str = "%soulguard_players_in_region_";

/// The regions of a world after an import.
#[derive(Clone, Debug)]
pub struct Merged {
    /// All of them.
    pub regions: RegionSet,
    /// How many are new.
    pub added: usize,
    /// How many were here already as they are in the old file.
    pub same: usize,
    /// What is not taken over or does nothing here.
    pub lost: Vec<Lost>,
}

impl Merged {
    /// Whether the old file has no regions.
    pub const fn is_nothing(&self) -> bool {
        self.added == 0 && self.same == 0 && self.lost.is_empty()
    }
}

/// Something of regions that is not taken over or does nothing here.
#[derive(Clone, Debug, PartialEq)]
pub struct Lost {
    /// The flag or entry; empty if it is the region itself.
    pub what: String,
    /// Why.
    pub why: Message,
    /// In which regions.
    pub regions: Vec<RegionId>,
}

/// Collects what is lost, the same of several regions together.
#[derive(Default)]
struct Losses(BTreeMap<(String, &'static str), Vec<RegionId>>);

impl Losses {
    fn add(&mut self, region: &Region, what: &str, why: &'static str) {
        let regions = self.0.entry((what.to_owned(), why)).or_default();
        // An entry with several wrong values is one.
        if regions.last() != Some(&region.id) {
            regions.push(region.id.clone());
        }
    }

    fn finish(self) -> Vec<Lost> {
        let losses = self.0.into_iter();
        let lost = losses.map(|((what, why), mut regions)| {
            regions.sort_unstable();
            Lost {
                what,
                why: Message::new(why),
                regions,
            }
        });
        lost.collect()
    }
}

/// Adds old regions to those that are here. None that is here changes. `world_of` answers what an
/// old world is called here; `None` if there is no such world.
pub(super) fn merge(
    here: &RegionSet,
    old: &RegionSet,
    world_of: &dyn Fn(&str) -> Option<Arc<str>>,
) -> Merged {
    let mut losses = Losses::default();
    let mut moved = HashMap::new();
    let mut differing = HashSet::new();
    let mut same = 0;
    // The original always writes a region for the whole world. One that says nothing is as good
    // as none.
    let nothing = Region::new(RegionId::global(), Shape::Nowhere);
    let old_regions = || old.iter().filter(|(_, region)| **region != nothing);
    for (number, region) in old_regions() {
        if let Some(region) = with_names(region, world_of, &mut losses) {
            moved.insert(number, region);
        }
        let region = moved.get(&number).unwrap_or(region);
        let Some(present) = here.find(&region.id) else {
            continue;
        };
        if here.get(present) == Some(region) && parent(here, present) == parent(old, number) {
            same += 1;
        } else {
            differing.insert(number);
            losses.add(region, "", "import.region.differs");
        }
    }
    let mut new = Vec::new();
    for (number, region) in old_regions() {
        if differing.contains(&number) {
            continue;
        }
        let region = moved.get(&number).unwrap_or(region);
        // It would get people and flags from a region that is another one than before.
        let mut line = old.line(number).map(|(above, _)| above);
        if here.find(&region.id).is_none() && line.any(|above| differing.contains(&above)) {
            losses.add(region, "", "import.region.other-parent");
            continue;
        }
        look_at(old, number, region, &mut losses);
        if here.find(&region.id).is_none() {
            new.push((region.clone(), parent(old, number).cloned()));
        }
    }
    let mut added = new.len();
    if added == 0 {
        return Merged {
            regions: here.clone(),
            added,
            same,
            lost: losses.finish(),
        };
    }
    // If all are new and stay as they are, there is nothing to build.
    let regions = if here.is_empty() && moved.is_empty() && added == old.len() {
        old.clone()
    } else {
        let present = here
            .stored()
            .map(|(region, parent)| (region.clone(), parent.cloned()));
        let (regions, refused) = RegionSet::build(present.chain(new));
        for (id, why) in refused {
            if why == Refused::TooMany {
                added -= 1;
                if let Some(region) = old.find(&id).and_then(|number| old.get(number)) {
                    losses.add(region, "", "import.region.too-many");
                }
            }
        }
        regions
    };
    Merged {
        regions,
        added,
        same,
        lost: losses.finish(),
    }
}

fn parent(regions: &RegionSet, number: RegionNo) -> Option<&RegionId> {
    let parent = regions.get(regions.parent(number)?)?;
    Some(&parent.id)
}

/// The region with the names worlds and placeholders have here in its values; `None` if they are
/// the same.
fn with_names(
    region: &Region,
    world_of: &dyn Fn(&str) -> Option<Arc<str>>,
    losses: &mut Losses,
) -> Option<Region> {
    let mut moved = None;
    for flag in region.flags.all().iter() {
        let value = match region.flags.value(flag) {
            Some(Value::Place(place)) => match world_of(&place.world) {
                None => {
                    losses.add(region, flag.name(), "import.region.no-world");
                    continue;
                }
                Some(world) if world == place.world => continue,
                Some(world) => Value::Place(Arc::new(Place {
                    world,
                    ..Place::clone(place)
                })),
            },
            Some(Value::Level(level)) => {
                let of = level.of.as_deref();
                let Some(name) = of.and_then(|of| of.strip_prefix(PLAYERS_THERE)) else {
                    continue;
                };
                Value::Level(Arc::new(Level {
                    of: Some(format!("{PLAYERS_HERE}{name}").into()),
                    ..Level::clone(level)
                }))
            }
            _ => continue,
        };
        let moved = moved.get_or_insert_with(|| region.clone());
        let is_set = moved.flags.set(flag, value);
        debug_assert!(is_set, "a value keeps its kind");
    }
    moved
}

/// Names what of a region does nothing here, or not what somebody may expect.
fn look_at(all: &RegionSet, number: RegionNo, region: &Region, losses: &mut Losses) {
    for entry in region.flags.unread() {
        let name = entry.key.strip_suffix("-group").unwrap_or(&entry.key);
        let is_known = Flag::find(&entry.key)
            .or_else(|| Flag::find(name))
            .or_else(|| Flag::renamed(name))
            .is_some();
        let why = if is_known {
            "import.region.flag-value"
        } else {
            "import.region.unknown-flag"
        };
        losses.add(region, &entry.key, why);
    }
    for entry in &region.unread {
        let why = match &*entry.key {
            "parent" => "import.region.no-parent",
            _ => "import.region.entry",
        };
        losses.add(region, &entry.key, why);
    }
    for flag in region.flags.all().iter() {
        // The add-on cuts a command at the commas in it and keeps the pieces.
        if let Some(Value::List(list)) = region.flags.value(flag)
            && flag.runs_commands()
            && list.iter().any(|entry| entry.starts_with("/\""))
        {
            losses.add(region, flag.name(), "import.region.cut-command");
        }
        if flag.note() == Some(Note::Waits) {
            losses.add(region, flag.name(), "import.region.waits");
        }
    }
    for (what, people) in [("owners", &region.owners), ("members", &region.members)] {
        if !people.names().is_empty() {
            losses.add(region, what, "import.region.names");
        }
    }
    let above = all.parent(number).and_then(|parent| all.get(parent));
    if above.is_some_and(|parent| parent.priority > region.priority) {
        losses.add(region, "priority", "import.region.below-parent");
    }
}
