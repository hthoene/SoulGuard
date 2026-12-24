//! The regions of a world, their parents, and changing them.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::few::Few;

use super::grid::{Entry, Grid};
use super::names::Names;
use crate::flag::{FlagSet, Flags};
use crate::region::{Region, RegionId, Shape};

/// Regions of one world.
pub const MAX_REGIONS: usize = 100_000;

/// Regions that are copied together when one of them changes.
pub(super) const BLOCK: usize = 64;

/// A region of one [`RegionSet`], as a number. It stays the same as long as the region exists,
/// and later belongs to another one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionNo(u32);

/// All regions of a world in one consistent state. Copies are cheap and independent.
#[derive(Clone, Default)]
pub struct RegionSet {
    pub(super) blocks: Arc<[Arc<Block>]>,
    /// The first unused place; each one names the next.
    free: Option<RegionNo>,
    count: usize,
    grid: Grid,
    names: Names,
    global: Option<RegionNo>,
    /// The flags that at least one region sets.
    used: FlagSet,
    /// How many regions set each flag; empty without regions.
    uses: Arc<[u32]>,
}

pub(super) type Block = [Slot; BLOCK];

#[derive(Clone, Debug)]
pub(super) enum Slot {
    Free(Option<RegionNo>),
    Used(Node),
}

/// A region and its place among the others.
#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub(crate) region: Region,
    pub(crate) parent: Option<RegionNo>,
    /// How many regions have this one as their parent.
    pub(crate) children: u32,
}

/// Why a change was refused. Nothing has changed then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The name is taken.
    Exists,
    /// There is no such region.
    Missing,
    /// The world has [`MAX_REGIONS`].
    TooMany,
    /// The region for the whole world has neither a place nor a parent, and is none.
    Global,
    /// The region would be its own parent, directly or through others.
    Circle,
    /// It has children, and nobody said what becomes of them.
    HasChildren,
}

/// What becomes of the children of a region that is removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Children {
    /// A region with children is not removed.
    Refuse,
    /// They are removed as well, with their own children.
    Remove,
    /// They lose their parent.
    Release,
}

impl RegionNo {
    #[inline]
    pub(crate) const fn from_entry(entry: &Entry) -> Self {
        Self(entry.number())
    }

    /// The number of a region from [`Self::get`].
    #[inline]
    pub(crate) const fn of(number: u32) -> Self {
        Self(number)
    }

    #[inline]
    pub(crate) const fn get(self) -> u32 {
        self.0
    }

    #[allow(clippy::cast_possible_truncation, reason = "at most 100,000 regions")]
    pub(super) const fn at(block: usize, place: usize) -> Self {
        Self((block * BLOCK + place) as u32)
    }

    #[inline]
    const fn place(self) -> (usize, usize) {
        (self.0 as usize / BLOCK, self.0 as usize % BLOCK)
    }
}

impl Node {
    /// How the region stands in the grid; `None` without a place.
    fn entry(&self, number: RegionNo) -> Option<Entry> {
        let region = &self.region;
        let is_partly = matches!(region.shape, Shape::Prism(_));
        let area = region.shape.bounds()?;
        Some(Entry::new(&area, number.0, is_partly, region.priority))
    }
}

impl RegionSet {
    /// How many regions there are, that for the whole world included.
    #[inline]
    pub const fn len(&self) -> usize {
        self.count
    }

    /// Whether there is no region.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Whether nothing has changed between the two: one is a copy of the other. Two sets that
    /// were made separately differ, whatever they hold.
    pub fn is_same(&self, other: &Self) -> bool {
        self.is_empty() && other.is_empty() || Arc::ptr_eq(&self.blocks, &other.blocks)
    }

    /// Whether a region can hold anybody up: one with a place, or that for the whole world.
    #[inline]
    pub const fn protects(&self) -> bool {
        self.global.is_some() || !self.grid.is_empty()
    }

    /// The flags that at least one region sets.
    #[inline]
    pub const fn used(&self) -> &FlagSet {
        &self.used
    }

    /// The region for the whole world, if there is one.
    #[inline]
    pub const fn global(&self) -> Option<RegionNo> {
        self.global
    }

    /// The region with this name.
    pub fn find(&self, id: &RegionId) -> Option<RegionNo> {
        let numbers = self.names.find(id).map(RegionNo);
        numbers
            .into_iter()
            .find(|&number| self.get(number).is_some_and(|region| region.id == *id))
    }

    /// The region with this number.
    #[inline]
    pub fn get(&self, number: RegionNo) -> Option<&Region> {
        self.node(number).map(|node| &node.region)
    }

