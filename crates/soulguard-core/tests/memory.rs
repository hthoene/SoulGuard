//! What regions cost in memory, and that a question takes none. Alone in its program, because
//! the allocator counts for all threads.

mod landscape;

use alloc_counter::measure;
use landscape::{KEY, places, world};
use soulguard_core::decide::{Nobody, Protection};
use soulguard_core::view::{View, World};
use soulkit::pos::BlockPos;
use soulkit_protect::{Action, Case, State, Subject, What, ask};

#[global_allocator]
static ALLOC: alloc_counter::Counting = alloc_counter::Counting;

const REGIONS: u32 = 50_000;

/// More than any world of this test takes.
const PLENTY: usize = 1 << 30;

/// Bytes that a world holds: taking a lot after giving it back raises the peak by so much less.
fn held(world: World) -> usize {
    let (_, usage) = measure(|| {
        drop(world);
        Vec::<u8>::with_capacity(PLENTY)
    });
    PLENTY - usage.peak_bytes
}

#[test]
fn regions_stay_small_and_questions_take_nothing() {
    let per_region = |own_texts| held(world(REGIONS, own_texts)) / REGIONS as usize;
    let (shared, own) = (per_region(false), per_region(true));
    println!("{shared} bytes per region, {own} with a text of its own");
    assert!(shared <= 400, "{shared} bytes per region");

    let mut view = View::default();
    view.insert(world(REGIONS, false));
    let state = State::new(view);
    let places = places(REGIONS, 1000, true);
    let ask = |from: BlockPos| {
        let view = state.read();
        let ground = Protection::new(view.world(KEY).unwrap(), &Nobody);
        let two = [from.offset([1, 0, 0]), from.offset([0, 9, 9])];
        for subject in [Subject::Player(1), Subject::Place(from), Subject::Unknown] {
            let mut case = Case::new(Action::PushBlock, What::Nothing).from(from);
            let all = ask::all(&ground, &mut case, &two, || subject);
            let each = ask::each(&ground, &mut case, &two, || subject, |_| {});
            assert!(all.is_ok() <= each.is_ok());
        }
    };
    // The first question of a thread prepares reading the state.
    ask(places[0]);
    let ((), usage) = measure(|| places.iter().copied().for_each(ask));
    assert_eq!(usage.allocations, 0);
}
