//! That the same deed is noted once and then counted.

use std::collections::HashMap;
use std::time::Duration;

use super::{On, Thing};

/// So many deeds are remembered. Beyond that each is noted.
const MOST: usize = 1024;
/// A client can report one click twice, on the block and with the item.
const SAME: Duration = Duration::from_millis(45);

/// Who did what with which thing.
type What = (u128, On, Thing);

/// What was noted last. Times count from any one moment.
#[derive(Debug, Default)]
pub struct Recent(HashMap<What, Noted>);

#[derive(Debug)]
struct Noted {
    at: Duration,
    /// When it happened last.
    last: Duration,
    /// How often it happened since.
    since: u32,
}

impl Recent {
    /// Whether this is to be noted now: `Some` with how often it has happened since the last note,
    /// or `None` if that was less than `after` ago.
    pub fn note(&mut self, what: What, now: Duration, after: Duration) -> Option<u32> {
        let after = after.max(SAME);
        if let Some(noted) = self.0.get_mut(&what) {
            if now.saturating_sub(noted.last) < SAME {
                return None;
            }
            noted.last = now;
            noted.since = noted.since.saturating_add(1);
            if now.saturating_sub(noted.at) < after {
                return None;
            }
            noted.at = now;
            return Some(std::mem::take(&mut noted.since));
        }
        if self.0.len() >= MOST {
            self.0
                .retain(|_, noted| now.saturating_sub(noted.at) < after);
        }
        if self.0.len() < MOST {
            self.0.insert(
                what,
                Noted {
                    at: now,
                    last: now,
                    since: 0,
                },
            );
        }
        Some(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deed_is_noted_once_and_then_counted() {
        const AFTER: Duration = Duration::from_secs(3);
        let second = Duration::from_secs;
        let mut recent = Recent::default();
        let tnt = (1, On::Place, Thing::Item(5));
        assert_eq!(recent.note(tnt, second(10), AFTER), Some(1));
        assert_eq!(recent.note(tnt, second(11), AFTER), None);
        assert_eq!(recent.note(tnt, second(12), AFTER), None);
        assert_eq!(recent.note((2, tnt.1, tnt.2), second(12), AFTER), Some(1));
        assert_eq!(recent.note(tnt, second(13), AFTER), Some(3));
        assert_eq!(recent.note(tnt, second(14), AFTER), None);
        assert_eq!(recent.note(tnt, second(14), Duration::ZERO), None);
        assert_eq!(recent.note(tnt, second(15), Duration::ZERO), Some(2));

        for player in 0..5000 {
            let what = (player, On::Break, Thing::Block(3));
            assert_eq!(recent.note(what, second(20), AFTER), Some(1));
        }
        assert!(recent.0.len() <= MOST);
        // The old ones make room.
        recent.note(tnt, second(30), AFTER);
        assert_eq!(recent.0.len(), 1);
    }
}
