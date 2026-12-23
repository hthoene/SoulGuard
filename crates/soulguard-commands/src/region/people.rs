//! Owners and members in commands: from names to UUIDs and back, and changing the two lists.

use std::sync::Arc;

use soulguard_core::decide::{Acting, Identity as _};
use soulguard_core::region::{MAX_PEOPLE, People, Person, Region, RegionId};
use soulguard_core::set::RegionSet;
use soulguard_core::view::World;
use soulkit::command::{Caller, Failure};
use soulkit::message::Message;

use super::claim::{Asked, UNLIMITED, owns_all};
use super::kind::Typed;
use crate::seen::{NoPlayer, find, find_or_global, refused};
use crate::{Answer, Call, SoulGuard, access, later, look};

/// People with the names the sender knows them by.
pub type Meant = Vec<(Person, String)>;

/// Which of the two lists of a region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Owner,
    Member,
}

/// How a typed name is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    /// As the UUID behind it.
    ByUuid,
    /// As it is, for servers without online mode.
    ByName,
}

/// What the commands that change a list are given.
pub struct Given {
    pub id: RegionId,
    pub who: Vec<Typed>,
    pub world: Option<Arc<str>>,
    pub named: Named,
}

impl Named {
    /// From the flag `-n`.
    pub const fn from_switch(by_name: bool) -> Self {
        if by_name { Self::ByName } else { Self::ByUuid }
    }
}

impl Role {
    const fn of(self, region: &Region) -> &People {
        match self {
            Self::Owner => &region.owners,
            Self::Member => &region.members,
        }
    }

    const fn of_mut(self, region: &mut Region) -> &mut People {
        match self {
            Self::Owner => &mut region.owners,
            Self::Member => &mut region.members,
        }
    }

    fn pick(self, owner: &'static str, member: &'static str) -> Message {
        Message::new(match self {
            Self::Owner => owner,
            Self::Member => member,
        })
    }
}

/// Goes on with the people meant: at once if all of them are known already, else off the tick,
/// where the server and Mojang are asked. If nobody has one of the names, nothing happens.
pub fn known(
    caller: &dyn Caller<SoulGuard>,
    typed: Vec<Typed>,
    named: Named,
    then: impl FnOnce(Meant, &dyn Caller<SoulGuard>) -> Answer + Send + 'static,
) -> Answer {
    let at_once = |typed: &Typed| match typed {
        Typed::Person(person) => Some((person.clone(), shown(caller, person))),
        Typed::Name(name) if named == Named::ByName => {
            Some((Person::Name(name.as_str().into()), name.clone()))
        }
        Typed::Name(name) => {
            let player = caller.player(name)?;
            Some((Person::Player(player.id), player.name))
        }
    };
    let meant: Option<Meant> = typed.iter().map(at_once).collect();
    if let Some(meant) = meant {
        return then(meant, caller);
    }
    let work = Message::new("admin.running.names");
    Ok(later(caller.own(), work, move |caller| {
        let meant = looked_up(caller, typed)?;
        then(meant, caller)
    }))
}

/// Asks the server and Mojang for the names. Waits for them.
fn looked_up(caller: &dyn Caller<SoulGuard>, typed: Vec<Typed>) -> Result<Meant, Failure> {
    let server = &caller.own().server;
    let mut meant = Vec::with_capacity(typed.len());
    let mut unknown = Vec::new();
    for typed in typed {
        match typed {
            Typed::Person(person) => {
                let name = shown(caller, &person);
                meant.push((person, name));
            }
            Typed::Name(name) => match server.find_player(&name) {
                Ok(uuid) => {
                    let name = server.player_name(uuid).unwrap_or(name);
                    meant.push((Person::Player(uuid), name));
                }
                Err(NoPlayer::Unknown) => unknown.push(look::said(name)),
                Err(NoPlayer::NoAnswer) => {
                    return Err(Message::new("region.people.no-answer").arg(name).into());
                }
            },
        }
    }
    if unknown.is_empty() {
        return Ok(meant);
    }
    let unknown = look::list(unknown, "region.nobody");
    Err(Message::new("region.people.unknown").arg(unknown).into())
}

