//! What regions want to know about each action: which flags it asks.
//!
//! One file per topic. A new [`Action`] gets its line in [`of`], which has no arm for the rest on
//! purpose.
//!
//! An action asks one or several [`Question`]s, and each has to be permitted. In section 5 of the
//! specification a comma separates the flags of one question and a plus the questions.

mod blocks;
mod explosions;
mod machines;

use soulkit_protect::Action;

use crate::flag::{BUILD, Flag, FlagSet, PASSTHROUGH};

/// What an action asks.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// Asked at each place. None at all: always permitted.
    pub questions: &'static [Question],
    /// Asked once where the action comes from; a refusal there refuses all of it.
    pub source: &'static [Question],
    /// Everything that can matter for one of the questions.
    pub(crate) flags: FlagSet,
    /// Whether membership matters.
    pub(crate) asks_build: bool,
}

/// One deny among its flags refuses. Otherwise one allow permits.
#[derive(Clone, Copy, Debug)]
pub struct Question {
    /// Its flags.
    pub flags: &'static [Flag],
    /// What decides if none of them does.
    pub otherwise: Otherwise,
}

/// What decides where no flag of a question does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Otherwise {
    /// Whether the subject may build there.
    Build,
    /// Nothing: it is permitted.
    Permitted,
}

/// The rule of an action.
#[inline]
pub fn of(action: Action) -> &'static Rule {
    match action {
        Action::Break => &blocks::BREAK,
        Action::Place => &blocks::PLACE,
        Action::PushBlock => &machines::PUSH_BLOCK,
        Action::Explode => &explosions::EXPLODE,
    }
}

impl Question {
    /// These flags, then membership.
    pub const fn build(flags: &'static [Flag]) -> Self {
        Self {
            flags,
            otherwise: Otherwise::Build,
        }
    }

    /// Only these flags.
    pub const fn flags(flags: &'static [Flag]) -> Self {
        Self {
            flags,
            otherwise: Otherwise::Permitted,
        }
    }
}

impl Rule {
    /// The rule with these questions at each place.
    pub const fn new(questions: &'static [Question]) -> Self {
        Self::with_source(questions, &[])
    }

    /// The same with questions about where it comes from.
    pub const fn with_source(questions: &'static [Question], source: &'static [Question]) -> Self {
        let mut flags = FlagSet::EMPTY;
        let mut asks_build = false;
        let all = [questions, source];
        let mut list = 0;
        while list < all.len() {
            let mut i = 0;
            while i < all[list].len() {
                let question = &all[list][i];
                flags = flags.union(&FlagSet::of(question.flags));
                asks_build |= matches!(question.otherwise, Otherwise::Build);
                i += 1;
            }
            list += 1;
        }
        if asks_build {
            flags = flags.with(BUILD).with(PASSTHROUGH);
        }
        Self {
            questions,
            source,
            flags,
            asks_build,
        }
    }
}
