//! Many changes of regions as one: all of them count, or none.

use std::collections::HashMap;

use super::{Children, Refused, RegionNo, RegionSet};
use crate::flag::{CHUNK_UNLOAD, Flag, Group, List, Value};
use crate::region::{People, Person, Region, RegionId, Shape, TooManyPeople};

/// One of many changes.
#[derive(Clone, Debug)]
pub struct RegionChange {
    /// The region it is about.
    pub id: RegionId,
    /// What becomes of it.
    pub act: Act,
}

/// What a change does with its region.
#[derive(Clone, Debug)]
pub enum Act {
    /// Makes it; without a shape it lies nowhere.
    Make(IfExists, Box<Wanted>),
    /// Changes it. The region for the whole world is made if it is not there.
    Set(Box<Wanted>),
    /// Removes it.
    Remove(Children),
}

/// What happens if a region that is to be made is there already.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IfExists {
    /// Nothing is changed at all.
    #[default]
    Refuse,
    /// It stays as it is.
    Keep,
    /// The new one takes its place. Nothing of the old one stays but its name and its children.
    Replace,
}

/// What is to be different about a region. Everything else stays.
#[derive(Clone, Debug, Default)]
pub struct Wanted {
    /// Which blocks belong to it.
    pub shape: Option<Shape>,
    /// Its rank.
    pub priority: Option<i32>,
    /// Its parent, which a later change may make; `Some(None)` for none.
    pub parent: Option<Option<RegionId>>,
    /// Values of flags; `None` takes the flag and its group away.
    pub flags: Vec<(Flag, Option<Value>)>,
    /// For whom flags hold; `None`: as usual for the flag. They count after the values.
    pub groups: Vec<(Flag, Option<Group>)>,
    /// Its owners.
    pub owners: WantedPeople,
    /// Its members.
    pub members: WantedPeople,
}

/// What is to be different about a list of people, in this order.
#[derive(Clone, Debug, Default)]
pub struct WantedPeople {
    /// Everybody in it from now on.
    pub all: Option<People>,
    /// Who goes. Whoever is not in it does not matter.
    pub remove: Vec<Person>,
    /// Who comes. Whoever is in it already does not matter.
    pub add: Vec<Person>,
}

/// The change that cannot be made. Nothing has changed then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    /// Its place among the changes.
    pub index: usize,
    /// Why.
    pub why: Unfit,
}

/// Why a change cannot be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// The regions do not allow it.
    Region(Refused),
    /// There is no region with the name of the parent.
    NoParent,
    /// The flag cannot have this value here.
    Value(Flag),
    /// The flag has no groups.
    Group(Flag),
    /// There are more than [`MAX_PEOPLE`](crate::region::MAX_PEOPLE) owners.
    Owners,
    /// There are more members than that.
    Members,
}

impl From<Refused> for Unfit {
    fn from(refused: Refused) -> Self {
        Self::Region(refused)
    }
}

impl RegionSet {
    /// Makes these changes, one after the other. Only parents count at the end: a later change may
    /// make them, or undo a circle.
    pub fn apply(&mut self, changes: &[RegionChange]) -> Result<(), Failed> {
        let removals = changes
            .iter()
            .filter(|one| matches!(one.act, Act::Remove(_)));
        let mut batch = Batch {
            set: self.clone(),
            open: HashMap::new(),
            family: (removals.count() > FEW).then(|| Family::of(self)),
        };
        for (index, change) in changes.iter().enumerate() {
            let done = batch.apply(index, change);
            done.map_err(|why| Failed { index, why })?;
        }
        let mut set = batch.finish()?;
        set.place_since(self);
        set.forget_empty_global();
        *self = set;
        Ok(())
    }
}

/// So many regions are removed by looking through all others for the children of each.
const FEW: usize = 4;

/// The changes so far. The grid of the set knows nothing of them: at the end it learns all at
/// once, which is much faster.
struct Batch {
    set: RegionSet,
    /// Finds children if many regions are removed.
    family: Option<Family>,
    /// Regions whose parent is not there yet or would make a circle so far, with the place of the
    /// change that wants it.
    open: HashMap<RegionNo, (usize, RegionId)>,
}

/// Who has been a child of each region. Whether they still are, only the set says.
struct Family(HashMap<RegionNo, Vec<RegionNo>>);

impl Family {
    fn of(set: &RegionSet) -> Self {
        let mut family = Self(HashMap::new());
        for (child, _) in set.iter() {
            if let Some(parent) = set.parent(child) {
                family.add(parent, child);
            }
        }
        family
    }

    fn add(&mut self, parent: RegionNo, child: RegionNo) {
        self.0.entry(parent).or_default().push(child);
    }

    fn children(&self, set: &RegionSet, parent: RegionNo) -> Vec<RegionNo> {
        let known = self.0.get(&parent).into_iter().flatten().copied();
        let mut children: Vec<_> = known
            .filter(|&child| set.parent(child) == Some(parent))
            .collect();
        children.sort_unstable();
        children.dedup();
        children
    }
}

