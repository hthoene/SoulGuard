//! The regions at a block, the values of flags there, and the decision.

use std::sync::Arc;

use soulkit::pos::BlockPos;

use super::Acting;
use crate::few::Few;
use crate::flag::{BUILD, Flag, Group, PASSTHROUGH, State, Value};
use crate::rule::{Otherwise, Question};
use crate::set::{Entry, Node, RegionNo, RegionSet};
use crate::view::World;

/// The regions a block belongs to, those with the highest priority first.
#[derive(Clone, Debug)]
pub struct Here<'a> {
    set: &'a RegionSet,
    regions: Few<Entry, 16>,
}

/// The same with a list that lies elsewhere, so that a question copies nothing.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ranked<'a> {
    set: &'a RegionSet,
    entries: &'a [Entry],
}

/// Why something may not be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The world's regions are not known.
    Closed,
    /// A flag says deny.
    Flag {
        /// The flag.
        flag: Flag,
        /// The region that has it, maybe a parent of the one at the place.
        region: RegionNo,
    },
    /// Only members may, and the subject is none.
    NotMember {
        /// The region it would have to be a member of.
        region: RegionNo,
    },
}

/// One step on the way to a decision, for the explanation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// No region sets this flag for the subject.
    Unset(Flag),
    /// A flag has a value here.
    Flag {
        /// The flag.
        flag: Flag,
        /// Its value.
        state: State,
        /// The region at the place.
        region: RegionNo,
        /// The region that has the flag: this one or one of its parents.
        from: RegionNo,
    },
    /// The region protects nothing.
    Passthrough(RegionNo),
    /// The subject is a member of all regions with this priority. It names one of them.
    Member(RegionNo),
    /// The subject is no member of this region.
    NotMember(RegionNo),
    /// No region protects this place.
    Unprotected,
}

/// Whoever wants to know nothing about the steps.
#[inline]
pub(super) fn silent(_: Step) {}

impl<'a> Here<'a> {
    /// The regions at a block of a world.
    pub fn new(world: &'a World, at: BlockPos) -> Self {
        let set = &world.regions;
        let mut regions = Few::new();
        set.at(at, |entry| {
            if set.is_in(&entry, at) {
                regions.push(entry);
            }
        });
        sort(regions.as_mut_slice());
        Self { set, regions }
    }

    #[inline]
    pub(super) fn ranked(&self) -> Ranked<'_> {
        Ranked::new(self.set, self.regions.as_slice())
    }

    /// The regions, those with the highest priority first; without that for the whole world.
    pub fn regions(&self) -> impl ExactSizeIterator<Item = RegionNo> {
        self.regions.as_slice().iter().map(RegionNo::from_entry)
    }

    /// The value of a state flag; `None` if no region says anything, so that its default holds.
    pub fn state(&self, flag: Flag, acting: &Acting<'_>) -> Option<State> {
        self.ranked().find_state(flag, acting).map(|found| found.0)
    }

    /// Whether the flag permits it: its value, or its default. A flag whose default is the right
    /// to build says no without a value; what depends on that right is a [`Question`].
    pub fn allows(&self, flag: Flag, acting: &Acting<'_>) -> bool {
        let default = flag.default() == crate::flag::Default::State(State::Allow);
        self.state(flag, acting)
            .map_or(default, |state| state == State::Allow)
    }

    /// The value of a flag that is neither a state nor a list. Of several regions with the same
    /// priority the first one in the alphabet counts.
    pub fn value(&self, flag: Flag, acting: &Acting<'_>) -> Option<&'a Value> {
        if !self.set.used().has(flag) {
            return None;
        }
        let ranked = self.ranked();
        let holders = ranked.holders(flag, acting);
        let first = holders
            .as_slice()
            .iter()
            .copied()
            .flatten()
            .min_by_key(|holder| self.set.get(holder.region).map(|region| &region.id));
        self.set.get(first?.from)?.flags.value(flag)
    }

    /// Hands over the entries of a list flag, those of all regions with the same priority, maybe
    /// some of them twice. `false` if no region sets it.
    pub fn list(&self, flag: Flag, acting: &Acting<'_>, mut each: impl FnMut(&Arc<str>)) -> bool {
        if !self.set.used().has(flag) {
            return false;
        }
        let ranked = self.ranked();
        let holders = ranked.holders(flag, acting);
        for holder in holders.as_slice().iter().flatten() {
            let region = self.set.get(holder.from);
            if let Some(Value::List(list)) = region.and_then(|region| region.flags.value(flag)) {
                list.iter().for_each(&mut each);
            }
        }
        !holders.is_empty()
    }
}