    /// The parent of a region.
    #[inline]
    pub fn parent(&self, number: RegionNo) -> Option<RegionNo> {
        self.node(number)?.parent
    }

    /// The region and its parents, from the child upwards.
    #[inline]
    pub fn line(&self, number: RegionNo) -> impl Iterator<Item = (RegionNo, &Region)> {
        self.nodes(number)
            .map(|(number, node)| (number, &node.region))
    }

    /// The regions that have this one as their parent.
    pub fn children(&self, number: RegionNo) -> Vec<RegionNo> {
        let count = self.node(number).map_or(0, |node| node.children);
        if count == 0 {
            return Vec::new();
        }
        let all = self
            .all_nodes()
            .filter(|(_, node)| node.parent == Some(number));
        all.map(|(number, _)| number).take(count as usize).collect()
    }

    /// All regions, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (RegionNo, &Region)> {
        self.all_nodes()
            .map(|(number, node)| (number, &node.region))
    }

    /// All regions with the names of their parents, as [`Self::build`] takes them; straight after
    /// it in the same order.
    pub fn stored(&self) -> impl Iterator<Item = (&Region, Option<&RegionId>)> {
        self.all_nodes().map(|(_, node)| {
            let parent = node.parent.and_then(|parent| self.get(parent));
            (&node.region, parent.map(|parent| &parent.id))
        })
    }

    /// The regions this block belongs to: the one with the highest priority first, equal ones by
    /// their names. Without that for the whole world.
    pub fn containing(&self, at: BlockPos) -> Vec<RegionNo> {
        let mut found = Vec::new();
        self.at(at, |entry| {
            if self.is_in(&entry, at) {
                found.push((Reverse(entry.priority()), RegionNo::from_entry(&entry)));
            }
        });
        found.sort_by_key(|&(priority, number)| {
            (priority, self.get(number).map(|region| &region.id))
        });
        found.into_iter().map(|(_, number)| number).collect()
    }

    /// Whether every region at `then` is one at `now` as well. Without memory of its own as long as
    /// no more than 16 lie there.
    #[inline]
    pub fn has_all_of(&self, now: BlockPos, then: BlockPos) -> bool {
        now == then || {
            let (now, then) = (self.numbers(now), self.numbers(then));
            then.as_slice()
                .iter()
                .all(|one| now.as_slice().contains(one))
        }
    }

    /// Whether the same regions lie at both blocks.
    #[inline]
    pub fn is_alike(&self, one: BlockPos, other: BlockPos) -> bool {
        one == other || self.grid.is_empty() || {
            let (one, other) = (self.numbers(one), self.numbers(other));
            let (one, other) = (one.as_slice(), other.as_slice());
            one.len() == other.len() && one.iter().all(|number| other.contains(number))
        }
    }

    #[inline]
    fn numbers(&self, at: BlockPos) -> Few<u32, 16> {
        let mut numbers = Few::new();
        self.at(at, |entry| {
            if self.is_in(&entry, at) {
                numbers.push(entry.number());
            }
        });
        numbers
    }

    /// The regions with a block in this box, in no particular order.
    pub fn touching(&self, area: &BlockBox) -> Vec<RegionNo> {
        let mut found = Vec::new();
        self.near(area, |entry| found.push(RegionNo::from_entry(&entry)));
        found.retain(|&number| {
            let shape = self.get(number).map(|region| &region.shape);
            shape.is_some_and(|shape| shape.meets(area))
        });
        found
    }

    #[inline]
    pub(crate) fn node(&self, number: RegionNo) -> Option<&Node> {
        let (block, place) = number.place();
        match &self.blocks.get(block)?[place] {
            Slot::Used(node) => Some(node),
            Slot::Free(_) => None,
        }
    }

    /// The region and its parents, from the child upwards.
    #[inline]
    pub(crate) fn nodes(&self, number: RegionNo) -> impl Iterator<Item = (RegionNo, &Node)> {
        let with_node = |number| self.node(number).map(|node| (number, node));
        std::iter::successors(with_node(number), move |(_, node)| {
            node.parent.and_then(with_node)
        })
    }

    fn all_nodes(&self) -> impl Iterator<Item = (RegionNo, &Node)> {
        self.blocks.iter().enumerate().flat_map(|(block, slots)| {
            slots
                .iter()
                .enumerate()
                .filter_map(move |(place, slot)| match slot {
                    Slot::Used(node) => Some((RegionNo::at(block, place), node)),
                    Slot::Free(_) => None,
                })
        })
    }

    /// Each region whose box holds the block.
    #[inline]
    pub(crate) fn at(&self, at: BlockPos, found: impl FnMut(Entry)) {
        self.grid.at(at, found);
    }

    /// Each region whose box meets this one.
    #[inline]
    pub(crate) fn near(&self, area: &BlockBox, mut found: impl FnMut(Entry)) {
        // A box over half of the world: there are fewer regions than cells.
        if self.grid.cost(area) > 16 + self.count as u64 {
            let entries = self
                .all_nodes()
                .filter_map(|(number, node)| node.entry(number));
            entries.filter(|entry| entry.meets(area)).for_each(found);
        } else {
            self.grid.near(area, &mut found);
        }
    }

    /// Whether the block, which lies in the entry's box, belongs to the region.
    #[inline]
    pub(crate) fn is_in(&self, entry: &Entry, at: BlockPos) -> bool {
        !entry.is_partly()
            || self
                .get(RegionNo::from_entry(entry))
                .is_some_and(|region| region.shape.contains(at))
    }
}