/// Somebody as they are typed, players by their name if the server knows it.
pub fn shown(caller: &dyn Caller<SoulGuard>, person: &Person) -> String {
    match person {
        Person::Player(uuid) => {
            let name = caller.own().server.player_name(*uuid);
            name.unwrap_or_else(|| hyphened(*uuid))
        }
        Person::Name(name) => name.to_string(),
        Person::Group(group) => format!("g:{group}"),
    }
}

/// A UUID as it is usually written.
pub fn hyphened(uuid: u128) -> String {
    let id = format!("{uuid:032x}");
    [&id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]].join("-")
}

/// Everybody in a row.
pub fn names(people: &[(Person, String)]) -> Message {
    let names = people.iter().map(|(_, name)| look::said(name.as_str()));
    look::list(names, "region.nobody")
}

/// Puts somebody into a list. It is no error if they are in it.
pub fn add(people: &mut People, person: Person) -> Result<(), Message> {
    match people.add(person) {
        Ok(_) => Ok(()),
        Err(_) => Err(Message::new("region.people.too-many").arg(MAX_PEOPLE)),
    }
}

/// What somebody should know who has put these people into a list.
pub fn advice(
    caller: &dyn Caller<SoulGuard>,
    id: &RegionId,
    people: &[(Person, String)],
    role: Role,
    named: Named,
) -> Vec<Message> {
    let mut lines = Vec::new();
    let has = |is: fn(&Person) -> bool| people.iter().any(|(person, _)| is(person));
    if named == Named::ByName && has(|person| matches!(person, Person::Name(_))) {
        lines.push(look::warning(Message::new("region.people.by-name")));
    }
    if has(|person| matches!(person, Person::Group(_))) && caller.own().server.groups().is_none() {
        lines.push(look::warning(Message::new("region.people.no-groups")));
    }
    if id.is_global() {
        let line = role.pick("region.addowner.global", "region.addmember.global");
        lines.push(look::warning(line));
    }
    lines
}

/// How many regions somebody can own who becomes an owner, with `strict.limit-added-owners`.
struct Limit<'a> {
    person: &'a Person,
    name: &'a str,
    known: Asked,
    most: usize,
}

impl<'a> Limit<'a> {
    /// `None` for groups, which have no limit.
    fn of(
        caller: &dyn Caller<SoulGuard>,
        world: &World,
        person: &'a Person,
        name: &'a str,
    ) -> Option<Self> {
        let server = &caller.own().server;
        let uuid = match person {
            Person::Player(uuid) => Some(*uuid),
            Person::Name(_) => None,
            Person::Group(_) => return None,
        };
        // The groups of somebody of whom only the name is known are not known either.
        let is_in = |group: &str| uuid.is_some_and(|uuid| server.is_in_group(uuid, group));
        let is_named = |other: &str| other == name.to_lowercase();
        let most = world.settings.regions.max_region_count(is_in);
        Some(Self {
            person,
            name,
            known: Asked::new(&world.regions, is_named, is_in),
            most: usize::try_from(most).unwrap_or(usize::MAX),
        })
    }

    /// Refuses somebody who is not one of the owners yet and has no region left.
    fn check(&self, regions: &RegionSet, owners: &People) -> Result<(), Message> {
        let (uuid, is_owner) = match self.person {
            Person::Player(uuid) => (*uuid, owners.has_player(*uuid)),
            // Nobody has this UUID, so the name alone counts.
            _ => (
                0,
                owners
                    .names()
                    .iter()
                    .any(|name| self.known.is_named(0, name)),
            ),
        };
        if is_owner || !owns_all(regions, &Acting::player(uuid, &self.known), self.most) {
            return Ok(());
        }
        let what = Message::new("region.addowner.too-many");
        Err(what.arg(look::said(self.name)).arg(self.most))
    }
}

