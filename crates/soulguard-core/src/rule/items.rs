//! Taking up and dropping items.

use super::{Question, Rule};
use crate::flag::{ITEM_DROP, ITEM_PICKUP};

pub(super) static PICK_UP: Rule = Rule::new(&[Question::flags(&[ITEM_PICKUP])]);
pub(super) static DROP: Rule = Rule::new(&[Question::flags(&[ITEM_DROP])]);
