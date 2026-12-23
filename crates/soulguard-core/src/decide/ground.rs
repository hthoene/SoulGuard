//! Answers the questions of the shared protection.

use std::fmt;

use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::{Action, Case, Few, Ground, Spot, What};

use super::here::{Ranked, silent};
use super::{Acting, Here, Identity, Step, Why};
use crate::flag::{self, Value};
use crate::rule::{self, Forbidden, Question, Rule};
use crate::set::Entry;
use crate::view::World;

/// The regions of a world as the ones who answer.
#[derive(Clone, Copy)]
pub struct Protection<'a> {
    world: &'a World,
    identity: &'a dyn Identity,
}

/// The regions around some places, for one action.
pub struct Near<'a> {
    pub(super) protection: Protection<'a>,
    rule: &'static Rule,
    forbidden: Forbidden<'a>,
    within: BlockBox,
    pub(super) entries: Few<Entry, 16>,
}

impl<'a> Protection<'a> {
    /// The regions of this world. `identity` knows the names and groups of players.
    #[inline]
    pub const fn new(world: &'a World, identity: &'a dyn Identity) -> Self {
        Self { world, identity }
    }

    pub(super) const fn world(&self) -> &'a World {
        self.world
    }

    /// Whether the player has the right to build at a place, whatever the flags about single
    /// actions say.
    pub fn may_build(&self, player: u128, place: BlockPos) -> bool {
        const BUILDS: &[Question] = &[Question::build(&[])];
        let acting = Acting::player(player, self.identity);
        self.world.is_open && {
            let here = Here::new(self.world, place);
            here.ranked().decide(BUILDS, &acting, &mut silent).is_ok()
        }
    }

    /// Every step on the way to the answer for one place, and the answer. Where the action comes
    /// from is asked first, if the case says so.
    pub fn explain(&self, case: &Case, place: BlockPos) -> (Vec<Step>, Result<(), Why>) {
        let mut steps = Vec::new();
        let rule = rule::of(case.action, &self.world.settings);
        if rule::forbidden(case.action, self.world).has(case.what, self.identity) {
            steps.push(Step::Setting);
            return (steps, Err(Why::Setting));
        }
        if rule.is_free() {
            return (steps, Ok(()));
        }
        if !self.world.is_open {
            return (steps, Err(Why::Closed));
        }
        let acting = Acting::new(case.subject, self.world, self.identity);
        let mut note = |step| steps.push(step);
        let source = case.from.map_or(Ok(()), |from| {
            Here::new(self.world, from)
                .ranked()
                .decide(rule.source, &acting, &mut note)
        });
        let answer = source.and_then(|()| {
            let here = Here::new(self.world, place);
            let ranked = here.ranked();
            ranked.decide(rule.questions, &acting, &mut note)?;
            self.is_named(rule, ranked, case.what, &mut note)
        });
        (steps, answer)
    }

    /// Whether a list of beings refuses what this is about.
    #[inline]
    fn is_named(
        &self,
        rule: &Rule,
        here: &Ranked<'_>,
        what: What,
        note: &mut impl FnMut(Step),
    ) -> Result<(), Why> {
        let (Some(list), What::Being(being)) = (rule.list, what) else {
            return Ok(());
        };
        let is_it = |name: &str| self.identity.is_type(being.number, name);
        here.is_listed(list, &Acting::nature(), is_it, note)
    }

    /// What an admin has written for refusals like this one, from the first of these places that
    /// refuses. `None`: nothing, also in a closed world.
    pub fn deny_message(&self, case: &Case, places: &[BlockPos]) -> Option<&'a str> {
        if !self.world.is_open || !self.world.regions.used().has(flag::DENY_MESSAGE) {
            return None;
        }
        let refuses = |place: &BlockPos| self.explain(case, *place).1.is_err();
        let place = places.iter().copied().find(refuses)?;
        let acting = Acting::new(case.subject, self.world, self.identity);
        match Here::new(self.world, place).value(flag::DENY_MESSAGE, &acting) {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// Whether the region for the whole world has a say in this action.
    #[inline]
    fn is_global_asked(&self, rule: &Rule) -> bool {
        let set = &self.world.regions;
        set.global()
            .and_then(|region| set.get(region))
            .is_some_and(|global| {
                global.flags.has_any(&rule.flags)
                    || rule.asks_build && !(global.owners.is_empty() && global.members.is_empty())
            })
    }
}

