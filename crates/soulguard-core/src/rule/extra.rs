//! Switches of their own for what no other flag asks: trading, ender chests, nether portals.

use super::{Question, Rule};
use crate::flag::{BLOCK_PLACE, ENDERCHEST_ACCESS, INTERACT, NETHER_PORTALS, VILLAGER_TRADE};

const TRADES: Question = Question::flags(&[VILLAGER_TRADE]);
const PORTALS: Question = Question::flags(&[NETHER_PORTALS]);

pub(super) static TRADE: Rule = Rule::new(&[TRADES]);
/// With the setting `strict.trading`.
pub(super) static TRADE_STRICTLY: Rule = Rule::new(&[TRADES, Question::build(&[INTERACT])]);
pub(super) static OPEN_ENDER_CHEST: Rule = Rule::new(&[Question::flags(&[ENDERCHEST_ACCESS])]);
/// Lighting a portal, making one by travelling, and going through one.
pub(super) static USE_PORTALS: Rule = Rule::new(&[PORTALS]);
/// Making one by travelling where that needs the right to build.
pub(super) static BUILD_PORTAL: Rule = Rule::new(&[PORTALS, Question::build(&[BLOCK_PLACE])]);
