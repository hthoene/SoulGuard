//! What somebody may change about regions who types no command, such as in a panel: the same as
//! with the commands.

use soulguard_core::decide::{Acting, Identity};
use soulguard_core::flag::{self, Flag, Standing, Value};
use soulguard_core::region::{Person, RegionId};
use soulguard_core::set::{Act, RegionChange, Wanted};
use soulguard_core::view::World;
use soulkit::message::Message;

use super::claim::UNLIMITED;
use super::people::{Limit, hyphened};
use super::{
    addmember, addowner, define, flag as flags, redefine, remove, removemember, removeowner,
};
use super::{setparent, setpriority};
use crate::access::{self, On};

/// Somebody, and what they may do in a world.
#[allow(
    missing_debug_implementations,
    reason = "it only borrows for one question"
)]
pub struct Rights<'a> {
    /// The world as it is.
    pub world: &'a World,
    /// The player; `None` for the console, which may do everything.
    pub player: Option<u128>,
    /// Whether the player has a permission.
    pub holds: &'a dyn Fn(&str) -> bool,
    /// Knows the players.
    pub identity: &'a dyn Identity,
    /// The name of a player, if the server knows it.
    pub name: &'a dyn Fn(u128) -> Option<String>,
}

/// The value of a region a change is refused for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The region as a whole.
    Region,
    /// Its place.
    Area,
    /// Its rank.
    Priority,
    /// Its parent.
    Parent,
    /// Its owners.
    Owners,
    /// Its members.
    Members,
    /// A flag.
    Flag(Flag),
}

/// What somebody may not do.
#[derive(Clone, Debug)]
pub struct Forbidden {
    /// The value it is about.
    pub part: Part,
    /// What they are told.
    pub why: Message,
}

impl Forbidden {
    const fn new(part: Part, why: Message) -> Self {
        Self { part, why }
    }
}

impl Rights<'_> {
    fn has(&self, node: &str) -> bool {
        self.player.is_none() || (self.holds)(node)
    }

    /// Whether they may do on a region what `node` stands for.
    fn may(&self, on: &On<'_>, node: &str) -> bool {
        let standing = || match (self.player, on.number) {
            (Some(player), Some(number)) => {
                Acting::player(player, self.identity).standing(&self.world.regions, number)
            }
            _ => Standing::Stranger,
        };
        access::may_by(&|node| self.has(node), node, on.id(), standing)
    }

    /// Refuses what a command would refuse because of a permission or a setting. Whether the
    /// regions allow the change is another question.
    pub fn check(&self, change: &RegionChange) -> Result<(), Forbidden> {
        let make = match &change.act {
            Act::Make(_, wanted) => Some(wanted),
            Act::Set(_) | Act::Remove(_) => None,
        };
        let on = match (On::find(self.world, &change.id), make) {
            (Some(on), _) => on,
            // Its place and its first owners belong to making it, as with the command.
            (None, Some(_)) => On::new(self.world, change.id.clone()),
            (None, None) => return Ok(()),
        };
        let need = |part, id: &On<'_>, node: &str| {
            let why = || Message::new("region.no-permission").arg(id.id().as_str());
            let may = self.may(id, node);
            may.then_some(()).ok_or_else(|| Forbidden::new(part, why()))
        };
        let wanted = match &change.act {
            Act::Make(_, wanted) if self.has(define::NODE) => wanted,
            Act::Make(..) => {
                let why = Message::new("region.no-permission").arg(change.id.as_str());
                return Err(Forbidden::new(Part::Region, why));
            }
            Act::Remove(_) => return need(Part::Region, &on, remove::NODE),
            Act::Set(wanted) => wanted,
        };
        if wanted.shape.is_some() && make.is_none() {
            need(Part::Area, &on, redefine::NODE)?;
        }
        if wanted.priority.is_some() {
            need(Part::Priority, &on, setpriority::NODE)?;
        }
        if let Some(parent) = &wanted.parent {
            need(Part::Parent, &on, setparent::NODE)?;
            let find = |id: &RegionId| On::find(self.world, id);
            if let Some(parent) = parent.as_ref().and_then(find) {
                need(Part::Parent, &parent, setparent::NODE)?;
            }
        }
        for (part, people, add, take) in [
            (
                Part::Owners,
                &wanted.owners,
                addowner::NODE,
                removeowner::NODE,
            ),
            (
                Part::Members,
                &wanted.members,
                addmember::NODE,
                removemember::NODE,
            ),
        ] {
            let is_first = make.is_some() && part == Part::Owners;
            if !people.add.is_empty() && !is_first {
                need(part, &on, add)?;
            }
            if !people.remove.is_empty() {
                need(part, &on, take)?;
            }
        }
        if make.is_none() {
            self.owners(&on, &wanted.owners.add)?;
        }
        self.flags(&on, wanted)
    }

    fn flags(&self, on: &On<'_>, wanted: &Wanted) -> Result<(), Forbidden> {
        let is_known = |flag: Flag| wanted.flags.iter().any(|(known, _)| *known == flag);
        let groups = wanted.groups.iter().map(|(flag, _)| *flag);
        let groups = groups.filter(|flag| !is_known(*flag));
        // Whoever changes for whom a flag holds sets it anew, as with the command.
        let groups = groups.map(|flag| (flag, on.region.flags.get(flag)));
        for (flag, value) in wanted.flags.iter().cloned().chain(groups) {
            let no = |why| Err(Forbidden::new(Part::Flag(flag), why));
            let id = on.id();
            if flag == flag::CHUNK_UNLOAD && id.is_global() && value.is_some() {
                return no(Message::new("region.flag.kept-global"));
            }
            if !flags::may_set(&|node| self.may(on, node), flag, value.as_ref()) {
                let why = Message::new("region.flag.no-permission");
                return no(why.arg(flag.name()).arg(id.as_str()));
            }
            if let Some(Value::Place(place)) = &value
                && flags::is_outside(on, flag, place)
                && !self.may(on, flags::OUTSIDE)
            {
                return no(Message::new("region.flag.outside").arg(id.as_str()));
            }
        }
        Ok(())
    }

    /// Whether these people may own one more region.
    fn owners(&self, on: &On<'_>, new: &[Person]) -> Result<(), Forbidden> {
        if !self.world.settings.strict.limit_added_owners || self.has(UNLIMITED) {
            return Ok(());
        }
        new.iter().try_for_each(|person| {
            let name = match person {
                Person::Player(player) => (self.name)(*player).unwrap_or_else(|| hyphened(*player)),
                Person::Name(name) | Person::Group(name) => name.to_string(),
            };
            let limit = Limit::of(self.identity, self.world, person, &name);
            let checked = limit.map_or(Ok(()), |limit| {
                limit.check(&self.world.regions, &on.region.owners)
            });
            checked.map_err(|why| Forbidden::new(Part::Owners, why))
        })
    }
}

