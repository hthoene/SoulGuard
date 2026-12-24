//! Using blocks, by hand, with an item and by stepping on them.

use super::{Question, Rule};
use crate::flag::{
    ALLOW_BLOCK_PLACE, BLOCK_BREAK, BLOCK_PLACE, BLOCK_TRAMPLING, CHEST_ACCESS, DENY_BLOCK_PLACE,
    INTERACT, LIGHTER, RESPAWN_ANCHORS, SLEEP, TNT, USE, USE_ANVIL, USE_DRIPLEAF,
};

/// Only whoever may build, whatever the other flags say.
const BUILDS: Question = Question::build(&[]);
const PLACE: Question = Question::build(&[BLOCK_PLACE]);
const BREAK: Question = Question::build(&[BLOCK_BREAK]);
const INTERACTS: Question = Question::build(&[INTERACT]);
const OPERATES: Question = Question::build(&[INTERACT, USE]);
const LIGHTS: Question = Question::build(&[BLOCK_PLACE, LIGHTER]);

pub(super) static OPERATE: Rule = Rule::new(&[OPERATES]);
pub(super) static PUT_BOOK: Rule = Rule::new(&[OPERATES, PLACE]);
pub(super) static OPEN_CONTAINER: Rule = Rule::new(&[Question::build(&[CHEST_ACCESS])]);
pub(super) static USE_ANVIL_BLOCK: Rule = Rule::new(&[Question::build(&[USE_ANVIL])]);
pub(super) static ADJUST: Rule = Rule::new(&[BUILDS]);
pub(super) static DYE_SIGN: Rule = Rule::new(&[BUILDS, PLACE]);
pub(super) static LIGHT_CANDLE: Rule = Rule::new(&[BUILDS, LIGHTS]);
/// A fire is a block that is placed.
pub(super) static LIGHT: Rule =
    Rule::new(&[LIGHTS]).unless_listed(ALLOW_BLOCK_PLACE, DENY_BLOCK_PLACE);
pub(super) static LIGHT_TNT: Rule = Rule::new(&[Question::build(&[INTERACT, TNT])]);
/// Something comes to a block that stays.
pub(super) static ADD: Rule = Rule::new(&[INTERACTS, PLACE]);
pub(super) static EMPTY_CAULDRON: Rule = Rule::new(&[INTERACTS, BREAK]);
pub(super) static REWORK: Rule = Rule::new(&[INTERACTS, PLACE, BREAK]);
/// One block becomes another one without `interact` having a say.
pub(super) static REPLACE: Rule = Rule::new(&[PLACE, BREAK]);
pub(super) static SLEEP_IN_BED: Rule = Rule::new(&[Question::build(&[INTERACT, SLEEP])]);
pub(super) static USE_ANCHOR: Rule = Rule::new(&[Question::build(&[INTERACT, RESPAWN_ANCHORS])]);
pub(super) static USE_BLOCK: Rule = Rule::new(&[INTERACTS]);
pub(super) static TILT_DRIPLEAF: Rule = Rule::new(&[Question::build(&[USE_DRIPLEAF])]);
pub(super) static TRAMPLE: Rule = Rule::new(&[Question::build(&[BLOCK_TRAMPLING])]);
