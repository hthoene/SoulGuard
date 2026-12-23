//! Pistons.

use super::{Question, Rule};
use crate::flag::PISTONS;

const WORKS: Question = Question::flags(&[PISTONS]);

/// Asked at the old and the new place of each block.
pub(super) static PUSH_BLOCK: Rule = Rule::with_source(&[WORKS, Question::build(&[])], &[WORKS]);
