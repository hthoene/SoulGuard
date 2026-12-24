//! Regions with everything they have.

use soulguard_api::{List, Page, Part, Person, Region, Which};
use soulguard_commands::value;
use soulguard_core::decide::{Acting, Identity};
use soulguard_core::flag::Standing;
use soulguard_core::region::{self, People, RegionId, Shape};
use soulguard_core::set::RegionNo;
use soulguard_core::view::World;
use soulkit::selection::Selection;
use soulkit_api::{Fault, Refused, Wrong};
use soulkit_server::api;
use soulkit_server::sdk::Uuid;

use super::change::shape;

/// How many regions a part has at most.
const MOST: u32 = 1000;

/// The region with this name.
pub fn one(world: &World, which: &Which) -> Result<Region, Fault> {
    let id = RegionId::parse(&which.name).ok();
    let number = id.and_then(|id| world.regions.find(&id));
    let told = number.and_then(|number| tell((world, &which.world), number, |_| true));
    told.ok_or_else(|| no_region(&which.name).into())
}

/// A part of the regions of a world.
pub fn some(world: &World, identity: &dyn Identity, list: &List) -> Result<Page<Region>, Fault> {
    let wrong = |field, what: &str| Fault::from(Wrong::new(what).within(field));
    if !(1..=MOST).contains(&list.count) {
        return Err(wrong("count", "it is from 1 to 1000"));
    }
    let count = usize::try_from(list.count).unwrap_or(usize::MAX);
    let after = list.after.as_deref().map(RegionId::parse).transpose();
    let after = after.map_err(|_| wrong("after", "this can be no name of a region"))?;
    let area = list.area.as_ref();
    let area = area.map(|area| shape(area, &list.world)).transpose();
    let area = area.map_err(|wrong| wrong.within("area"))?;
    let set = &world.regions;
    let near = area.as_ref().and_then(Shape::bounds);
    let near = near.map(|bounds| set.touching(&bounds));
    let owner = list
        .owner
        .map(|owner| Acting::player(owner.to_u128(), identity));
    let member = list
        .member
        .map(|member| Acting::player(member.to_u128(), identity));
    let is_wanted = |number, region: &region::Region| {
        area.as_ref().is_none_or(|area| region.shape.overlaps(area))
            && owner
                .as_ref()
                .is_none_or(|owner| owner.standing(set, number) == Standing::Owner)
            && member
                .as_ref()
                .is_none_or(|member| member.is_member(set, number))
    };
    // One more shows whether others follow.
    let numbers = set.next_by_name(after.as_ref(), count + 1, near.as_deref(), is_wanted);
    let has = |part| {
        let only = list.only.as_ref();
        only.is_none_or(|only| only.contains(&part))
    };
    let regions = numbers.into_iter();
    let regions = regions.filter_map(|number| tell((world, &list.world), number, has));
    Ok(Page::fill(regions, count, |region| region.name.clone()))
}

pub fn no_region(name: &str) -> Refused {
    Refused::not_found(&format!("region {name}"))
}

/// A region with those of its parts that somebody wants. `id` is that of the world.
fn tell(
    (world, id): (&World, &str),
    number: RegionNo,
    wants: impl Fn(Part) -> bool,
) -> Option<Region> {
    let set = &world.regions;
    let region = set.get(number)?;
    let mut told = Region::new(region.id.as_str().to_owned());
    if wants(Part::Area)
        && let Some(Selection::Area { area, .. }) = region.shape.selection(id)
    {
        told.area = Some(api::shape(id, &area));
    }
    if wants(Part::Priority) {
        told.priority = region.priority;
    }
    if wants(Part::Parent) {
        let parent = set.parent(number).and_then(|parent| set.get(parent));
        told.parent = parent.map(|parent| parent.id.as_str().to_owned());
    }
    if wants(Part::Owners) {
        told.owners = people(&region.owners);
    }
    if wants(Part::Members) {
        told.members = people(&region.members);
    }
    if wants(Part::Flags) {
        let flags = &region.flags;
        let name = |flag: soulguard_core::flag::Flag| flag.name().to_owned();
        let values = flags.all().iter();
        let values = values.filter_map(|flag| {
            let value = flags.get(flag)?;
            Some((name(flag), value::text(&value, &world.name)))
        });
        told.flags = values.collect();
        let groups = flags.told().iter();
        let groups = groups.filter_map(|flag| {
            let group = flags.own_group(flag)?;
            Some((name(flag), group.name().to_owned()))
        });
        told.groups = groups.collect();
    }
    Some(told)
}

fn people(people: &People) -> Vec<Person> {
    let each = people.iter().map(|person| match person {
        region::Person::Player(player) => Person::Player(Uuid::from_u128(player)),
        region::Person::Name(name) => Person::Name(name.to_string()),
        region::Person::Group(group) => Person::Group(group.to_string()),
    });
    each.collect()
}
