//! Taking up, dropping and using items, and the menus of workstations. The lists of the extra flags
//! are in section 2.7 of `docs/extra-flags.md`.

use super::movement::At;
use super::{Question, Rule};
use crate::decide::{Acting, Identity};
use crate::flag::{Flag, ITEM_DROP, ITEM_PICKUP, Kind};
use crate::types::Types;

pub(super) static PICK_UP: Rule = Rule::new(&[Question::flags(&[ITEM_PICKUP])]);
pub(super) static DROP: Rule = Rule::new(&[Question::flags(&[ITEM_DROP])]);

/// Whether a list of what is forbidden names something here. `is_it` says whether the types of a
/// list mean it.
pub fn is_listed(
    at: &At<'_>,
    flag: Flag,
    acting: &Acting<'_>,
    identity: &dyn Identity,
    is_it: impl Fn(&Types) -> bool,
) -> bool {
    let Kind::List(of) = flag.kind() else {
        return false;
    };
    at.uses(flag)
        && at.here().is_listed(flag, acting, |list| {
            let types = list.types(|names| identity.find_types(of, names));
            types.is_some_and(&is_it)
        })
}