impl<'a> Ranked<'a> {
    /// These entries, which are in the right order.
    #[inline]
    pub(super) const fn new(set: &'a RegionSet, entries: &'a [Entry]) -> Self {
        Self { set, entries }
    }

    #[inline]
    pub(super) const fn entries(&self) -> &'a [Entry] {
        self.entries
    }

    /// Whether these questions all permit it, by section 4.5 of the specification.
    #[inline]
    pub(super) fn decide(
        &self,
        questions: &[Question],
        acting: &Acting<'_>,
        note: &mut impl FnMut(Step),
    ) -> Result<(), Why> {
        let used = self.set.used();
        for question in questions {
            let mut is_allowed = false;
            for &flag in question.flags {
                let found = if used.has(flag) {
                    self.find_state(flag, acting)
                } else {
                    None
                };
                let Some((state, holder)) = found else {
                    note(Step::Unset(flag));
                    continue;
                };
                note(holder.step(flag, state));
                if state == State::Deny {
                    return Err(holder.why(flag));
                }
                is_allowed = true;
            }
            if !is_allowed && question.otherwise == Otherwise::Build {
                self.may_build(acting, note)?;
            }
        }
        Ok(())
    }

    /// Whether the subject may build here, by section 4.4 of the specification.
    #[inline]
    fn may_build(&self, acting: &Acting<'_>, note: &mut impl FnMut(Step)) -> Result<(), Why> {
        let used = self.set.used();
        let (has_build, has_passthrough) = (used.has(BUILD), used.has(PASSTHROUGH));
        let build = |region| self.own_if(has_build, region, BUILD, acting);
        let passes = |region| {
            let own = self.own_if(has_passthrough, region, PASSTHROUGH, acting);
            own.is_some_and(|(state, _)| state == State::Allow)
        };
        for level in self.levels() {
            let mut remaining = None;
            let mut stranger = None;
            let mut allowed = None;
            for region in level.iter().map(RegionNo::from_entry) {
                if let Some((state, holder)) = build(region) {
                    remaining = Some(region);
                    if !self.is_above(region, level) {
                        if state == State::Deny {
                            note(holder.step(BUILD, state));
                            return Err(holder.why(BUILD));
                        }
                        allowed = Some(holder);
                    }
                } else if passes(region) {
                    note(Step::Passthrough(region));
                } else {
                    remaining = Some(region);
                    // Whoever may build in the child need not be a member of the parent.
                    let stands_for = |child: &Entry| {
                        let child = RegionNo::from_entry(child);
                        self.descends(child, region) && !passes(child)
                    };
                    if stranger.is_none()
                        && !acting.is_member(self.set, region)
                        && !(self.has_children(region) && level.iter().any(stands_for))
                    {
                        stranger = Some(region);
                    }
                }
            }
            if let Some(holder) = allowed {
                note(holder.step(BUILD, State::Allow));
                return Ok(());
            }
            if let Some(region) = stranger {
                note(Step::NotMember(region));
                return Err(Why::NotMember { region });
            }
            if let Some(region) = remaining {
                note(Step::Member(region));
                return Ok(());
            }
        }
        self.may_build_anywhere(acting, note)
    }

    /// The same for the region that is the whole world, behind all others.
    fn may_build_anywhere(
        &self,
        acting: &Acting<'_>,
        note: &mut impl FnMut(Step),
    ) -> Result<(), Why> {
        let global = self.set.global();
        let Some((region, node)) = global.and_then(|region| Some((region, self.set.get(region)?)))
        else {
            note(Step::Unprotected);
            return Ok(());
        };
        if let Some((State::Deny, holder)) = self.own_state(region, BUILD, acting) {
            note(holder.step(BUILD, State::Deny));
            return Err(holder.why(BUILD));
        }
        let protects = match self.own_state(region, PASSTHROUGH, acting) {
            Some((state, _)) => state == State::Deny,
            None => !node.owners.is_empty() || !node.members.is_empty(),
        };
        if !protects {
            note(Step::Unprotected);
            Ok(())
        } else if acting.is_member(self.set, region) {
            note(Step::Member(region));
            Ok(())
        } else {
            note(Step::NotMember(region));
            Err(Why::NotMember { region })
        }
    }

    /// The regions, one priority after the other.
    #[inline]
    fn levels(&self) -> impl Iterator<Item = &[Entry]> {
        self.entries
            .chunk_by(|one, other| one.priority() == other.priority())
    }

    /// The value of a state flag and where it comes from, by section 4.6 of the specification.
    fn find_state(&self, flag: Flag, acting: &Acting<'_>) -> Option<(State, Holder)> {
        for level in self.levels() {
            let mut found = None;
            for region in level.iter().map(RegionNo::from_entry) {
                let Some(own) = self.own_state(region, flag, acting) else {
                    continue;
                };
                if self.is_above(region, level) {
                    continue;
                }
                if own.0 == State::Deny {
                    return Some(own);
                }
                found = found.or(Some(own));
            }
            if found.is_some() {
                return found;
            }
        }
        self.own_state(self.set.global()?, flag, acting)
    }

    /// The regions whose value of a flag counts here: those of the first priority that has one.
    fn holders(&self, flag: Flag, acting: &Acting<'_>) -> Few<Option<Holder>, 16> {
        let mut holders = Few::new();
        for level in self.levels() {
            for region in level.iter().map(RegionNo::from_entry) {
                if let Some((holder, _)) = self.own(region, flag, acting)
                    && !self.is_above(region, level)
                {
                    holders.push(Some(holder));
                }
            }
            if !holders.is_empty() {
                return holders;
            }
        }
        let global = self.set.global();
        if let Some((holder, _)) = global.and_then(|region| self.own(region, flag, acting)) {
            holders.push(Some(holder));
        }
        holders
    }

    /// Who has the value of a flag that a region at this place gives the subject: itself or the
    /// first of its parents that has one for the subject.
    #[inline]
    fn own(&self, region: RegionNo, flag: Flag, acting: &Acting<'_>) -> Option<(Holder, &'a Node)> {
        let (from, node) = self.set.nodes(region).find(|&(number, node)| {
            let flags = &node.region.flags;
            flags.has(flag)
                && (!flags.is_grouped(flag)
                    || self.is_in_group(flags.group(flag), number, node, acting))
        })?;
        Some((Holder { region, from }, node))
    }

    #[inline]
    fn own_state(
        &self,
        region: RegionNo,
        flag: Flag,
        acting: &Acting<'_>,
    ) -> Option<(State, Holder)> {
        let (holder, node) = self.own(region, flag, acting)?;
        Some((node.region.flags.state(flag)?, holder))
    }

    #[inline]
    fn own_if(
        &self,
        is_used: bool,
        region: RegionNo,
        flag: Flag,
        acting: &Acting<'_>,
    ) -> Option<(State, Holder)> {
        if is_used {
            self.own_state(region, flag, acting)
        } else {
            None
        }
    }

    /// Whether the subject belongs to the group of a flag on this region. Whoever belongs to a
    /// child at this place belongs to the parent as well, unless the parent stands above it.
    fn is_in_group(
        &self,
        group: Group,
        region: RegionNo,
        node: &Node,
        acting: &Acting<'_>,
    ) -> bool {
        let mut standing = acting.standing(self.set, region);
        if node.children > 0 {
            let is_here = self
                .entries
                .iter()
                .any(|here| RegionNo::from_entry(here) == region);
            for entry in self.entries {
                let child = RegionNo::from_entry(entry);
                if (!is_here || entry.priority() >= node.region.priority)
                    && self.descends(child, region)
                {
                    standing = standing.max(acting.standing(self.set, child));
                }
            }
        }
        group.holds(standing)
    }

    /// Whether a region is the parent of another one of these, directly or through others. What
    /// the child does not say itself, it has from the parent, so the parent need not be asked.
    #[inline]
    fn is_above(&self, region: RegionNo, level: &[Entry]) -> bool {
        level.len() > 1
            && self.has_children(region)
            && level
                .iter()
                .any(|child| self.descends(RegionNo::from_entry(child), region))
    }

    #[inline]
    fn has_children(&self, region: RegionNo) -> bool {
        self.set.node(region).is_some_and(|node| node.children > 0)
    }

    #[inline]
    fn descends(&self, child: RegionNo, parent: RegionNo) -> bool {
        let mut above = self.set.nodes(child).skip(1);
        above.any(|(number, _)| number == parent)
    }
}

/// Puts entries in the order of [`Here`].
#[inline]
pub(super) fn sort(entries: &mut [Entry]) {
    entries.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.priority()));
}

/// Where the value of a flag comes from.
#[derive(Clone, Copy, Debug)]
struct Holder {
    /// The region at the place.
    region: RegionNo,
    /// This one or one of its parents.
    from: RegionNo,
}

impl Holder {
    const fn step(self, flag: Flag, state: State) -> Step {
        Step::Flag {
            flag,
            state,
            region: self.region,
            from: self.from,
        }
    }

    const fn why(self, flag: Flag) -> Why {
        Why::Flag {
            flag,
            region: self.from,
        }
    }
}
