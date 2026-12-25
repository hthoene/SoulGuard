//! Answers the questions of the shared protection.

use std::fmt;

use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::{Action, Case, Few, Ground, Spot, What};

use super::here::{Ranked, silent};
use super::{Acting, Here, Identity, Step, Why};
use crate::flag::{self, Flag, Kind, List, State, Value};
use crate::rule::{self, Forbidden, Lists, Question, Rule};
use crate::set::Entry;
use crate::settings::{Order, Soaked};
use crate::types::Types;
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

    pub(super) const fn identity(&self) -> &'a dyn Identity {
        self.identity
    }

    /// Whether the player has the right to build at a place, whatever the flags about single
    /// actions say.
    pub fn may_build(&self, player: u128, place: BlockPos) -> bool {
        let acting = Acting::player(player, self.identity);
        self.world.is_open && Here::new(self.world, place).may_build(&acting)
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
            self.decide(rule, here.ranked(), (&acting, case), &mut note)
        });
        (steps, answer)
    }

    /// The answer where these regions have a say.
    #[inline]
    fn decide(
        &self,
        rule: &Rule,
        here: &Ranked<'_>,
        (acting, case): (&Acting<'_>, &Case),
        note: &mut impl FnMut(Step),
    ) -> Result<(), Why> {
        match rule.lists {
            Lists::Nothing => here.decide(rule.questions, acting, note),
            Lists::Candles(questions) => {
                let is_candle = matches!(case.what, What::Block(_));
                let questions = if is_candle { questions } else { rule.questions };
                here.decide(questions, acting, note)
            }
            Lists::Beings(lists) => {
                here.decide(rule.questions, acting, note)?;
                self.no_being(lists, here, case.what, note)
            }
            Lists::Blocks { allow, deny } => {
                let is_used = here.uses(allow) || here.uses(deny);
                let by_list = is_used
                    .then(|| self.by_list((allow, deny), here, (acting, case), note))
                    .flatten();
                by_list.unwrap_or_else(|| here.decide(rule.questions, acting, note))
            }
        }
    }

    /// Whether one of these lists refuses the being this is about.
    #[inline]
    fn no_being(
        &self,
        lists: &[Flag],
        here: &Ranked<'_>,
        what: What,
        note: &mut impl FnMut(Step),
    ) -> Result<(), Why> {
        let What::Being(being) = what else {
            return Ok(());
        };
        for &flag in lists.iter().filter(|flag| here.uses(**flag)) {
            let is_it = |_, list: &List| {
                let types = self.types(flag, list);
                types.is_some_and(|types| types.has_being(being.number))
            };
            let listed = here.listed((flag, State::Deny), &Acting::nature(), is_it, note);
            match listed {
                Some(answer) => answer?,
                None => note(Step::Unset(flag)),
            }
        }
        Ok(())
    }

    /// What the lists about blocks say of the one a player places or breaks; `None` if none of them
    /// names it.
    fn by_list(
        &self,
        (allow, deny): (Flag, Flag),
        here: &Ranked<'_>,
        (acting, case): (&Acting<'_>, &Case),
        note: &mut impl FnMut(Step),
    ) -> Option<Result<(), Why>> {
        if !acting.is_player() {
            return None;
        }
        let settings = &self.world.settings.extra_flags;
        let needs_membership = if allow == flag::ALLOW_BLOCK_PLACE {
            settings.allow_block_place_needs_membership
        } else {
            settings.allow_block_break_needs_membership
        };
        let mut lists = [(allow, State::Allow), (deny, State::Deny)];
        if settings.check_order == Order::DenyFirst {
            lists.reverse();
        }
        let mut lists = lists.into_iter().filter(|(flag, _)| here.uses(*flag));
        lists.find_map(|(flag, state)| {
            let set = &self.world.regions;
            let is_it = |region, list: &List| {
                let types = self.types(flag, list);
                types.is_some_and(|types| names(types, case, settings.waterlogged_check))
                    && (state == State::Deny || !needs_membership || acting.is_member(set, region))
            };
            here.listed((flag, state), acting, is_it, note)
        })
    }

    /// The types a list of this flag names.
    fn types<'l>(&self, flag: Flag, list: &'l List) -> Option<&'l Types> {
        list.types(|names| match flag.kind() {
            Kind::List(of) => self.identity.find_types(of, names),
            _ => None,
        })
    }

    /// What an admin has written for refusals like this one, from the first of these places that
    /// refuses. `None`: nothing, also in a closed world.
    pub fn deny_message(&self, case: &Case, places: &[BlockPos]) -> Option<&'a str> {
        if !self.world.is_open || !self.world.used().has(flag::DENY_MESSAGE) {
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
        let is_asked = rule.asks_build || self.world.used().meets(&rule.flags);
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
    pub(super) fn at<R>(&self, at: BlockPos, then: impl FnOnce(&[Entry]) -> R) -> R {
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
    pub(super) fn ranked(&self, here: &[Entry]) -> Ranked<'_> {
        Ranked::new(self.protection.world, here)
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
        about: (&Acting<'_>, &Case),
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
            let (protection, here) = (&self.protection, self.ranked(here));
            protection.decide(self.rule, &here, about, &mut note)
        });
        (has_say || answer.is_err()).then_some(answer)
    }

    /// The answer for each place, one after the other, until `each` returns an error. Places in
    /// the same regions have the same answer, so it is looked for only once.
    #[inline]
    fn answers(
        &self,
        about: (&Acting<'_>, &Case),
        places: &[BlockPos],
        mut each: impl FnMut(usize, Result<(), Why>) -> Result<(), Why>,
    ) -> Result<(), Why> {
        let decide = |at| {
            self.at(at, |here| {
                let (protection, here) = (&self.protection, self.ranked(here));
                protection.decide(self.rule, &here, about, &mut silent)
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
        self.answers((&acting, case), places, |_, answer| answer)
    }

    /// Where a region says nothing and holds nobody up, such as one with `passthrough`, others may
    /// answer.
    fn answer(&self, case: &Case, place: BlockPos) -> Option<Result<(), Why>> {
        let acting = match self.begin(case) {
            Ok(acting) => acting,
            Err(why) => return Some(Err(why)),
        };
        self.judge((&acting, case), place)
    }

    #[inline]
    fn sift(
        &self,
        case: &Case,
        places: &[BlockPos],
        mut stay: impl FnMut(usize),
    ) -> Result<(), Why> {
        let acting = match self.begin(case) {
            Ok(acting) if self.forbidden != Forbidden::Blocks => acting,
            // A flag where an explosion begins keeps the blocks, and the rest of it happens.
            Err(why)
                if self.rule.stops
                    || !matches!(case.action, Action::Explode(_))
                    || matches!(why, Why::Setting | Why::Closed) =>
            {
                return Err(why);
            }
            _ => {
                (0..places.len()).for_each(stay);
                return Ok(());
            }
        };
        let is_strict = |why| {
            let of = |question: &Question| matches!(why, Why::Flag { flag, .. } if question.flags.contains(&flag));
            self.rule.is_strict && self.rule.source.iter().any(of)
        };
        let all = self.answers((&acting, case), places, |index, answer| {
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

/// Whether a list names the block a case is about.
fn names(types: &Types, case: &Case, check: Soaked) -> bool {
    let (host, is_soaked) = match (case.what, case.into) {
        (What::Block(_), Some(host)) => (host, true),
        (What::Block(block), None) => (block, types.is_soaked(block)),
        // Where it is no block that is lit, a fire is.
        (What::Nothing, _) => return case.action == Action::Light && types.has_fire(),
        (What::Being(_), _) => return false,
    };
    match check {
        _ if !is_soaked => types.has_block(host),
        Soaked::Host => types.has_block(host),
        Soaked::Liquid => types.has_water(),
        Soaked::Both => types.has_block(host) || types.has_water(),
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