#[cfg(test)]
mod tests {
    use soulguard_core::region::RegionId;
    use soulguard_core::set::WantedPeople;

    use super::*;
    use crate::testing::Town;

    #[test]
    fn a_change_needs_the_permission_of_the_command() {
        let town = Town::new();
        town.region("inn", 0, 9);
        let world = town.look(World::clone);
        let check = |nodes: &[&str], wanted: Wanted| {
            let rights = Rights {
                world: &world,
                player: Some(9),
                holds: &|node| nodes.contains(&node),
                identity: &soulguard_core::decide::Nobody,
                name: &|_| None,
            };
            let act = Act::Set(Box::new(wanted));
            let id = RegionId::parse("inn").unwrap();
            rights
                .check(&RegionChange { id, act })
                .map_err(|no| no.part)
        };
        let rank = || Wanted {
            priority: Some(3),
            ..Wanted::default()
        };
        assert_eq!(check(&[], rank()), Err(Part::Priority));
        assert_eq!(check(&["soulguard.region.setpriority.inn"], rank()), Ok(()));
        let owner = || Wanted {
            owners: WantedPeople {
                add: vec![Person::Group("vip".into())],
                ..WantedPeople::default()
            },
            ..Wanted::default()
        };
        assert_eq!(
            check(&["soulguard.region.removeowner"], owner()),
            Err(Part::Owners)
        );
        assert_eq!(check(&["soulguard.region.addowner"], owner()), Ok(()));
        let pvp = || Wanted {
            flags: vec![(flag::PVP, None)],
            ..Wanted::default()
        };
        assert_eq!(
            check(&["soulguard.region.flag.regions"], pvp()),
            Err(Part::Flag(flag::PVP))
        );
        let one = [
            "soulguard.region.flag.regions",
            "soulguard.region.flag.flags.pvp.unset",
        ];
        assert_eq!(check(&one, pvp()), Ok(()));
    }
}
