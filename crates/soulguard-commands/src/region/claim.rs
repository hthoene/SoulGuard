//! `/rg claim`: a player makes a region of their own, within limits.

use std::collections::BTreeSet;
use std::sync::Arc;

use soulguard_core::decide::{Acting, Identity};
use soulguard_core::flag::Standing;
use soulguard_core::region::{People, Person, Region, RegionId, Shape};
use soulguard_core::set::{RegionNo, RegionSet};
use soulguard_core::settings::Regions;
use soulkit::arguments;
use soulkit::command::{Outcome, Required};
use soulkit::message::Message;

use super::REGION;
use super::area;
use super::kind::New;
use super::people;
use crate::seen::refused;
use crate::{Command, Effect, SoulGuard, access, look};

/// Claims of any size and number.
pub(super) const UNLIMITED: &str = "soulguard.region.unlimited";

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(New),
    }
}

pub const COMMAND: Command = Command::new(&["claim"], "soulguard.region.claim", |given, call| {
    let input = Input::read(given)?;
    let player = call.player()?;
    let world = access::world(call, None)?;
    let shape = area::selected(call, world.key)?;
    let server = &call.own().server;
    let settings = &world.settings.regions;
    let claim = Claim {
        player,
        known: Asked::new(
            &world.regions,
            |name| server.is_named(player, name),
            |group| server.is_in_group(player, group),
        ),
        limit: (!access::holds(call.caller(), UNLIMITED)).then(|| Limit {
            count: settings.max_region_count(|group| server.is_in_group(player, group)),
            is_too_large: shape.is_larger_than(settings.max_claim_volume.into()),
        }),
        settings,
    };
    let mut region = Region::new(input.id, shape);
    people::add(&mut region.owners, Person::Player(player))?;
    let (id, shape) = (region.id.clone(), region.shape.clone());
    // Everything is looked at together with the change, so of two claims at the same moment the
    // second one sees the first.
    let mut is_without_parent = false;
    call.own()
        .change(world.key, |regions| {
            claim.check(regions, &region)?;
            let number = regions
                .insert(region)
                .map_err(|why| refused(why, id.as_str()))?;
            claim
                .give_parent(regions, number)
                .inspect_err(|_| is_without_parent = true)
        })
        .inspect_err(|_| {
            if is_without_parent {
                let parent = settings.set_parent_on_claim.as_str();
                let what = Message::new("region.claim.parent-missing");
                server.warn(what.arg(&*world.name).arg(parent));
            }
        })?;
    let line = Message::new("region.claim.done")
        .arg(look::said(id.as_str()))
        .arg(area::size(&shape));
    let lines = vec![line];
    Ok(match shape.bounds() {
        Some(area) => Outcome::Own(Effect::AtSpawn {
            world: world.key,
            area,
            lines,
        }),
        None => lines.into(),
    })
})
.within(&REGION)
.text("region.claim")
.takes(Input::PARAMS);

/// Somebody who wants a region.
struct Claim<'a> {
    player: u128,
    known: Asked,
    /// `None` for those without limits.
    limit: Option<Limit>,
    settings: &'a Regions,
}

struct Limit {
    /// So many regions a player may own.
    count: u32,
    is_too_large: bool,
}