/// Changing.
impl RegionSet {
    /// Many regions at once, each with the name of its parent; much faster than one after the
    /// other. What cannot be done is left out and returned with its reason: a region, or only its
    /// parent if that is missing or would make a circle.
    pub fn build(
        regions: impl IntoIterator<Item = (Region, Option<RegionId>)>,
    ) -> (Self, Vec<(RegionId, Refused)>) {
        let mut problems = Vec::new();
        let mut nodes: Vec<Node> = Vec::new();
        let mut parents = Vec::new();
        let mut names = HashSet::new();
        #[allow(
            clippy::mutable_key_type,
            reason = "what a list names is no part of its hash"
        )]
        let mut known: HashSet<ByContent> = HashSet::new();
        for (mut region, parent) in regions {
            let refused = if nodes.len() == MAX_REGIONS {
                Some(Refused::TooMany)
            } else if is_misplaced(&region) {
                Some(Refused::Global)
            } else {
                (!names.insert(region.id.clone())).then_some(Refused::Exists)
            };
            if let Some(refused) = refused {
                problems.push((region.id, refused));
                continue;
            }
            let flags = ByContent(region.flags);
            region.flags = if let Some(same) = known.get(&flags) {
                same.0.clone()
            } else {
                known.insert(ByContent(flags.0.clone()));
                flags.0
            };
            parents.push(parent);
            nodes.push(Node {
                region,
                parent: None,
                children: 0,
            });
        }

        let mut set = Self::of(nodes);
        // The blocks belong to this set alone, so nothing is copied here.
        for (index, parent) in parents.into_iter().enumerate() {
            let Some(parent) = parent else { continue };
            let number = RegionNo::at(index / BLOCK, index % BLOCK);
            let done = match set.find(&parent) {
                Some(parent) => set.set_parent(number, Some(parent)),
                None => Err(Refused::Missing),
            };
            if let (Err(refused), Some(region)) = (done, set.get(number)) {
                problems.push((region.id.clone(), refused));
            }
        }
        (set, problems)
    }

    /// The set of these regions, which have different names and no parents.
    fn of(nodes: Vec<Node>) -> Self {
        let mut set = Self {
            count: nodes.len(),
            ..Self::default()
        };
        let mut blocks = Vec::with_capacity(nodes.len().div_ceil(BLOCK));
        let mut nodes = nodes.into_iter().peekable();
        while nodes.peek().is_some() {
            blocks.push(set.block(blocks.len(), &mut nodes));
        }
        set.blocks = blocks.into();
        set.global = set.find_global();
        set.grid = Grid::of(
            set.all_nodes()
                .filter_map(|(number, node)| node.entry(number)),
        );
        set.names = Names::of(set.iter().map(|(number, region)| (&region.id, number.0)));
        let mut uses = vec![0; if set.count == 0 { 0 } else { FlagSet::CAPACITY }];
        let mut used = FlagSet::EMPTY;
        for (_, region) in set.iter() {
            let flags = region.flags.all();
            used = used.union(&flags);
            for flag in flags.iter() {
                uses[flag.number()] += 1;
            }
        }
        set.used = used;
        set.uses = uses.into();
        set
    }

    fn find_global(&self) -> Option<RegionNo> {
        let mut all = self.iter();
        all.find(|(_, region)| region.id.is_global())
            .map(|(number, _)| number)
    }

    /// A new block with the next regions. Its other places become the first free ones.
    fn block(&mut self, number: usize, nodes: &mut impl Iterator<Item = Node>) -> Arc<Block> {
        let mut block = [const { Slot::Free(None) }; BLOCK];
        let mut used = 0;
        for (slot, node) in block.iter_mut().zip(nodes) {
            *slot = Slot::Used(node);
            used += 1;
        }
        for place in (used..BLOCK).rev() {
            block[place] = Slot::Free(self.free);
            self.free = Some(RegionNo::at(number, place));
        }
        Arc::new(block)
    }

    /// Adds a region without a parent.
    pub fn insert(&mut self, region: Region) -> Result<RegionNo, Refused> {
        let (number, entry) = self.insert_unplaced(region)?;
        if let Some(entry) = entry {
            self.grid.insert(entry);
        }
        Ok(number)
    }

    /// The same, but the grid does not know it before [`Self::place_since`].
    pub(super) fn insert_unplaced(
        &mut self,
        region: Region,
    ) -> Result<(RegionNo, Option<Entry>), Refused> {
        if is_misplaced(&region) {
            return Err(Refused::Global);
        }
        if self.find(&region.id).is_some() {
            return Err(Refused::Exists);
        }
        if self.count == MAX_REGIONS {
            return Err(Refused::TooMany);
        }
        if self.free.is_none() {
            let block = self.block(self.blocks.len(), &mut std::iter::empty());
            self.blocks = self.blocks.iter().cloned().chain([block]).collect();
        }
        let number = self.free.ok_or(Refused::TooMany)?;
        let slot = self.slot(number).ok_or(Refused::TooMany)?;
        let Slot::Free(next) = *slot else {
            return Err(Refused::TooMany);
        };
        let node = Node {
            region,
            parent: None,
            children: 0,
        };
        let entry = node.entry(number);
        let (id, flags) = (node.region.id.clone(), node.region.flags.all());
        *slot = Slot::Used(node);
        self.free = next;
        self.count += 1;
        self.names.insert(&id, number.0);
        if id.is_global() {
            self.global = Some(number);
        }
        self.count_flags(&FlagSet::EMPTY, &flags);
        Ok((number, entry))
    }

    /// Changes a region. Its name stays whatever `change` does to it.
    pub fn change(
        &mut self,
        number: RegionNo,
        change: impl FnOnce(&mut Region),
    ) -> Result<(), Refused> {
        let [old, new] = self.change_unplaced(number, change)?;
        if old != new {
            if let Some(entry) = old {
                self.grid.remove(entry);
            }
            if let Some(entry) = new {
                self.grid.insert(entry);
            }
        }
        Ok(())
    }

    /// The same, but the grid does not know it before [`Self::place_since`].
    pub(super) fn change_unplaced(
        &mut self,
        number: RegionNo,
        change: impl FnOnce(&mut Region),
    ) -> Result<[Option<Entry>; 2], Refused> {
        let node = self.node(number).ok_or(Refused::Missing)?;
        let mut new = node.clone();
        change(&mut new.region);
        new.region.id = node.region.id.clone();
        if is_misplaced(&new.region) {
            return Err(Refused::Global);
        }
        let entries = [node.entry(number), new.entry(number)];
        let flags = [node.region.flags.all(), new.region.flags.all()];
        if let Some(slot) = self.slot(number) {
            *slot = Slot::Used(new);
        }
        self.count_flags(&flags[0], &flags[1]);
        Ok(entries)
    }

    /// Tells the grid what is different since `old`, the state before some changes without it.
    pub(super) fn place_since(&mut self, old: &Self) {
        let (mut gone, mut come) = (Vec::new(), Vec::new());
        for block in 0..self.blocks.len().max(old.blocks.len()) {
            if let (Some(old), Some(now)) = (old.blocks.get(block), self.blocks.get(block))
                && Arc::ptr_eq(old, now)
            {
                continue;
            }
            for place in 0..BLOCK {
                let number = RegionNo::at(block, place);
                let [old, now] = [old, self].map(|set| set.node(number)?.entry(number));
                if old != now {
                    gone.extend(old);
                    come.extend(now);
                }
            }
        }
        if !gone.is_empty() || !come.is_empty() {
            self.grid.replace(&gone, &come);
        }
    }

    /// Gives a region a parent or takes it away.
    pub fn set_parent(
        &mut self,
        number: RegionNo,
        parent: Option<RegionNo>,
    ) -> Result<(), Refused> {
        let old = self.node(number).ok_or(Refused::Missing)?.parent;
        if let Some(parent) = parent {
            self.node(parent).ok_or(Refused::Missing)?;
            if self
                .global
                .is_some_and(|global| global == parent || global == number)
            {
                return Err(Refused::Global);
            }
            if self.nodes(parent).any(|(above, _)| above == number) {
                return Err(Refused::Circle);
            }
        }
        if old != parent {
            self.edit(number, |node| node.parent = parent);
            if let Some(old) = old {
                self.edit(old, |node| node.children -= 1);
            }
            if let Some(new) = parent {
                self.edit(new, |node| node.children += 1);
            }
        }
        Ok(())
    }

    /// Removes a region and says how many are gone.
    pub fn remove(&mut self, number: RegionNo, children: Children) -> Result<usize, Refused> {
        let gone = self.remove_unplaced(number, children, Self::children)?;
        for entry in gone.iter().filter_map(|gone| gone.1) {
            self.grid.remove(entry);
        }
        Ok(gone.len())
    }

    /// The same, but the grid does not know it before [`Self::place_since`]. `find` finds the
    /// children of a region. Answers who is gone.
    pub(super) fn remove_unplaced(
        &mut self,
        number: RegionNo,
        children: Children,
        find: impl Fn(&Self, RegionNo) -> Vec<RegionNo>,
    ) -> Result<Vec<(RegionNo, Option<Entry>)>, Refused> {
        let has_children = self.node(number).ok_or(Refused::Missing)?.children > 0;
        let mut gone = vec![number];
        if has_children {
            match children {
                Children::Refuse => return Err(Refused::HasChildren),
                Children::Release => {
                    for child in find(self, number) {
                        self.set_parent(child, None)?;
                    }
                }
                Children::Remove => {
                    let mut next = 0;
                    while let Some(&parent) = gone.get(next) {
                        gone.extend(find(self, parent));
                        next += 1;
                    }
                }
            }
        }
        // Children go before their parents.
        let mut taken = Vec::with_capacity(gone.len());
        for &number in gone.iter().rev() {
            self.set_parent(number, None)?;
            taken.push((number, self.take(number)));
        }
        Ok(taken)
    }

    /// As long as there is a region for the whole world, handlers are awake for it. One that says
    /// nothing any more is as good as none.
    pub fn forget_empty_global(&mut self) {
        let global = self
            .global
            .and_then(|number| Some((number, self.get(number)?)));
        if let Some((number, region)) = global
            && *region == Region::new(region.id.clone(), Shape::Nowhere)
        {
            // Nothing can have it as its parent, so nothing refuses.
            let _ = self.remove(number, Children::Refuse);
        }
    }

    /// Removes a region without parent and children, and answers how it stands in the grid.
    fn take(&mut self, number: RegionNo) -> Option<Entry> {
        let free = self.free;
        let slot = self.slot(number)?;
        let Slot::Used(node) = std::mem::replace(slot, Slot::Free(free)) else {
            return None;
        };
        self.free = Some(number);
        self.count -= 1;
        self.names.remove(&node.region.id, number.0);
        if self.global == Some(number) {
            self.global = None;
        }
        self.count_flags(&node.region.flags.all(), &FlagSet::EMPTY);
        node.entry(number)
    }

    fn slot(&mut self, number: RegionNo) -> Option<&mut Slot> {
        let (block, place) = number.place();
        let block = Arc::make_mut(&mut self.blocks).get_mut(block)?;
        Some(&mut Arc::make_mut(block)[place])
    }

    fn edit(&mut self, number: RegionNo, change: impl FnOnce(&mut Node)) {
        if let Some(Slot::Used(node)) = self.slot(number) {
            change(node);
        }
    }

    fn count_flags(&mut self, old: &FlagSet, new: &FlagSet) {
        if old == new {
            return;
        }
        if self.uses.is_empty() {
            self.uses = vec![0; FlagSet::CAPACITY].into();
        }
        let uses = Arc::make_mut(&mut self.uses);
        for flag in old
            .union(new)
            .iter()
            .filter(|&flag| old.has(flag) != new.has(flag))
        {
            let count = &mut uses[flag.number()];
            if new.has(flag) {
                *count += 1;
            } else {
                *count -= 1;
            }
            self.used.put(flag, *count > 0);
        }
    }
}

/// Whether the region for the whole world has a place.
fn is_misplaced(region: &Region) -> bool {
    region.id.is_global() && region.shape != Shape::Nowhere
}

/// Flags that are looked up by their content.
struct ByContent(Flags);

impl PartialEq for ByContent {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for ByContent {}

impl std::hash::Hash for ByContent {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash_roughly(state);
    }
}

impl fmt::Debug for RegionSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let regions = self.all_nodes();
        f.debug_map()
            .entries(regions.map(|(number, node)| (number.0, node)))
            .finish()
    }
}

#[cfg(test)]
mod tests;
