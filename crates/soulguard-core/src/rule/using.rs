//! Using blocks, by hand and by stepping on them.

use super::{Question, Rule};
use crate::flag::{
    BLOCK_BREAK, BLOCK_PLACE, BLOCK_TRAMPLING, CHEST_ACCESS, INTERACT, RESPAWN_ANCHORS, SLEEP, USE,
    USE_ANVIL, USE_DRIPLEAF,
};

const PLACE: Question = Question::build(&[BLOCK_PLACE]);
const BREAK: Question = Question::build(&[BLOCK_BREAK]);
const INTERACTS: Question = Question::build(&[INTERACT]);

pub(super) static OPERATE: Rule = Rule::new(&[Question::build(&[INTERACT, USE])]);
/// Nobody can forbid it.
pub(super) static USE_WORKSTATION: Rule = Rule::new(&[]);
pub(super) static OPEN_CONTAINER: Rule = Rule::new(&[Question::build(&[CHEST_ACCESS])]);
pub(super) static USE_ANVIL_BLOCK: Rule = Rule::new(&[Question::build(&[USE_ANVIL])]);
/// Only whoever may build, whatever the other flags say.
pub(super) static ADJUST: Rule = Rule::new(&[Question::build(&[])]);
pub(super) static TURN_STATUE: Rule = Rule::new(&[INTERACTS, PLACE, BREAK]);
pub(super) static SLEEP_IN_BED: Rule = Rule::new(&[Question::build(&[INTERACT, SLEEP])]);
pub(super) static USE_ANCHOR: Rule = Rule::new(&[Question::build(&[INTERACT, RESPAWN_ANCHORS])]);
pub(super) static USE_BLOCK: Rule = Rule::new(&[INTERACTS]);
pub(super) static TILT_DRIPLEAF: Rule = Rule::new(&[Question::build(&[USE_DRIPLEAF])]);
pub(super) static LIGHT_ORE: Rule = Rule::new(&[PLACE, BREAK]);
pub(super) static TRAMPLE: Rule = Rule::new(&[Question::build(&[BLOCK_TRAMPLING])]);