impl Claim<'_> {
    /// Whether the player may have this region. Asks nobody but the regions.
    fn check(&self, regions: &RegionSet, wanted: &Region) -> Result<(), Message> {
        if let Some(taken) = regions.find(&wanted.id).and_then(|n| regions.get(n)) {
            return Err(Message::new("region.claim.exists").arg(look::said(taken.id.as_str())));
        }
        let acting = Acting::player(self.player, &self.known);
        let owns = |number: RegionNo| acting.standing(regions, number) == Standing::Owner;
        if let Some(limit) = &self.limit {
            let most = usize::try_from(limit.count).unwrap_or(usize::MAX);
            if owns_all(regions, &acting, most) {
                return Err(Message::new("region.claim.too-many").arg(most));
            }
            if limit.is_too_large {
                let most = self.settings.max_claim_volume;
                return Err(Message::new("region.claim.too-large").arg(most));
            }
        }
        let mut touches_own = false;
        for number in touching(regions, &wanted.shape) {
            if !owns(number) {
                return Err(Message::new("region.claim.overlaps"));
            }
            touches_own = true;
        }
        if self.settings.claim_only_inside_existing_regions && !touches_own {
            return Err(Message::new("region.claim.outside"));
        }
        Ok(())
    }

    /// Gives a new region the parent all claimed ones get, if there is one.
    fn give_parent(&self, regions: &mut RegionSet, number: RegionNo) -> Result<(), Message> {
        let parent = self.settings.set_parent_on_claim.as_str();
        if parent.is_empty() {
            return Ok(());
        }
        let parent = RegionId::parse(parent).ok();
        let parent = parent.and_then(|parent| regions.find(&parent));
        let is_given = parent
            .filter(|&parent| parent != number)
            .is_some_and(|parent| regions.set_parent(number, Some(parent)).is_ok());
        let missing = || Message::new("region.claim.no-parent");
        is_given.then_some(()).ok_or_else(missing)
    }
}

/// Whether somebody owns as many regions as they can.
pub(super) fn owns_all(regions: &RegionSet, acting: &Acting<'_>, most: usize) -> bool {
    let own = regions.iter();
    let own = own.filter(|(number, _)| acting.standing(regions, *number) == Standing::Owner);
    own.take(most).count() == most
}

/// The regions with a block in this shape.
fn touching(regions: &RegionSet, shape: &Shape) -> Vec<RegionNo> {
    let near = shape.bounds().map(|area| regions.touching(&area));
    let mut near = near.unwrap_or_default();
    near.retain(|&number| {
        let other = regions.get(number);
        other.is_some_and(|other| other.shape.overlaps(shape))
    });
    near
}

/// Whether a player has the names and groups that own regions of a world. Asked beforehand,
/// because nobody may ask the server while regions change. One that has come since then counts as
/// somebody else's.
pub(super) struct Asked {
    names: BTreeSet<Arc<str>>,
    groups: BTreeSet<Arc<str>>,
}

impl Asked {
    pub(super) fn new(
        regions: &RegionSet,
        is_named: impl Fn(&str) -> bool,
        is_in_group: impl Fn(&str) -> bool,
    ) -> Self {
        let all = |of: fn(&People) -> &[Arc<str>]| {
            let owners = regions.iter().flat_map(move |(_, region)| of(&region.owners));
            owners.collect::<BTreeSet<_>>().into_iter()
        };
        let names = all(People::names).filter(|name| is_named(name));
        let groups = all(People::groups).filter(|group| is_in_group(group));
        Self {
            names: names.cloned().collect(),
            groups: groups.cloned().collect(),
        }
    }
}

impl Identity for Asked {
    fn is_named(&self, _: u128, name: &str) -> bool {
        self.names.contains(name)
    }

