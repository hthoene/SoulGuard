//! Blocks that somebody or something breaks and places.

use super::{Question, Rule};
use crate::flag::{
    ALLOW_BLOCK_BREAK, ALLOW_BLOCK_PLACE, BLOCK_BREAK, BLOCK_PLACE, DENY_BLOCK_BREAK,
    DENY_BLOCK_PLACE,
};

pub(super) static BREAK: Rule = GO.unless_listed(ALLOW_BLOCK_BREAK, DENY_BLOCK_BREAK);
pub(super) static PLACE: Rule = COME.unless_listed(ALLOW_BLOCK_PLACE, DENY_BLOCK_PLACE);
/// What goes and comes in another way than by the hand of a player.
pub(super) const GO: Rule = Rule::new(&[Question::build(&[BLOCK_BREAK])]);
pub(super) const COME: Rule = Rule::new(&[Question::build(&[BLOCK_PLACE])]);