impl Ground for Protection<'_> {
    type Why = Why;
    type Spot<'a>
        = Near<'a>
    where
        Self: 'a;

    #[inline]
    fn spot(&self, action: Action, within: BlockBox) -> Option<Near<'_>> {
        let rule = rule::of(action, &self.world.settings);
        let forbidden = rule::forbidden(action, self.world);
        let set = &self.world.regions;
        let is_asked = rule.asks_build || set.used().meets(&rule.flags);
        let is_asked = !rule.is_free() && (is_asked || !self.world.is_open);
        let mut entries = Few::new();
        if !is_asked {
            if forbidden == Forbidden::Nothing {
                return None;
            }
        } else if within.min() == within.max() {
            set.at(within.min(), |entry| entries.push(entry));
        } else {
            set.near(&within, |entry| entries.push(entry));
        }
        let is_open = self.world.is_open && forbidden == Forbidden::Nothing;
        if entries.is_empty() && is_open && !self.is_global_asked(rule) {
            return None;
        }
        Some(Near {
            protection: *self,
            rule,
            forbidden,
            within,
            entries,
        })
    }
}

impl Near<'_> {
    /// Hands over the regions at a place, which lies in the box they were looked for in.
    #[inline]
    fn at<R>(&self, at: BlockPos, then: impl FnOnce(&[Entry]) -> R) -> R {
        let set = &self.protection.world.regions;
        let entries = self.entries.as_slice();
        let is_here = |entry: &Entry| entry.contains(at) && set.is_in(entry, at);
        if entries.iter().all(is_here) {
            return then(entries);
        }
        let mut here = Few::<Entry, 16>::new();
        for entry in entries.iter().filter(|entry| is_here(entry)) {
            here.push(*entry);
        }
        then(here.as_slice())
    }

    #[inline]
    fn ranked(&self, here: &[Entry]) -> Ranked<'_> {
        Ranked::new(&self.protection.world.regions, here)
    }

    /// Which of the regions a place belongs to, as bits; for at most 64 of them.
    #[inline]
    fn bits(&self, at: BlockPos) -> u64 {
        let set = &self.protection.world.regions;
        let entries = self.entries.as_slice().iter().enumerate();
        entries.fold(0, |bits, (index, entry)| {
            bits | u64::from(entry.contains(at) && set.is_in(entry, at)) << index
        })
    }

    #[inline]
    fn acting(&self, case: &Case, known: Option<(&[Entry], BlockPos)>) -> Acting<'_> {
        let Protection { world, identity } = self.protection;
        Acting::prepare(case.subject, world, identity, known)
    }

    /// Prepares the subject and asks where the action comes from.
    #[inline]
    pub(super) fn begin(&self, case: &Case) -> Result<Acting<'_>, Why> {
        if self.forbidden.has(case.what, self.protection.identity) {
            return Err(Why::Setting);
        }
        if !self.protection.world.is_open && !self.rule.is_free() {
            return Err(Why::Closed);
        }
        let Some(from) = case.from.filter(|&from| self.within.contains(from)) else {
            return Ok(self.acting(case, None));
        };
        self.at(from, |here| {
            let acting = self.acting(case, Some((here, from)));
            if !self.rule.source.is_empty() {
                self.ranked(here)
                    .decide(self.rule.source, &acting, &mut silent)?;
            }
            Ok(acting)
        })
    }

    /// The answer for one place; `None` if no region there has a say.
    pub(super) fn judge(
        &self,
        (acting, what): (&Acting<'_>, What),
        place: BlockPos,
    ) -> Option<Result<(), Why>> {
        let mut has_say = false;
        let mut note = |step| {
            has_say |= !matches!(
                step,
                Step::Unset(_) | Step::Passthrough(_) | Step::Unprotected
            );
        };
        let answer = self.at(place, |here| {
            let here = self.ranked(here);
            here.decide(self.rule.questions, acting, &mut note)?;
            let Self {
                protection, rule, ..
            } = self;
            protection.is_named(rule, &here, what, &mut note)
        });
        (has_say || answer.is_err()).then_some(answer)
    }

    /// The answer for each place, one after the other, until `each` returns an error. Places in
    /// the same regions have the same answer, so it is looked for only once.
    #[inline]
    fn answers(
        &self,
        (acting, what): (&Acting<'_>, What),
        places: &[BlockPos],
        mut each: impl FnMut(usize, Result<(), Why>) -> Result<(), Why>,
    ) -> Result<(), Why> {
        let decide = |at| {
            self.at(at, |here| {
                let here = self.ranked(here);
                here.decide(self.rule.questions, acting, &mut silent)?;
                let Self {
                    protection, rule, ..
                } = self;
                protection.is_named(rule, &here, what, &mut silent)
            })
        };
        if let [only] = places {
            return each(0, decide(*only));
        }
        let has_bits = self.entries.as_slice().len() <= 64;
        let mut known = Few::<Option<(u64, Result<(), Why>)>, 16>::new();
        for (index, &at) in places.iter().enumerate() {
            let answer = if has_bits {
                let bits = self.bits(at);
                let mut before = known.as_slice().iter().flatten();
                if let Some(same) = before.find(|known| known.0 == bits) {
                    same.1
                } else {
                    let answer = decide(at);
                    // More than fit into the list are rare and cost only time.
                    if known.as_slice().len() < 16 {
                        known.push(Some((bits, answer)));
                    }
                    answer
                }
            } else {
                decide(at)
            };
            each(index, answer)?;
        }
        Ok(())
    }
}

impl Spot for Near<'_> {
    type Why = Why;

    #[inline]
    fn may(&self, case: &Case, places: &[BlockPos]) -> Result<(), Why> {
        let acting = self.begin(case)?;
        self.answers((&acting, case.what), places, |_, answer| answer)
    }

    /// Where a region says nothing and holds nobody up, such as one with `passthrough`, others may
    /// answer.
    fn answer(&self, case: &Case, place: BlockPos) -> Option<Result<(), Why>> {
        let acting = match self.begin(case) {
            Ok(acting) => acting,
            Err(why) => return Some(Err(why)),
        };
        self.judge((&acting, case.what), place)
    }

    #[inline]
    fn sift(
        &self,
        case: &Case,
        places: &[BlockPos],
        mut stay: impl FnMut(usize),
    ) -> Result<(), Why> {
        let acting = self.begin(case)?;
        if self.forbidden == Forbidden::Blocks {
            (0..places.len()).for_each(stay);
            return Ok(());
        }
        let is_strict = |why| {
            let of = |question: &Question| matches!(why, Why::Flag { flag, .. } if question.flags.contains(&flag));
            self.rule.is_strict && self.rule.source.iter().any(of)
        };
        let all = self.answers((&acting, case.what), places, |index, answer| {
            match answer {
                Err(why) if is_strict(why) => return Err(why),
                Err(_) => stay(index),
                Ok(()) => {}
            }
            Ok(())
        });
        if all.is_err() {
            // One place keeps all of them.
            (0..places.len()).for_each(stay);
        }
        Ok(())
    }
}

impl fmt::Debug for Protection<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Protection").field(&self.world.name).finish()
    }
}

impl fmt::Debug for Near<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let entries = self.entries.as_slice();
        f.debug_struct("Near")
            .field("within", &self.within)
            .field("entries", &entries)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
