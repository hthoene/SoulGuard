//! More flags than there is room for. Alone in its program, because nobody can add one afterwards.

use soulguard_core::flag::{Flag, FlagSet, New, NotAdded};

#[test]
fn the_257th_flag_is_refused() {
    let add = |number: usize| {
        let new = New {
            name: &format!("flag-{number}"),
            kind: "state",
            plugin: "many",
            ..New::default()
        };
        Flag::add(&new)
    };
    let flags: Vec<_> = (Flag::COUNT..FlagSet::CAPACITY).map(add).collect();
    assert!(flags.iter().all(|added| matches!(added, Ok((_, true)))));
    assert_eq!(Flag::all().len(), 256);
    assert_eq!(add(FlagSet::CAPACITY), Err(NotAdded::Full));
    // Those that are there stay, and are still shared.
    assert_eq!(add(FlagSet::CAPACITY - 1).map(|added| added.1), Ok(false));
    let last = Flag::all().last().unwrap();
    assert_eq!((last.name(), last.number()), ("flag-255", 255));
    let all: FlagSet = Flag::all().collect();
    assert!(all.iter().eq(Flag::all()));
}
