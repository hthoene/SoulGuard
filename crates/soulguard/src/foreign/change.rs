//! Making, changing and removing regions: from what another plugin sends to what the core does, and
//! back to why it does not.

use std::collections::BTreeMap;
use std::sync::Arc;

use soulguard_api::{self as api, MOST_CHANGES};
use soulguard_commands::value;
use soulguard_core::decide::Identity;
use soulguard_core::flag::{Flag, Group, Value};
use soulguard_core::region::{MAX_PEOPLE, People, Person, Prism, RegionId, Shape};
use soulguard_core::set::{
    Act, Children, Failed, IfExists, Refused as No, RegionChange, RegionSet, Unfit, Wanted,
    WantedPeople,
};
use soulguard_core::view::{View, World};
use soulkit::message::Message;
use soulkit::polygon::Polygon;
use soulkit::pos::BlockBox;
use soulkit::selection::Area;
use soulkit_api::{Fault, Reason, Refused, Wrong};
use soulkit_server::api::area;

use super::{full, limit};
use crate::foreign::list::no_region;

/// A name or a group has at most so many bytes, as in commands.
const MOST_LETTERS: usize = 255;

/// Reads what a plugin sends. That needs the server, so it is done before the regions are changed.
pub struct Reader<'a> {
    /// All worlds, since a place can lie in another one.
    pub view: &'a View,
    /// The world whose regions change.
    pub world: &'a World,
    /// Its id, as the plugin has written it.
    pub id: &'a str,
    /// Knows types of blocks, items and beings.
    pub identity: &'a dyn Identity,
    /// Whether the plugin may set flags that run commands.
    pub runs_commands: bool,
    /// A message as English text.
    pub say: &'a dyn Fn(&Message) -> String,
}

/// Why nothing has changed.
#[derive(Debug, PartialEq, Eq)]
pub enum Stopped {
    /// A change is not possible.
    Failed(Failed),
    /// Everything is so already, and there is nothing to save.
    Same,
}

/// Makes the changes and answers how many regions are different.
pub fn make(regions: &mut RegionSet, changes: &[RegionChange]) -> Result<u32, Stopped> {
    let old = regions.clone();
    regions.apply(changes).map_err(Stopped::Failed)?;
    let different = old.changes(regions, usize::MAX);
    match different.map_or(0, |different| different.len()) {
        0 => Err(Stopped::Same),
        count => Ok(u32::try_from(count).unwrap_or(u32::MAX)),
    }
}

/// The area of a region in the world with this id.
pub fn shape(shape: &api::Shape, id: &str) -> Result<Shape, Wrong> {
    let (world, area) = area(shape).ok_or_else(|| Wrong::new("nobody knows this shape"))?;
    if world != id {
        let what = format!("it lies in {world}, but the call is about {id}");
        return Err(Wrong::new(what));
    }
    Ok(match area {
        Area::Cuboid([a, b]) => Shape::Box(BlockBox::new(a, b)),
        Area::Polygon { heights, corners } => {
            let outline = Polygon::new(&corners);
            let outline = outline.ok_or_else(|| Wrong::new("the polygon has no corners"))?;
            let [low, high] = heights;
            Shape::Prism(Arc::new(Prism::new(outline, low, high)))
        }
    })
}

/// What is wrong with a change before anything is tried.
enum Bad {
    /// A mistake of the plugin.
    Wrong(Wrong),
    /// The server says no.
    Refused(Refused),
}

impl From<Wrong> for Bad {
    fn from(wrong: Wrong) -> Self {
        Self::Wrong(wrong)
    }
}

impl From<Refused> for Bad {
    fn from(refused: Refused) -> Self {
        Self::Refused(refused)
    }
}

