//! The single values of a region as other plugins see them, and their versions.

use std::collections::BTreeMap;

use soulguard_api::{Part, Person, Shape, Version, Versions};
use soulguard_commands::value;
use soulguard_core::flag::Flag;
use soulguard_core::region::{self, People, Region};
use soulguard_core::set::{RegionNo, RegionSet};
use soulkit::selection::Selection;
use soulkit_api::Value as _;
use soulkit_server::api::{self, version};
use soulkit_server::sdk::Uuid;
use soulkit_server::sdk::calls::Data;

/// A value of a region that has a version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Area,
    Priority,
    Parent,
    Owners,
    Members,
    /// All flags together.
    Flags,
    /// All groups together.
    Groups,
    Flag(Flag),
    Group(Flag),
}

impl Field {
    /// The values on the page of a region that are others when this one is.
    pub fn paths(self) -> Vec<String> {
        let own = |path: &str| vec![path.to_owned()];
        match self {
            Self::Area => ["area", "size"].map(str::to_owned).into(),
            Self::Priority => own("priority"),
            Self::Parent => own("parent"),
            Self::Owners => own("owners"),
            Self::Members => own("members"),
            Self::Flags | Self::Groups => Vec::new(),
            Self::Flag(flag) => vec![format!("flags.{flag}"), "flag-count".to_owned()],
            Self::Group(flag) => vec![format!("groups.{flag}")],
        }
    }
}

/// What every region has.
pub const PARTS: [(&str, Field, Part); 7] = [
    ("area", Field::Area, Part::Area),
    ("priority", Field::Priority, Part::Priority),
    ("parent", Field::Parent, Part::Parent),
    ("owners", Field::Owners, Part::Owners),
    ("members", Field::Members, Part::Members),
    ("flags", Field::Flags, Part::Flags),
    ("groups", Field::Groups, Part::Flags),
];

/// The regions of a world at one moment, with its name and its id.
#[derive(Clone, Copy, Debug)]
pub struct Values<'a> {
    pub regions: &'a RegionSet,
    pub name: &'a str,
    pub id: &'a str,
}

impl<'a> Values<'a> {
    pub const fn of(regions: &'a RegionSet, name: &'a str, id: &'a str) -> Self {
        Self { regions, name, id }
    }

    /// `None` if the region or the value is not there.
    pub fn get(&self, number: Option<RegionNo>, field: Field) -> Option<Data> {
        let number = number?;
        let region = self.regions.get(number)?;
        Some(match field {
            Field::Area => self.area(region)?.into_data(),
            Field::Priority => region.priority.into_data(),
            Field::Parent => self.parent(number)?.into_data(),
            Field::Owners => people(&region.owners).into_data(),
            Field::Members => people(&region.members).into_data(),
            Field::Flags => self.flags(region).into_data(),
            Field::Groups => groups(region).into_data(),
            Field::Flag(flag) => value::text(&region.flags.get(flag)?, self.name).into_data(),
            Field::Group(flag) => region.flags.own_group(flag)?.name().to_owned().into_data(),
        })
    }

    pub fn version(&self, number: Option<RegionNo>, field: Field) -> Version {
        version(self.get(number, field).as_ref())
    }

    /// The versions of these parts, and of each flag and group if `flags` is one of them.
    pub fn versions(&self, number: Option<RegionNo>, wants: impl Fn(Part) -> bool) -> Versions {
        let mut versions = Versions::new();
        for (name, field, part) in PARTS {
            if !wants(part) {
                continue;
            }
            let all = self.get(number, field);
            versions.insert(name.to_owned(), version(all.as_ref()));
            if let (Field::Flags | Field::Groups, Some(Data::Fields(all))) = (field, all) {
                let each = all.iter();
                let each = each.map(|(one, value)| (format!("{name}.{one}"), version(Some(value))));
                versions.extend(each);
            }
        }
        versions
    }

    pub fn area(&self, region: &Region) -> Option<Shape> {
        match region.shape.selection(self.id)? {
            Selection::Area { area, .. } => Some(api::shape(self.id, &area)),
            Selection::Other(_) => None,
        }
    }

    pub fn parent(&self, number: RegionNo) -> Option<String> {
        let parent = self.regions.get(self.regions.parent(number)?)?;
        Some(parent.id.as_str().to_owned())
    }

    /// Each with its value as players type it.
    pub fn flags(&self, region: &Region) -> BTreeMap<String, String> {
        let flags = &region.flags;
        let values = flags.all().iter().filter_map(|flag| {
            let value = value::text(&flags.get(flag)?, self.name);
            Some((flag.name().to_owned(), value))
        });
        values.collect()
    }
}

pub fn groups(region: &Region) -> BTreeMap<String, String> {
    let flags = &region.flags;
    let groups = flags.told().iter().filter_map(|flag| {
        let group = flags.own_group(flag)?;
        Some((flag.name().to_owned(), group.name().to_owned()))
    });
    groups.collect()
}

pub fn people(people: &People) -> Vec<Person> {
    let each = people.iter().map(|person| match person {
        region::Person::Player(player) => Person::Player(Uuid::from_u128(player)),
        region::Person::Name(name) => Person::Name(name.to_string()),
        region::Person::Group(group) => Person::Group(group.to_string()),
    });
    each.collect()
}