/// Puts people into a list of a region.
pub fn put_in(call: &Call<'_>, role: Role, given: Given) -> Answer {
    if given.who.is_empty() {
        return Err(Message::new("region.people.missing").into());
    }
    let world = access::world(call, given.world.as_ref())?;
    let id = access::region(call, world, &given.id)?.id().clone();
    let (key, named) = (world.key, given.named);
    known(call.caller(), given.who, named, move |meant, caller| {
        let world = caller.own().open(key)?;
        let is_limited = role == Role::Owner
            && world.settings.strict.limit_added_owners
            && !access::holds(caller, UNLIMITED);
        let limits = meant.iter().filter(|_| is_limited);
        let limits: Vec<_> = limits
            .filter_map(|(person, name)| Limit::of(caller, world, person, name))
            .collect();
        caller.own().change(key, |regions| {
            let number = find_or_global(regions, &id)?;
            let region = regions.get(number);
            let mut people = region.map(|region| role.of(region).clone());
            let mut people = people.take().unwrap_or_default();
            for limit in &limits {
                limit.check(regions, &people)?;
            }
            for (person, _) in &meant {
                add(&mut people, person.clone())?;
            }
            regions
                .change(number, |region| *role.of_mut(region) = people)
                .map_err(|why| refused(why, id.as_str()))
        })?;
        let done = role.pick("region.addowner.done", "region.addmember.done");
        let mut lines = vec![done.arg(look::said(id.as_str())).arg(names(&meant))];
        lines.extend(advice(caller, &id, &meant, role, named));
        Ok(lines.into())
    })
}

/// Takes people out of a list of a region; with `all` everybody.
pub fn take_out(call: &Call<'_>, role: Role, given: Given, all: bool) -> Answer {
    let world = access::world(call, given.world.as_ref())?;
    let on = access::region(call, world, &given.id)?;
    let (id, key) = (on.id().clone(), world.key);
    if all {
        call.own().change(key, |regions| {
            let number = find_or_global(regions, &id)?;
            regions
                .change(number, |region| *role.of_mut(region) = People::default())
                .map_err(|why| refused(why, id.as_str()))
        })?;
        let line = role.pick("region.removeowner.all", "region.removemember.all");
        return Ok(line.arg(look::said(id.as_str())).into());
    }
    if given.who.is_empty() {
        return Err(Message::new("region.people.missing-or-all").into());
    }
    // A name that stands there as it is needs no UUID.
    let stored = role.of(&on.region).names();
    let who = given.who.into_iter().map(|typed| match typed {
        Typed::Name(name) if stored.iter().any(|other| **other == *name.to_lowercase()) => {
            Typed::Person(Person::Name(name.into()))
        }
        other => other,
    });
    known(
        call.caller(),
        who.collect(),
        given.named,
        move |meant, caller| {
            let (gone, others): (Meant, Meant) = caller.own().change(key, |regions| {
                let number = find(regions, &id)?;
                let mut split = (Vec::new(), Vec::new());
                let change = |region: &mut Region| {
                    let people = role.of_mut(region);
                    let is_gone = |(person, _): &(Person, String)| people.remove(person);
                    split = meant.into_iter().partition(is_gone);
                };
                regions
                    .change(number, change)
                    .map_err(|why| refused(why, id.as_str()))?;
                Ok(split)
            })?;
            let mut lines = Vec::new();
            let name = || look::said(id.as_str());
            if !gone.is_empty() {
                let done = role.pick("region.removeowner.done", "region.removemember.done");
                lines.push(done.arg(name()).arg(names(&gone)));
            }
            if !others.is_empty() {
                let not = role.pick("region.removeowner.not-in", "region.removemember.not-in");
                lines.push(look::warning(not.arg(name()).arg(names(&others))));
            }
            Ok(lines.into())
        },
    )
}
