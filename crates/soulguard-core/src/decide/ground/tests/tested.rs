//! What `flags.test` answers other plugins.

use super::*;
use crate::outside::{Otherwise as Falls, Test};
use crate::rule::Lists;

/// What other plugins hear with `flags.test` is what the actions themselves come to.
#[test]
fn a_test_of_flags_is_decided_like_the_action() {
    let mut told = [0; 2];
    for seed in 0..300 {
        let world = flagged_world(seed);
        let ground = Protection::new(&world, &Nobody);
        for situation in [BLOCKS, USING, FIGHTING].concat() {
            let mut case = situation.case;
            case.from = None;
            let rule = rule::of(case.action, &world.settings);
            if rule.lists != Lists::Nothing || rule.is_free() {
                continue;
            }
            let tests = rule.questions.iter().map(|question| {
                let falls = match question.otherwise {
                    Otherwise::Build => Falls::Build,
                    Otherwise::Permitted => Falls::Allow,
                };
                Test::new(question.flags.to_vec(), Some(falls))
            });
            let tests: Vec<_> = tests.collect();
            let acting = Acting::new(case.subject, &world, &Nobody);
            for &block in situation.places {
                let here = Here::new(&world, block);
                let is_permitted = tests.iter().all(|test| test.is_permitted(&here, &acting));
                let expected = ground.explain(&case, block).1.is_ok();
                assert_eq!(is_permitted, expected, "seed {seed}, {}", situation.name);
                told[usize::from(expected)] += 1;
            }
        }
    }
    assert!(told.iter().all(|&count| count > 1000), "{told:?}");
}

#[test]
fn owners_and_members_are_tested_as_such() {
    let world = world(regions(&[&format!(
        "anna 0..15 *{ANNA} chest-access=allow:members interact=deny:nonowners"
    )]));
    let here = Here::new(&world, at(3));
    let test = |flags: &[Flag], standing| {
        let test = Test::new(flags.to_vec(), None);
        test.is_permitted(&here, &Acting::everywhere(standing))
    };
    let all = |flags: &[Flag]| {
        [Standing::Stranger, Standing::Member, Standing::Owner]
            .map(|standing| test(flags, standing))
    };
    assert_eq!(all(&[]), [false, true, true]);
    assert_eq!(all(&[flag::BUILD]), [false, true, true]);
    assert_eq!(all(&[flag::CHEST_ACCESS]), [false, true, true]);
    assert_eq!(all(&[flag::INTERACT]), [false, false, true]);
    // Allowed unless somebody forbids it, and the other way round.
    assert_eq!(all(&[flag::PISTONS]), [true; 3]);
}