impl Reader<'_> {
    /// Reads all changes, or says what is wrong with the first bad one.
    pub fn read(&self, changes: Vec<api::Change>) -> Result<Vec<RegionChange>, Fault> {
        if changes.len() > MOST_CHANGES {
            let text = format!("one call has at most {MOST_CHANGES} changes");
            return Err(limit(MOST_CHANGES, text).into());
        }
        let changes = changes.into_iter().enumerate();
        let changes = changes.map(|(index, change)| {
            self.one(change).map_err(|bad| match bad {
                Bad::Wrong(wrong) => Fault::from(wrong.at(index).within("changes")),
                Bad::Refused(refused) => refused.with("index", number(index)).into(),
            })
        });
        changes.collect()
    }

    fn one(&self, change: api::Change) -> Result<RegionChange, Bad> {
        check(&change)?;
        let id = name("name", &change.name)?;
        let act = match change.r#do {
            api::Act::Make => {
                let if_exists = match change.if_exists {
                    api::IfExists::Keep => IfExists::Keep,
                    api::IfExists::Replace => IfExists::Replace,
                    _ => IfExists::Refuse,
                };
                Act::Make(if_exists, Box::new(self.wanted(change)?))
            }
            api::Act::Remove => Act::Remove(match change.children {
                Some(api::Children::Remove) => Children::Remove,
                Some(api::Children::Keep) => Children::Release,
                _ => Children::Refuse,
            }),
            _ => Act::Set(Box::new(self.wanted(change)?)),
        };
        Ok(RegionChange { id, act })
    }

    fn wanted(&self, change: api::Change) -> Result<Wanted, Bad> {
        let area = change.area.map(|area| {
            let area = area.map(|area| shape(&area, self.id));
            area.unwrap_or(Ok(Shape::Nowhere))
        });
        let parent = change.parent.map(|parent| {
            let parent = parent.map(|parent| name("parent", &parent));
            parent.transpose()
        });
        let people = |all: Option<Vec<_>>, remove, add, [list, removed, added]: [&str; 3]| {
            let all = all.map(|all| everybody(all, list)).transpose()?;
            let (remove, add) = (persons(remove, removed)?, persons(add, added)?);
            Ok::<_, Bad>(WantedPeople { all, remove, add })
        };
        Ok(Wanted {
            shape: area.transpose().map_err(|wrong| wrong.within("area"))?,
            priority: change.priority,
            parent: parent.transpose()?,
            flags: self.values(&change.flags)?,
            groups: groups(&change.groups)?,
            owners: people(
                change.owners,
                change.remove_owners,
                change.add_owners,
                ["owners", "remove-owners", "add-owners"],
            )?,
            members: people(
                change.members,
                change.remove_members,
                change.add_members,
                ["members", "remove-members", "add-members"],
            )?,
        })
    }

    fn values(
        &self,
        flags: &BTreeMap<String, Option<String>>,
    ) -> Result<Vec<(Flag, Option<Value>)>, Refused> {
        let values = flags.iter().map(|(name, text)| {
            let flag = find(name)?;
            let Some(text) = text else {
                return Ok((flag, None));
            };
            if flag.runs_commands() && !self.runs_commands {
                let text = format!(
                    "plugins in the sandbox may not set {flag}, which runs commands: \
                     the setting api.commands-from-sandbox allows it"
                );
                return Err(Refused::new(Reason::Off, text));
            }
            let seen = (self.view, self.identity);
            let value = value::given(flag, text, &self.world.name, seen);
            let value = value.map_err(|(part, what)| {
                let what = (self.say)(&what);
                unreadable(format!("flags.{name}"), &format!("{part:?}: {what}"))
            })?;
            Ok((flag, Some(value)))
        });
        values.collect()
    }
}

/// Fields that mean nothing for what is to be done are a mistake, not something to pass over.
fn check(change: &api::Change) -> Result<(), Wrong> {
    let wrong = |field: &str, with: &str| {
        let what = format!("it is only possible with `do` = {with}");
        Err(Wrong::new(what).within(field))
    };
    let (is_make, is_remove) = (
        change.r#do == api::Act::Make,
        change.r#do == api::Act::Remove,
    );
    if !is_make && change.if_exists != api::IfExists::Refuse {
        return wrong("if-exists", "make");
    }
    if !is_remove {
        return match change.children {
            Some(_) => wrong("children", "remove"),
            None => Ok(()),
        };
    }
    let given = [
        ("area", change.area.is_some()),
        ("priority", change.priority.is_some()),
        ("parent", change.parent.is_some()),
        ("flags", !change.flags.is_empty()),
        ("groups", !change.groups.is_empty()),
        ("owners", change.owners.is_some()),
        ("members", change.members.is_some()),
        ("remove-owners", !change.remove_owners.is_empty()),
        ("add-owners", !change.add_owners.is_empty()),
        ("remove-members", !change.remove_members.is_empty()),
        ("add-members", !change.add_members.is_empty()),
    ];
    match given.into_iter().find(|(_, is_given)| *is_given) {
        Some((field, _)) => wrong(field, "make or set"),
        None => Ok(()),
    }
}

