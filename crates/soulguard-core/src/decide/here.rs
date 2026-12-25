//! The regions at a block, the values of flags there, and the decision.

use std::cmp::Reverse;
use std::sync::Arc;

use soulkit::pos::BlockPos;
use soulkit_protect::Few;

use super::Acting;
use crate::flag::{BUILD, Flag, FlagSet, List, PASSTHROUGH, Standing, State, Value};
use crate::rule::{Otherwise, Question};
use crate::set::{Entry, Node, RegionNo, RegionSet};
use crate::view::World;

/// The regions a block belongs to, and those that have a say there.
#[derive(Clone, Debug)]
pub struct Here<'a> {
    regions: Few<Entry, 16>,
    ranked: Ranked<'a>,
}

/// The regions that have a say at a place, those with the highest priority first: the ones that
/// lie there and all their parents, wherever these lie. Without that for the whole world.
#[derive(Clone, Debug)]
pub(super) struct Ranked<'a> {
    set: &'a RegionSet,
    /// The flags that can have a value.
    used: FlagSet,
    ranks: Few<Rank, 16>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Rank {
    region: RegionNo,
    priority: i32,
    /// Whether a child with the same or a higher priority has a say as well. What the child does
    /// not say itself, it has from this one, so this one need not be asked.
    is_covered: bool,
}

/// Why something may not be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The world's regions are not known.
    Closed,
    /// A setting forbids it in the whole world.
    Setting,
    /// Another plugin refuses it, which was asked, and says so itself.
    Plugin,
    /// A flag says deny.
    Flag {
        /// The flag.
        flag: Flag,
        /// The region that has it, maybe a parent of the one that was asked.
        region: RegionNo,
    },
    /// The setting `edits-only-inside-regions` keeps editing tools out of here.
    Outside,
    /// Only members may, and the subject is none.
    NotMember {
        /// The region it would have to be a member of.
        region: RegionNo,
    },
}