    fn is_in_group(&self, _: u128, group: &str) -> bool {
        self.groups.contains(group)
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Somebody;

    use crate::SoulGuard;
    use crate::testing::{Town, console, lines};

    /// Selects a box of ten blocks height and claims it.
    fn claim(town: &Town, who: &Somebody<SoulGuard>, id: &str, from: i32, to: i32) -> String {
        let area = format!("cuboid minecraft:overworld {from},0,{from} {to},9,{to}");
        town.select(Some(&area));
        lines(&format!("/rg claim {id}"), who).join("|")
    }

    fn anna(town: &Town) -> Somebody<SoulGuard> {
        town.anna().without("soulguard.region.unlimited")
    }

    #[test]
    fn the_player_owns_what_they_claim() {
        let town = Town::new();
        let answer = claim(&town, &anna(&town), "Home", 0, 9);
        assert_eq!(answer, "Home is your region now: 10 × 10 × 10 blocks, 1000 in all.");
        assert_eq!(town.show("home"), "Home 0,0,0 9,9,9 owners [1]");
        let again = claim(&town, &anna(&town), "HOME", 50, 59);
        assert_eq!(again, "There is a region Home already. Choose another name.");
        town.select(Some(""));
        let nothing = lines("/rg claim b", &anna(&town));
        assert_eq!(nothing, ["Nothing is selected. Select an area first."]);
        assert_eq!(lines("/rg claim b", &console()).len(), 1);
    }

    #[test]
    fn size_and_number_have_limits_for_most() {
        let town = Town::new();
        let too_large = "A claimed region can have 30000 blocks at most, and your selection has more.";
        // 55 * 55 * 10 are 30,250 blocks.
        assert_eq!(claim(&town, &anna(&town), "a", 0, 54), too_large);
        assert!(claim(&town, &town.anna(), "a", 0, 54).starts_with("a is your region"));
        town.settings(|settings| {
            let counts = &mut settings.regions.max_region_count_per_player;
            counts.insert("default".to_owned(), 2);
        });
        assert!(claim(&town, &anna(&town), "b", 100, 101).starts_with("b is your region"));
        assert_eq!(
            claim(&town, &anna(&town), "c", 200, 201),
            "You own as many regions here as you can claim: 2."
        );
        assert!(claim(&town, &town.anna(), "c", 200, 201).starts_with("c is your region"));
    }

    #[test]
    fn regions_of_others_are_in_the_way() {
        let town = Town::new();
        town.region("inn", 0, 9);
        let overlaps = "Your selection overlaps a region that is not yours.";
        assert_eq!(claim(&town, &anna(&town), "a", 9, 12), overlaps);
        assert!(claim(&town, &anna(&town), "a", 10, 12).starts_with("a is your region"));
        // As an owner of the parent as well.
        lines("/rg define town -g", &town.anna());
        lines("/rg addowner town Anna", &town.anna());
        lines("/rg setparent inn town", &town.anna());
        assert!(claim(&town, &anna(&town), "b", 0, 3).starts_with("b is your region"));
        // Without a place nothing is in the way, nor is the whole world.
        lines("/rg addowner __global__ Ben", &town.anna());
        assert!(claim(&town, &anna(&town), "c", 50, 51).starts_with("c is your region"));
    }

    #[test]
    fn polygons_count_block_by_block() {
        let town = Town::new();
        town.select(Some("poly2d minecraft:overworld 0 9 0,0 8,0 0,8"));
        lines("/rg define theirs", &town.anna());
        town.select(Some("poly2d minecraft:overworld 0 9 8,8 8,1 1,8"));
        let answer = lines("/rg claim mine", &anna(&town));
        assert!(answer[0].starts_with("mine is your region"), "{answer:?}");
    }

    #[test]
    fn settings_ask_for_a_region_around_and_give_a_parent() {
        let town = Town::new();
        town.settings(|settings| settings.regions.claim_only_inside_existing_regions = true);
        assert_eq!(
            claim(&town, &anna(&town), "a", 20, 25),
            "You can only claim where you own a region already."
        );
        town.region("inn", 0, 9);
        lines("/rg addowner inn Anna", &town.anna());
        assert!(claim(&town, &anna(&town), "a", 5, 15).starts_with("a is your region"));

        town.settings(|settings| settings.regions.set_parent_on_claim = "claims".to_owned());
        let missing = "Nobody can claim here at the moment, because something is wrong with the settings. Tell an admin.";
        assert_eq!(claim(&town, &anna(&town), "b", 0, 3), missing);
        assert_eq!(town.show("b"), "none");
        assert_eq!(
            town.warnings(),
            ["Nobody can claim in world: regions.set-parent-on-claim names the region claims, which cannot be a parent there."]
        );
        lines("/rg define claims -g", &town.anna());
        assert!(claim(&town, &anna(&town), "b", 0, 3).starts_with("b is your region"));
        assert_eq!(town.show("b"), "b 0,0,0 3,9,3 parent claims owners [1]");
    }
}