fn number(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

fn unreadable(field: String, what: &str) -> Refused {
    let text = format!("{field} cannot be read: {what}");
    Refused::new(Reason::Unreadable, text).with("field", field)
}

fn name(field: &str, text: &str) -> Result<RegionId, Refused> {
    let id = RegionId::parse(text);
    id.map_err(|_| unreadable(field.to_owned(), "this can be no name of a region"))
}

fn find(name: &str) -> Result<Flag, Refused> {
    let flag = Flag::find(name).or_else(|| Flag::renamed(name));
    flag.ok_or_else(|| Refused::not_found(&format!("flag {name}")))
}

fn groups(
    groups: &BTreeMap<String, Option<String>>,
) -> Result<Vec<(Flag, Option<Group>)>, Refused> {
    let groups = groups.iter().map(|(name, text)| {
        let flag = find(name)?;
        let group = text.as_ref().map(|text| {
            let what = "it is all, members, owners, nonmembers or nonowners";
            Group::find(text).ok_or_else(|| unreadable(format!("groups.{name}"), what))
        });
        Ok((flag, group.transpose()?))
    });
    groups.collect()
}

fn persons(people: Vec<api::Person>, field: &str) -> Result<Vec<Person>, Wrong> {
    let people = people.into_iter().enumerate();
    let people = people.map(|(index, person)| {
        let text = |text: String| {
            if text.len() > MOST_LETTERS || text.chars().any(char::is_control) {
                Err(Wrong::new("nobody can be called that").at(index))
            } else {
                Ok(text.to_lowercase().into())
            }
        };
        match person {
            api::Person::Player(player) => Ok(Person::Player(player.to_u128())),
            api::Person::Name(name) => text(name).map(Person::Name),
            api::Person::Group(group) => text(group).map(Person::Group),
            _ => Err(Wrong::new("nobody knows this kind of people").at(index)),
        }
    });
    let people: Result<_, Wrong> = people.collect();
    people.map_err(|wrong| wrong.within(field))
}

fn everybody(people: Vec<api::Person>, field: &str) -> Result<People, Bad> {
    let mut all = People::default();
    for person in persons(people, field)? {
        all.add(person).map_err(|_| too_many_people())?;
    }
    Ok(all)
}

fn too_many_people() -> Refused {
    let text = format!("a region has at most {MAX_PEOPLE} owners and as many members");
    limit(MAX_PEOPLE, text)
}

/// Why one of the changes is not possible, for the plugin that wants it.
pub fn refused(failed: Failed, changes: &[RegionChange]) -> Refused {
    let Failed { index, why } = failed;
    let change = changes.get(index);
    let name = change.map_or("", |change| change.id.as_str());
    let because = |reason: &str, text: String| Refused::new(reason.into(), text);
    let refused = match why {
        Unfit::Region(No::Exists) => {
            Refused::new(Reason::Exists, format!("there is a region {name} already"))
        }
        Unfit::Region(No::Missing) => no_region(name),
        Unfit::Region(No::TooMany) => full(),
        Unfit::Region(No::Global) => because(
            "global",
            "__global__ is the whole world: it is not made, and has neither an area nor a parent \
             nor children"
                .to_owned(),
        ),
        Unfit::Region(No::Circle) => because(
            "circle",
            format!("the region {name} would be its own parent"),
        ),
        Unfit::Region(No::HasChildren) => because(
            "has-children",
            format!("the region {name} has children: say in `children` what happens to them"),
        ),
        Unfit::NoParent => {
            let parent = change.and_then(|change| match &change.act {
                Act::Make(_, wanted) | Act::Set(wanted) => wanted.parent.clone().flatten(),
                Act::Remove(_) => None,
            });
            no_region(parent.as_ref().map_or("", RegionId::as_str))
        }
        Unfit::Value(flag) => {
            let what = "the flag cannot have this value here";
            unreadable(format!("flags.{flag}"), what)
        }
        Unfit::Group(flag) => {
            let what = "this flag holds for everybody";
            unreadable(format!("groups.{flag}"), what)
        }
        Unfit::People => too_many_people(),
    };
    refused.with("index", number(index))
}
