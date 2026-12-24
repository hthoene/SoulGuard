//! Beings and things: clicking, mounting, dressing and placing them.

use super::{Question, Rule};
use crate::flag::{DENY_MOBSPAWN, INTERACT, ITEM_FRAME_ROTATION, RIDE, VEHICLE_PLACE};

pub(super) static USE: Rule = Rule::new(&[Question::build(&[INTERACT])]);
pub(super) static MOUNT: Rule = Rule::new(&[Question::build(&[INTERACT, RIDE])]);
pub(super) static TURN_FRAME: Rule = Rule::new(&[Question::build(&[ITEM_FRAME_ROTATION])]);
pub(super) static PLACE_VEHICLE: Rule = Rule::new(&[Question::build(&[VEHICLE_PLACE])]);
/// Whatever the other flags say.
pub(super) static ONLY_BUILDERS: Rule = Rule::new(&[Question::build(&[])]);
/// An armour stand counts as a peaceful being.
pub(super) static PLACE_THING: Rule = Rule::new(&[Question::build(&[])]).but_not(&[DENY_MOBSPAWN]);
