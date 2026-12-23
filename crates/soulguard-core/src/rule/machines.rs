//! Pistons, hoppers, falling blocks, trees.

use super::{Question, Rule};
use crate::flag::{BLOCK_PLACE, CHEST_ACCESS, PISTONS, WIND_CHARGE_BURST};

const WORKS: Question = Question::flags(&[PISTONS]);

/// Asked at the old and the new place of each block.
pub(super) static PUSH_BLOCK: Rule = Rule::with_source(&[WORKS, Question::build(&[])], &[WORKS]);
pub(super) static MOVE_ITEM: Rule = Rule::new(&[Question::build(&[CHEST_ACCESS])]);
/// A falling block or a tree comes to a place.
pub(super) static COME: Rule = Rule::new(&[Question::build(&[BLOCK_PLACE])]);
pub(super) static BURST_WIND: Rule = Rule::new(&[Question::build(&[WIND_CHARGE_BURST])]);
