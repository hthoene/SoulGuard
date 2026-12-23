//! `/stack`: puts equal items in the inventory together.

use soulkit::command::Outcome;

use crate::{Command, Effect};

pub const COMMAND: Command = Command::new(&["stack", ";"], "soulguard.stack", |_, call| {
    Ok(Outcome::Own(Effect::Stack(call.player()?)))
})
.player()
.text("player.stack");

/// What lies in a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pile {
    /// Which item with which data: equal ones have the same number.
    pub kind: usize,
    /// How many.
    pub count: u32,
    /// How many of them fit into a slot.
    pub most: u32,
}

/// Puts equal items together, as far to the front as there are some already. What has become
/// empty has the count 0. Answers whether anything has moved.
pub fn join(slots: &mut [Option<Pile>]) -> bool {
    let mut has_moved = false;
    for index in 0..slots.len() {
        let (front, back) = slots.split_at_mut(index + 1);
        let Some(Some(into)) = front.last_mut() else {
            continue;
        };
        for from in back.iter_mut().flatten() {
            if into.count == 0 || from.kind != into.kind {
                continue;
            }
            let moved = from.count.min(into.most.saturating_sub(into.count));
            into.count += moved;
            from.count -= moved;
            has_moved |= moved > 0;
        }
    }
    has_moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Town, effect, lines};

    /// `a5` is five of the item a, of which 64 fit into a slot, or 16 of e; `-` is empty.
    fn joined(slots: &str) -> (String, bool) {
        let pile = |text: &str| {
            let kind = text.as_bytes()[0];
            let most = if kind == b'e' { 16 } else { 64 };
            (kind != b'-').then(|| Pile {
                kind: kind.into(),
                count: text[1..].parse().unwrap(),
                most,
            })
        };
        let mut slots: Vec<_> = slots.split(' ').map(pile).collect();
        let has_moved = join(&mut slots);
        let shown = slots.iter().map(|slot| match slot {
            Some(pile) => format!("{}{}", char::from(u8::try_from(pile.kind).unwrap()), pile.count),
            None => "-".to_owned(),
        });
        (shown.collect::<Vec<_>>().join(" "), has_moved)
    }

    #[test]
    fn equal_items_come_together_and_none_is_lost() {
        for (before, after) in [
            ("a5 b3 a7", "a12 b3 a0"),
            ("a60 - a10 a64 a1", "a64 - a64 a7 a0"),
            ("e15 e15 e3", "e16 e16 e1"),
            // More than fit, as commands can give: they stay together.
            ("a99 a5", "a99 a5"),
            ("a64 b1 -", "a64 b1 -"),
        ] {
            assert_eq!(joined(before), (after.to_owned(), before != after), "{before}");
        }
    }

    #[test]
    fn it_is_for_players_only() {
        let town = Town::new();
        assert_eq!(effect("/;", &town.anna()), Some(Effect::Stack(1)));
        assert_eq!(effect("/stack", &town.console()), None);
        assert_eq!(lines("/stack", &town.anna_with(&[])), ["Unknown command."]);
    }
}
