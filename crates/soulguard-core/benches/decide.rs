//! Speed of questions and changes in a world with 50,000 regions. The places are random, so most
//! of what a question reads is not in the processor's caches.

#[path = "../tests/landscape/mod.rs"]
mod landscape;

use std::hint::black_box;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use landscape::{KEY, places, world};
use soulguard_core::decide::{Nobody, Protection};
use soulguard_core::flag::{self, Value};
use soulguard_core::region::{Region, RegionId, Shape};
use soulguard_core::set::{Children, RegionNo};
use soulguard_core::view::{View, World};
use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::{Action, BlockState, Case, Catalog, State, Subject, What, ask};

const REGIONS: u32 = 50_000;
const PLACES: usize = 1 << 18;
/// About as many states of blocks as the game has.
const STATES: u32 = 30_000;

/// The next place on each call.
fn next(places: &[BlockPos], at: &mut usize) -> BlockPos {
    *at = (*at + 1) % PLACES;
    places[*at]
}

#[allow(clippy::expect_used, reason = "a benchmark may stop")]
fn questions(c: &mut Criterion) {
    let mut view = View::default();
    view.insert(world(REGIONS, false));
    let state = State::new(view);
    let (wild, town) = (
        places(REGIONS, PLACES, false),
        places(REGIONS, PLACES, true),
    );
    let mut at = 0;
    let mut group = c.benchmark_group("question");

    // S2 and S3: the search and the decision alone.
    let view = state.get();
    let ground = Protection::new(view.world(KEY).expect("a world"), &Nobody);
    let player = || Subject::Player(1);
    for (name, places) in [("no_region", &wild), ("up_to_four_regions", &town)] {
        group.bench_function(name, |b| {
            b.iter(|| {
                let mut case = Case::new(Action::Break, What::Nothing);
                ask::all(&ground, &mut case, &[next(places, &mut at)], player)
            });
        });
    }

    // S14: everything between an event and its answer. One block in eight has another half.
    let doors = |number: u32| match number % 8 {
        0 => "minecraft:oak_door[half=lower]",
        _ => "minecraft:stone",
    };
    let (catalog, _) = Catalog::new((0..STATES).map(doors), |_| {
        Some(vec!["minecraft:oak_door".to_owned()])
    });
    let catalog = State::new(catalog);
    let mut number = 0;
    group.bench_function("whole_check_player", |b| {
        b.iter(|| {
            number = (number + 7919) % STATES;
            let block = BlockState(number);
            let places = catalog.read().halves(block, next(&town, &mut at));
            let view = state.read();
            let ground = Protection::new(view.world(black_box(KEY))?, &Nobody);
            let mut case = Case::new(Action::Break, What::Block(block));
            Some(ask::all(&ground, &mut case, places.as_slice(), player))
        });
    });
    group.bench_function("whole_check_piston", |b| {
        b.iter(|| {
            let view = state.read();
            let ground = Protection::new(view.world(black_box(KEY))?, &Nobody);
            let from = next(&town, &mut at);
            let mut case = Case::new(Action::PushBlock, What::Nothing).from(from);
            let moved = [from.offset([1, 0, 0]), from.offset([2, 0, 0])];
            Some(ask::all(&ground, &mut case, &moved, || {
                Subject::Place(from)
            }))
        });
    });

    // S5: ten blocks along each edge.
    group.bench_function("explosion_1000_blocks", |b| {
        b.iter(|| {
            let from = next(&town, &mut at);
            let mut case = Case::new(Action::Explode, What::Nothing).from(from);
            let blocks: [BlockPos; 1000] = std::array::from_fn(|i| {
                let i = i32::try_from(i).unwrap_or(0);
                from.offset([i % 10 - 5, i / 100 - 5, i / 10 % 10 - 5])
            });
            let mut stays = 0;
            let answer = ask::each(&ground, &mut case, &blocks, player, |_| stays += 1);
            (answer, stays)
        });
    });
    group.finish();
}

/// S8: each time until the change counts.
#[allow(clippy::expect_used, reason = "a benchmark may stop")]
fn changes(c: &mut Criterion) {
    let mut view = View::default();
    view.insert(world(REGIONS, false));
    let state = State::new(view);
    let numbers: Vec<RegionNo> = {
        let view = state.get();
        let regions = &view.world(KEY).expect("a world").regions;
        regions.iter().map(|(number, _)| number).collect()
    };
    let edit = |change: &dyn Fn(&mut World)| {
        let done = state.change(&(), |view| {
            let mut next = view.clone();
            change(next.world_mut(KEY).ok_or(())?);
            Ok::<_, ()>((next, ()))
        });
        done.expect("the world is there");
    };
    let mut group = c.benchmark_group("change");
    let mut at = 0;
    group.bench_function("flag", |b| {
        b.iter(|| {
            at = (at + 7919) % numbers.len();
            let text = Value::Text(at.to_string().into());
            edit(&|world| {
                let set =
                    |region: &mut Region| assert!(region.flags.set(flag::FAREWELL, text.clone()));
                world.regions.change(numbers[at], set).expect("a region");
            });
        });
    });
    let id = RegionId::parse("new").expect("a name");
    let from = BlockPos::new(300, 0, 300);
    let area = Shape::Box(BlockBox::new(from, from.offset([90, 90, 90])));
    group.bench_function("insert_and_remove", |b| {
        b.iter(|| {
            edit(&|world| {
                let region = Region::new(id.clone(), area.clone());
                world.regions.insert(region).expect("a new name");
            });
            edit(&|world| {
                let number = world.regions.find(&id).expect("the region from before");
                world
                    .regions
                    .remove(number, Children::Refuse)
                    .expect("no children");
            });
        });
    });
    group.sample_size(10);
    group.bench_function("build_50000", |b| {
        b.iter_batched(|| (), |()| world(REGIONS, false), BatchSize::LargeInput);
    });
    group.finish();
}

criterion_group!(benches, questions, changes);
criterion_main!(benches);