/// One step on the way to a decision, for the explanation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A setting forbids it in the whole world.
    Setting,
    /// No region sets this flag for the subject.
    Unset(Flag),
    /// A flag has a value here.
    Flag {
        /// The flag.
        flag: Flag,
        /// Its value.
        state: State,
        /// The region that was asked: one at the place, or a parent that stands above it.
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
        let entries = regions.as_mut_slice();
        entries.sort_unstable_by_key(|entry| Reverse(entry.priority()));
        let ranked = Ranked::new(world, entries);
        Self { regions, ranked }
    }

    #[inline]
    pub(super) const fn ranked(&self) -> &Ranked<'a> {
        &self.ranked
    }

    /// The regions the block lies in, those with the highest priority first; without that for the
    /// whole world.
    pub fn regions(&self) -> impl ExactSizeIterator<Item = RegionNo> {
        self.regions.as_slice().iter().map(RegionNo::from_entry)
    }

    /// The value of a state flag; `None` if no region says anything, so that its default holds.
    pub fn state(&self, flag: Flag, acting: &Acting<'_>) -> Option<State> {
        let is_used = self.ranked.used.has(flag);
        let found = is_used.then(|| self.ranked.find_state(flag, acting));
        found.flatten().map(|found| found.0)
    }

    /// Whether the flag permits it: its value, or its default. A flag whose default is the right
    /// to build says no without a value; what depends on that right is a [`Question`].
    pub fn allows(&self, flag: Flag, acting: &Acting<'_>) -> bool {
        let default = flag.default() == crate::flag::Default::State(State::Allow);
        self.state(flag, acting)
            .map_or(default, |state| state == State::Allow)
    }

    /// Whether the subject may build here, by section 4.4 of the specification.
    pub fn may_build(&self, acting: &Acting<'_>) -> bool {
        self.ranked.may_build(acting, &mut silent).is_ok()
    }

    /// Whether one of these state flags permits it, as one [`Question`] asks them; `None` if none of
    /// them has a value here.
    pub fn answer(&self, flags: &[Flag], acting: &Acting<'_>) -> Option<bool> {
        match self.ranked.is_allowed(flags, acting, &mut silent) {
            Ok(is_allowed) => is_allowed.then_some(true),
            Err(_) => Some(false),
        }
    }

    /// Whether the flag permits it, and why not. For flags whose default is allow.
    pub fn permits(&self, flag: Flag, acting: &Acting<'_>) -> Result<(), Why> {
        self.ranked.permits(flag, acting)
    }

    /// The value of a state flag with the region that was asked and the one that has it, maybe a parent
    /// of the other.
    pub fn state_source(&self, flag: Flag, acting: &Acting<'_>) -> Option<(State, [RegionNo; 2])> {
        let is_used = self.ranked.used.has(flag);
        let (state, holder) = is_used.then(|| self.ranked.find_state(flag, acting))??;
        Some((state, [holder.region, holder.from]))
    }

    /// The value of a flag that is neither a state nor a list. Of several regions with the same
    /// priority the first one in the alphabet counts.
    pub fn value(&self, flag: Flag, acting: &Acting<'_>) -> Option<&'a Value> {
        self.source(flag, acting).map(|(_, value)| value)
    }

    /// The same with the region that has the flag, maybe a parent of the one that was asked.
    pub fn source(&self, flag: Flag, acting: &Acting<'_>) -> Option<(RegionNo, &'a Value)> {
        let set = self.ranked.set;
        if !self.ranked.used.has(flag) {
            return None;
        }
        let holders = self.ranked.holders(flag, acting);
        let first = holders
            .as_slice()
            .iter()
            .copied()
            .flatten()
            .min_by_key(|holder| set.get(holder.region).map(|region| &region.id));
        let from = first?.from;
        Some((from, set.get(from)?.flags.value(flag)?))
    }

    /// Whether this region gives the subject a value of the flag here, no matter whether another
    /// one counts instead.
    pub fn has_source(&self, flag: Flag, region: RegionNo, acting: &Acting<'_>) -> bool {
        let ranked = &self.ranked;
        let ranks = ranked.ranks.as_slice().iter().map(|rank| rank.region);
        ranks.chain(ranked.set.global()).any(|asked| {
            let own = ranked.own(asked, flag, acting);
            own.is_some_and(|(holder, _)| holder.from == region)
        })
    }

    /// Whether a list flag names something, by the regions with the highest priority that set it.
    pub fn is_listed(
        &self,
        flag: Flag,
        acting: &Acting<'_>,
        is_it: impl Fn(&List) -> bool,
    ) -> bool {
        let list = (flag, State::Deny);
        let is_it = |_, list: &List| is_it(list);
        let listed = self.ranked.listed(list, acting, is_it, &mut silent);
        listed.is_some()
    }

    /// What each region here says with a list flag, no matter whose value counts: the one with the
    /// highest priority first, then by name, and that for the whole world last. The same list is
    /// there once.
    pub fn lists(&self, flag: Flag, acting: &Acting<'_>) -> Vec<&'a List> {
        let (set, mut lists) = (self.ranked.set, Vec::new());
        if !self.ranked.used.has(flag) {
            return lists;
        }
        let mut regions: Vec<_> = self.regions().collect();
        let rank = |region: RegionNo| {
            let region = set.get(region)?;
            Some((Reverse(region.priority), &region.id))
        };
        regions.sort_by(|one, other| rank(*one).cmp(&rank(*other)));
        for region in regions.into_iter().chain(set.global()) {
            let own = self.ranked.own(region, flag, acting);
            if let Some((_, node)) = own
                && let Some(Value::List(list)) = node.region.flags.value(flag)
                && !lists.contains(&list)
            {
                lists.push(list);
            }
        }
        lists
    }

    /// Hands over the entries of a list flag, those of all regions with the same priority, maybe
    /// some of them twice. `false` if no region sets it.
    pub fn list(&self, flag: Flag, acting: &Acting<'_>, mut each: impl FnMut(&Arc<str>)) -> bool {
        let set = self.ranked.set;
        if !self.ranked.used.has(flag) {
            return false;
        }
        let holders = self.ranked.holders(flag, acting);
        for holder in holders.as_slice().iter().flatten() {
            let region = set.get(holder.from);
            if let Some(Value::List(list)) = region.and_then(|region| region.flags.value(flag)) {
                list.iter().for_each(&mut each);
            }
        }
        !holders.is_empty()
    }
}

impl<'a> Ranked<'a> {
    /// Those that have a say where these entries lie.
    #[inline]
    pub(super) fn new(world: &'a World, entries: &[Entry]) -> Self {
        let set = &world.regions;
        let mut ranks = Few::<Rank, 16>::new();
        for entry in entries {
            ranks.push(Rank {
                region: RegionNo::from_entry(entry),
                priority: entry.priority(),
                is_covered: false,
            });
        }
        for entry in entries {
            // The highest priority on the way up to a parent.
            let mut highest = entry.priority();
            for (region, node) in set.nodes(RegionNo::from_entry(entry)).skip(1) {
                let priority = node.region.priority;
                let is_covered = priority <= highest;
                highest = highest.max(priority);
                let mut known = ranks.as_mut_slice().iter_mut();
                if let Some(rank) = known.find(|rank| rank.region == region) {
                    rank.is_covered |= is_covered;
                } else {
                    ranks.push(Rank {
                        region,
                        priority,
                        is_covered,
                    });
                }
            }
        }
        let in_order = ranks.as_mut_slice();
        in_order.sort_unstable_by_key(|rank| Reverse(rank.priority));
        Self {
            set,
            used: world.used(),
            ranks,
        }
    }

    /// Whether these questions all permit it, by section 4.5 of the specification.
    #[inline]
    pub(super) fn decide(
        &self,
        questions: &[Question],
        acting: &Acting<'_>,
        note: &mut impl FnMut(Step),
    ) -> Result<(), Why> {
        for question in questions {
            let is_allowed = self.is_allowed(question.flags, acting, note)?;
            if !is_allowed && question.otherwise == Otherwise::Build {
                self.may_build(acting, note)?;
            }
        }
        Ok(())
    }

    /// Whether one of these flags permits it; an error if one of them refuses, `false` if none has
    /// a value.
    #[inline]
    fn is_allowed(
        &self,
        flags: &[Flag],
        acting: &Acting<'_>,
        note: &mut impl FnMut(Step),
    ) -> Result<bool, Why> {
        // Whoever is behind it, a flag for nature does not hold for some people only.
        let nobody = Acting::nature();
        let mut is_allowed = false;
        for &flag in flags {
            let found = if self.used.has(flag) {
                let acting = if flag.is_nature() { &nobody } else { acting };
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
        Ok(is_allowed)
    }

    /// What this list flag says if it names something: `state`, with the reason for a deny. `is_it`
    /// says whether the list of a region means it.
    pub(super) fn listed(
        &self,
        (flag, state): (Flag, State),
        acting: &Acting<'_>,
        is_it: impl Fn(RegionNo, &List) -> bool,
        note: &mut impl FnMut(Step),
    ) -> Option<Result<(), Why>> {
        for holder in self.holders(flag, acting).as_slice().iter().flatten() {
            let region = self.set.get(holder.from);
            if let Some(Value::List(list)) = region.and_then(|region| region.flags.value(flag))
                && is_it(holder.region, list)
            {
                note(holder.step(flag, state));
                return Some(match state {
                    State::Allow => Ok(()),
                    State::Deny => Err(holder.why(flag)),
                });
            }
        }
        None
    }

    /// Whether the flag permits it, and why not. For flags whose default is allow.
    pub(super) fn permits(&self, flag: Flag, acting: &Acting<'_>) -> Result<(), Why> {
        if !self.used.has(flag) {
            return Ok(());
        }
        match self.find_state(flag, acting) {
            Some((State::Deny, holder)) => Err(holder.why(flag)),
            _ => Ok(()),
        }
    }

    /// Whether the subject is at least this in one of the regions here, that for the whole world
    /// left out.
    pub(super) fn belongs(&self, acting: &Acting<'_>, needs: Standing) -> bool {
        let mut ranks = self.ranks.as_slice().iter();
        ranks.any(|rank| acting.standing(self.set, rank.region) >= needs)
    }

    /// Whether a flag has a value anywhere.
    #[inline]
    pub(super) const fn uses(&self, flag: Flag) -> bool {
        self.used.has(flag)
    }

    /// Whether the subject may build here, by section 4.4 of the specification.
    #[inline]
    fn may_build(&self, acting: &Acting<'_>, note: &mut impl FnMut(Step)) -> Result<(), Why> {
        let (has_build, has_passthrough) = (self.used.has(BUILD), self.used.has(PASSTHROUGH));
        let build = |region| self.own_if(has_build, region, BUILD, acting);
        let passes = |region| {
            let own = self.own_if(has_passthrough, region, PASSTHROUGH, acting);
            own.is_some_and(|(state, _)| state == State::Allow)
        };
        let is_open = |region| build(region).is_none() && passes(region);
        for level in self.levels() {
            let mut member = None;
            let mut stranger = None;
            let mut allowed = None;
            for &Rank {
                region, is_covered, ..
            } in level
            {
                let own = build(region);
                if own.is_none() && passes(region) {
                    note(Step::Passthrough(region));
                    continue;
                }
                // A child that protects nothing leaves that to its parent.
                let stands_for =
                    |child: &Rank| self.descends(child.region, region) && !is_open(child.region);
                if is_covered && (!has_passthrough || level.iter().any(stands_for)) {
                    continue;
                }
                match own {
                    Some((State::Deny, holder)) => {
                        note(holder.step(BUILD, State::Deny));
                        return Err(holder.why(BUILD));
                    }
                    Some((State::Allow, holder)) => allowed = Some(holder),
                    None if stranger.is_some() => {}
                    None if acting.is_member(self.set, region) => member = Some(region),
                    None => stranger = Some(region),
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
            if let Some(region) = member {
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
    fn levels(&self) -> impl Iterator<Item = &[Rank]> {
        let ranks = self.ranks.as_slice();
        ranks.chunk_by(|one, other| one.priority == other.priority)
    }

    /// The value of a state flag and where it comes from, by section 4.6 of the specification.
    fn find_state(&self, flag: Flag, acting: &Acting<'_>) -> Option<(State, Holder)> {
        for level in self.levels() {
            let mut found = None;
            for rank in level.iter().filter(|rank| !rank.is_covered) {
                let Some(own) = self.own_state(rank.region, flag, acting) else {
                    continue;
                };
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
            for rank in level.iter().filter(|rank| !rank.is_covered) {
                if let Some((holder, _)) = self.own(rank.region, flag, acting) {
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

    /// Who has the value of a flag that a region gives the subject: itself or the first of its
    /// parents that has one for the subject. Whether the subject is in a parent's group is asked
    /// of the region itself: its own members belong to its parents.
    #[inline]
    fn own(&self, region: RegionNo, flag: Flag, acting: &Acting<'_>) -> Option<(Holder, &'a Node)> {
        let (from, node) = self.set.nodes(region).find(|(_, node)| {
            let flags = &node.region.flags;
            let is_meant = || flags.group(flag).holds(acting.standing(self.set, region));
            flags.has(flag) && (!flags.is_grouped(flag) || is_meant())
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

    /// Whether a region is the parent of another one, directly or through others.
    #[inline]
    fn descends(&self, child: RegionNo, parent: RegionNo) -> bool {
        let mut above = self.set.nodes(child).skip(1);
        above.any(|(number, _)| number == parent)
    }
}

/// Where the value of a flag comes from.
#[derive(Clone, Copy, Debug)]
struct Holder {
    /// The region that was asked.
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
