//! Who or what acts, and how it belongs to a region.

use std::fmt;
use std::sync::Arc;

use soulkit::pos::BlockPos;
use soulkit_protect::{Few, Subject};

use crate::flag::{Entries, NONPLAYER_PROTECTION_DOMAINS, Standing, Value};
use crate::region::People;
use crate::set::{Entry, RegionNo, RegionSet};
use crate::types::Types;
use crate::view::World;

/// What only the server knows about players and types of beings. Asked only where a region or a
/// setting names somebody by name or by permission group, or a type.
pub trait Identity {
    /// Whether the player has this name, given in lower case.
    fn is_named(&self, player: u128, name: &str) -> bool;
    /// Whether the player is in this permission group, given in lower case.
    fn is_in_group(&self, player: u128, group: &str) -> bool;

    /// Whether the server's number for a type of being stands for this name, given with its
    /// namespace in lower case. Without a server no type is known.
    fn is_type(&self, _number: u32, _name: &str) -> bool {
        false
    }

    /// The types of blocks or beings these entries of a list name; `None` without a server.
    fn find_types(&self, _of: Entries, _names: &[Arc<str>]) -> Option<Arc<Types>> {
        None
    }
}

/// Knows neither names nor groups.
#[derive(Clone, Copy, Debug)]
pub struct Nobody;

impl Identity for Nobody {
    fn is_named(&self, _: u128, _: &str) -> bool {
        false
    }

    fn is_in_group(&self, _: u128, _: &str) -> bool {
        false
    }
}

/// Who or what acts, prepared for questions about regions of one world.
pub struct Acting<'a>(Who<'a>);

enum Who<'a> {
    Player(u128, &'a dyn Identity),
    /// The numbers of the regions it lies in, or of those that count.
    Place(Few<u32, 16>),
    /// Somebody who belongs to every region like that.
    Everywhere(Standing),
    Unknown,
}

impl<'a> Acting<'a> {
    /// The subject of a question.
    pub fn new(subject: Subject, world: &World, identity: &'a dyn Identity) -> Self {
        Self::prepare(subject, world, identity, None)
    }

    /// The same for somebody who already knows the entries of all regions at the subject's place.
    pub(super) fn prepare(
        subject: Subject,
        world: &World,
        identity: &'a dyn Identity,
        known: Option<(&[Entry], BlockPos)>,
    ) -> Self {
        let place = match subject {
            Subject::Player(uuid) => return Self(Who::Player(uuid, identity)),
            Subject::Unknown => return Self(Who::Unknown),
            Subject::Place(place) => place,
        };
        let set = &world.regions;
        let mut regions = Few::new();
        let mut highest = i32::MIN;
        let mut add = |entry: &Entry| {
            if world.max_priority_association() && entry.priority() != highest {
                if entry.priority() < highest {
                    return;
                }
                highest = entry.priority();
                regions = Few::new();
            }
            regions.push(entry.number());
        };
        match known {
            Some((known, at)) if at == place => {
                for entry in known {
                    add(entry);
                }
            }
            _ => set.at(place, |entry| {
                if set.is_in(&entry, place) {
                    add(&entry);
                }
            }),
        }
        Self(Who::Place(regions))
    }

    /// A player, wherever they are.
    pub const fn player(uuid: u128, identity: &'a dyn Identity) -> Self {
        Self(Who::Player(uuid, identity))
    }

    /// Something nobody is behind: a non-member everywhere.
    pub const fn nature() -> Self {
        Self(Who::Unknown)
    }

    /// Somebody who is this in every region, whoever it is: for questions about owners and members as
    /// such.
    pub const fn everywhere(standing: Standing) -> Self {
        Self(Who::Everywhere(standing))
    }

    /// Whether it is a player.
    #[inline]
    pub(super) const fn is_player(&self) -> bool {
        matches!(self.0, Who::Player(..))
    }

    /// How the subject belongs to a region, by itself or through the region's parents.
    #[inline]
    pub fn standing(&self, set: &RegionSet, region: RegionNo) -> Standing {
        match &self.0 {
            Who::Player(uuid, identity) => {
                let mut standing = Standing::Stranger;
                for (_, node) in set.nodes(region) {
                    if is_in(&node.region.owners, *uuid, *identity) {
                        return Standing::Owner;
                    }
                    if standing == Standing::Stranger
                        && is_in(&node.region.members, *uuid, *identity)
                    {
                        standing = Standing::Member;
                    }
                }
                standing
            }
            Who::Place(regions) if lies_in(regions.as_slice(), set, region) => Standing::Owner,
            Who::Everywhere(standing) => *standing,
            Who::Place(_) | Who::Unknown => Standing::Stranger,
        }
    }

    /// Whether the subject is at least a member.
    #[inline]
    pub fn is_member(&self, set: &RegionSet, region: RegionNo) -> bool {
        match &self.0 {
            Who::Player(uuid, identity) => set.nodes(region).any(|(_, node)| {
                is_in(&node.region.owners, *uuid, *identity)
                    || is_in(&node.region.members, *uuid, *identity)
            }),
            _ => self.standing(set, region) >= Standing::Member,
        }
    }
}

impl fmt::Debug for Acting<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Who::Player(uuid, _) => f.debug_tuple("Player").field(uuid).finish(),
            Who::Place(regions) => f.debug_tuple("Place").field(&regions.as_slice()).finish(),
            Who::Everywhere(standing) => f.debug_tuple("Everywhere").field(standing).finish(),
            Who::Unknown => f.write_str("Unknown"),
        }
    }
}

#[inline]
fn is_in(people: &People, player: u128, identity: &dyn Identity) -> bool {
    people.has_player(player)
        || people.has_others() && {
            let is_named = |name| identity.is_named(player, name);
            let is_in_group = |group| identity.is_in_group(player, group);
            people.names().iter().map(|name| &**name).any(is_named)
                || people
                    .groups()
                    .iter()
                    .map(|group| &**group)
                    .any(is_in_group)
        }
}

/// Whether a place in these regions belongs to a region.
#[inline]
fn lies_in(regions: &[u32], set: &RegionSet, region: RegionNo) -> bool {
    if set.global() == Some(region) && regions.is_empty() {
        return true;
    }
    set.nodes(region)
        .any(|(number, _)| regions.contains(&number.get()))
        || set.used().has(NONPLAYER_PROTECTION_DOMAINS) && shares_domain(regions, set, region)
}

fn shares_domain(regions: &[u32], set: &RegionSet, region: RegionNo) -> bool {
    let domains = |region| {
        let mut line = set.line(region);
        line.find_map(
            |(_, region)| match region.flags.value(NONPLAYER_PROTECTION_DOMAINS) {
                Some(Value::List(names)) => Some(names),
                _ => None,
            },
        )
    };
    let Some(wanted) = domains(region) else {
        return false;
    };
    let own = regions
        .iter()
        .map(|&number| RegionNo::of(number))
        .filter_map(domains);
    own.flat_map(|names| names.iter())
        .any(|name| wanted.contains(name))
}
