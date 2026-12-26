//! A region as the values of its page.

use std::collections::BTreeMap;

use soulguard_commands::value;
use soulguard_core::flag::{Flag, Value};
use soulguard_core::region::{People, Person, Region};
use soulguard_core::set::RegionNo;
use soulguard_core::view::World;
use soulkit::selection::Selection;
use soulkit_api::{Fields, Form, Unknown, Value as Sent, Wrong};
use soulkit_server::api;
use soulkit_server::sdk::Uuid;
use soulkit_server::sdk::calls::Data;

use crate::foreign::change::shape;

/// What follows from the rest of a region, and nobody changes.
pub const DERIVED: [&str; 4] = ["world", "size", "flag-count", "set-flags"];

/// What every region has or can have, besides its flags.
const PATHS: [&str; 5] = ["area", "priority", "parent", "owners", "members"];

/// The values of a region by their paths, each as `SoulGuard` itself writes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Object(pub BTreeMap<String, Data>);

impl Sent for Object {
    fn form() -> Form {
        BTreeMap::<String, Data>::form()
    }

    fn into_data(self) -> Data {
        Data::Fields(self.0)
    }

    fn read(data: &Data, unknown: Unknown) -> Result<Self, Wrong> {
        let mut values = BTreeMap::read(data, unknown)?;
        for (path, value) in &mut values {
            let tidy = match path.strip_prefix("flags.") {
                Some(flag) => Flag::find(flag).and_then(|flag| tidy(flag, value)),
                None if matches!(&**path, "owners" | "members") => {
                    Some(people(&persons(Some(value))))
                }
                None if path == "area" => tidy_area(value),
                None => None,
            };
            // What cannot be read is refused later, with the reason.
            if let Some(tidy) = tidy {
                *value = tidy;
            }
        }
        Ok(Self(values))
    }

    fn size(&self) -> usize {
        self.0.size()
    }
}

impl Fields for Object {}

/// A text; empty if it is none.
pub fn text(data: &Data) -> &str {
    match data {
        Data::Text(text) => text,
        _ => "",
    }
}

/// The value of a flag as somebody would type it.
pub fn typed(flag: Flag, data: &Data) -> String {
    match data {
        Data::Text(text) => text.clone(),
        Data::Bool(on) => on.to_string(),
        Data::Int(number) => number.to_string(),
        Data::Float(number) => number.to_string(),
        Data::List(all) => {
            // Only commands can have a comma in them, and stand in quotes then.
            let is_line = flag.runs_commands();
            let entry = |entry: &Data| match text(entry) {
                line if is_line && line.contains(',') => format!("\"{line}\""),
                other => other.to_owned(),
            };
            all.iter().map(entry).collect::<Vec<_>>().join(",")
        }
        _ => String::new(),
    }
}

/// A value in the form `SoulGuard` gives it, if it can be read.
fn tidy(flag: Flag, data: &Data) -> Option<Data> {
    let typed = typed(flag, data);
    let elsewhere = value::elsewhere(flag, &typed);
    let (world, place) = elsewhere.unwrap_or(("", &typed));
    let value = value::read(flag, place, world).ok()?;
    Some(sent(&value, ""))
}

/// An area with its corners in the order in which a region has them.
fn tidy_area(data: &Data) -> Option<Data> {
    let area = soulguard_api::Shape::read(data, Unknown::Skipped).ok()?;
    let world = area.world()?;
    let selection = shape(&area, world).ok()?.selection(world)?;
    area_text(world, &selection)
}

fn area_text(world: &str, selection: &Selection) -> Option<Data> {
    let Selection::Area { area, .. } = selection else {
        return None;
    };
    Some(api::shape(world, area).to_string().into())
}

/// The value of a flag of a region in `world`.
fn sent(value: &Value, world: &str) -> Data {
    match value {
        Value::Switch(on) => (*on).into(),
        Value::Whole(number) => (*number).into(),
        Value::Decimal(number) => (*number).into(),
        Value::List(list) => Data::List(list.iter().map(|entry| (&**entry).into()).collect()),
        value => value::text(value, world).into(),
    }
}

/// A player as a panel names one.
pub fn uuid(player: u128) -> String {
    match Uuid::from_u128(player).into() {
        Data::Text(uuid) => uuid,
        _ => String::new(),
    }
}

fn people(people: &People) -> Data {
    let name = |person| match person {
        Person::Player(player) => uuid(player),
        Person::Name(name) => format!("n:{name}"),
        Person::Group(group) => format!("g:{group}"),
    };
    Data::List(people.iter().map(|person| name(person).into()).collect())
}

/// The people in a list. How they are written and how many there are is checked by its shape.
pub fn persons(list: Option<&Data>) -> People {
    let mut people = People::default();
    let Some(Data::List(all)) = list else {
        return people;
    };
    for one in all {
        let person = match text(one).split_once(':') {
            Some(("g", group)) => Some(Person::Group(group.trim().to_lowercase().into())),
            Some(("n", name)) => Some(Person::Name(name.trim().to_lowercase().into())),
            _ => one
                .to::<Uuid>()
                .ok()
                .map(|player| Person::Player(player.to_u128())),
        };
        if let Some(person) = person {
            // The shape lets no more through.
            let _ = people.add(person);
        }
    }
    people
}

/// A region where it is.
#[derive(Clone, Copy, Debug)]
pub struct Spot<'a> {
    /// The id of its world.
    pub id: &'a str,
    /// Its world.
    pub world: &'a World,
    /// The region.
    pub region: &'a Region,
    /// `None` if it stands for a region nobody has made yet.
    pub number: Option<RegionNo>,
}

impl Spot<'_> {
    /// What it is called on the page.
    pub fn name(&self) -> String {
        super::name(self.id, &self.region.id)
    }

    /// One of its values.
    pub fn value(&self, path: &str) -> Option<Data> {
        let region = self.region;
        match path {
            "world" => Some(self.id.into()),
            "area" => area_text(self.id, &region.shape.selection(self.id)?),
            "size" => {
                let blocks = region.shape.bounds()?.volume();
                Some(Data::Int(i64::try_from(blocks).unwrap_or(i64::MAX)))
            }
            "flag-count" => {
                let count = region.flags.all().iter().count();
                Some(Data::Int(i64::try_from(count).unwrap_or(i64::MAX)))
            }
            "set-flags" => {
                let flags = region.flags.all().iter();
                Some(Data::List(flags.map(|flag| flag.name().into()).collect()))
            }
            "priority" => Some(region.priority.into()),
            "parent" => {
                let regions = &self.world.regions;
                let parent = regions.get(regions.parent(self.number?)?)?;
                Some(parent.id.as_str().into())
            }
            "owners" => Some(people(&region.owners)),
            "members" => Some(people(&region.members)),
            _ => {
                let (kind, flag) = path.split_once('.')?;
                let flag = Flag::find(flag)?;
                match kind {
                    "flags" => Some(sent(&region.flags.get(flag)?, &self.world.name)),
                    _ => Some(region.flags.own_group(flag)?.name().into()),
                }
            }
        }
    }
}

/// All values of a region.
pub fn read(spot: &Spot<'_>) -> Object {
    let values = PATHS.iter().map(|path| (*path).to_owned());
    let flags = spot.region.flags.told();
    let flags = flags
        .iter()
        .flat_map(|flag| [format!("flags.{flag}"), format!("groups.{flag}")]);
    let values = values.chain(flags);
    let values = values.filter_map(|path| Some((path.clone(), spot.value(&path)?)));
    Object(values.collect())
}