impl Batch {
    fn apply(&mut self, index: usize, change: &RegionChange) -> Result<(), Unfit> {
        let id = &change.id;
        let known = self.set.find(id);
        match &change.act {
            Act::Make(if_exists, wanted) => {
                if id.is_global() {
                    return Err(Refused::Global.into());
                }
                let mut region = Region::new(id.clone(), Shape::Nowhere);
                let number = match (known, if_exists) {
                    (Some(_), IfExists::Refuse) => return Err(Refused::Exists.into()),
                    (Some(_), IfExists::Keep) => return Ok(()),
                    (Some(number), IfExists::Replace) => {
                        wanted.put(&mut region)?;
                        self.set.change_unplaced(number, |old| *old = region)?;
                        number
                    }
                    (None, _) => {
                        wanted.put(&mut region)?;
                        self.set.insert_unplaced(region)?.0
                    }
                };
                self.link(
                    index,
                    number,
                    wanted.parent.as_ref().and_then(Option::as_ref),
                )
            }
            Act::Set(wanted) => {
                let number = match known {
                    None if id.is_global() => {
                        let global = Region::new(RegionId::global(), Shape::Nowhere);
                        self.set.insert_unplaced(global)?.0
                    }
                    known => known.ok_or(Refused::Missing)?,
                };
                let region = self.set.get(number).ok_or(Refused::Missing)?;
                let mut region = region.clone();
                wanted.put(&mut region)?;
                self.set.change_unplaced(number, |old| *old = region)?;
                match &wanted.parent {
                    Some(parent) => self.link(index, number, parent.as_ref()),
                    None => Ok(()),
                }
            }
            Act::Remove(children) => {
                let number = known.ok_or(Refused::Missing)?;
                let Self { set, family, .. } = self;
                let gone = match family {
                    Some(family) => set.remove_unplaced(number, *children, |set, parent| {
                        family.children(set, parent)
                    }),
                    None => set.remove_unplaced(number, *children, RegionSet::children),
                };
                for (gone, _) in gone? {
                    self.open.remove(&gone);
                }
                Ok(())
            }
        }
    }

    /// Gives a region this parent as soon as that is possible.
    fn link(
        &mut self,
        index: usize,
        number: RegionNo,
        parent: Option<&RegionId>,
    ) -> Result<(), Unfit> {
        self.open.remove(&number);
        self.set.set_parent(number, None)?;
        let Some(parent) = parent else {
            return Ok(());
        };
        if parent.is_global() || self.set.global() == Some(number) {
            return Err(Refused::Global.into());
        }
        let above = self.set.find(parent);
        match above.filter(|_| self.set.set_parent(number, above).is_ok()) {
            Some(above) => {
                if let Some(family) = &mut self.family {
                    family.add(above, number);
                }
            }
            None => drop(self.open.insert(number, (index, parent.clone()))),
        }
        Ok(())
    }

    fn finish(mut self) -> Result<RegionSet, Failed> {
        let mut open: Vec<_> = self.open.into_iter().collect();
        open.sort_unstable_by_key(|&(_, (index, _))| index);
        for (number, (index, parent)) in open {
            let failed = |why| Failed { index, why };
            let above = self.set.find(&parent);
            let above = above.ok_or(failed(Unfit::NoParent))?;
            let linked = self.set.set_parent(number, Some(above));
            linked.map_err(|refused| failed(refused.into()))?;
        }
        Ok(self.set)
    }
}

impl Wanted {
    /// Changes everything but the parent.
    fn put(&self, region: &mut Region) -> Result<(), Unfit> {
        if let Some(shape) = &self.shape {
            region.shape = shape.clone();
        }
        if let Some(priority) = self.priority {
            region.priority = priority;
        }
        for (flag, value) in &self.flags {
            let Some(value) = value else {
                region.flags.remove(*flag);
                continue;
            };
            // As the commands have it: an empty list of an extra flag counts as none.
            let is_none = flag.is_extra() && *value == Value::List(List::default());
            let is_misplaced = *flag == CHUNK_UNLOAD && region.id.is_global();
            if is_none || is_misplaced || !region.flags.set(*flag, value.clone()) {
                return Err(Unfit::Value(*flag));
            }
        }
        for &(flag, group) in &self.groups {
            if !region.flags.set_group(flag, group) {
                return Err(Unfit::Group(flag));
            }
        }
        let owners = self.owners.put(&mut region.owners);
        owners.map_err(|TooManyPeople| Unfit::Owners)?;
        let members = self.members.put(&mut region.members);
        members.map_err(|TooManyPeople| Unfit::Members)
    }
}

impl WantedPeople {
    fn put(&self, people: &mut People) -> Result<(), TooManyPeople> {
        if let Some(all) = &self.all {
            *people = all.clone();
        }
        for person in &self.remove {
            people.remove(person);
        }
        for person in &self.add {
            people.add(person.clone())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
