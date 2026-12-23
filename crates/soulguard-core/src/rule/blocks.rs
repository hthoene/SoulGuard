//! Blocks that somebody or something breaks and places.

use super::{Question, Rule};
use crate::flag::{BLOCK_BREAK, BLOCK_PLACE};

pub(super) static BREAK: Rule = Rule::new(&[Question::build(&[BLOCK_BREAK])]);
pub(super) static PLACE: Rule = Rule::new(&[Question::build(&[BLOCK_PLACE])]);
