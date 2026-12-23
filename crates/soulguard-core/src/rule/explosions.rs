//! Explosions.

use super::{Question, Rule};
use crate::flag::{BLOCK_BREAK, OTHER_EXPLOSION};

const EXPLODES: Question = Question::flags(&[OTHER_EXPLOSION]);

/// Where the flag of the explosion refuses at its centre, there is none at all. Elsewhere it
/// keeps the block.
pub(super) static EXPLODE: Rule =
    Rule::with_source(&[EXPLODES, Question::build(&[BLOCK_BREAK])], &[EXPLODES]);
