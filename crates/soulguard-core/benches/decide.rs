//! Speed of questions and changes in a world with 50,000 regions. The places are random, so most
//! of what a question reads is not in the processor's caches.

#[path = "../tests/landscape/mod.rs"]
mod landscape;

use std::hint::black_box;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use landscape::{KEY, places, world};
use soulguard_core::decide::{Acting, Nobody, Protection};
use soulguard_core::flag::{self, Flag, New, State as Says, Value};
use soulguard_core::region::{Region, RegionId, Shape};
use soulguard_core::rule::movement::{self, At, How};
use soulguard_core::set::{Act, Children, IfExists, RegionChange, RegionNo, RegionSet, Wanted};
use soulguard_core::view::{View, World};
use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::testing::Doors;
use soulkit_protect::{Action, Blast, BlockState, Case, Catalog, State, Subject, What, ask};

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
    let catalog = State::new(Catalog::new(&Doors(STATES)).0);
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
            let mut case = Case::new(Action::Explode(Blast::Other), What::Nothing).from(from);
            let blocks: [BlockPos; 1000] = std::array::from_fn(|i| {
                let i = i32::try_from(i).unwrap_or(0);
                from.offset([i % 10 - 5, i / 100 - 5, i / 10 % 10 - 5])
            });
            let mut stays = 0;
            let answer = ask::each(&ground, &mut case, &blocks, player, |_| stays += 1);
            (answer, stays)
        });
    });
    // The same with values of a hundred flags of other plugins in each region.
    let crowded = crowded(&view.world(KEY).expect("a world").regions);
    let crowded = World {
        regions: crowded,
        ..view.world(KEY).expect("a world").clone()
    };
    let ground = Protection::new(&crowded, &Nobody);
    group.bench_function("up_to_four_regions_with_foreign_flags", |b| {
        b.iter(|| {
            let mut case = Case::new(Action::Break, What::Nothing);
            ask::all(&ground, &mut case, &[next(&town, &mut at)], player)
        });
    });
    group.finish();
}

/// The same regions, each with values of a hundred flags of other plugins.
#[allow(clippy::expect_used, reason = "a benchmark may stop")]
fn crowded(regions: &RegionSet) -> RegionSet {
    let flags: Vec<Flag> = (0..100)
        .map(|number| {
            let new = New {
                name: &format!("bench-{number}"),
                kind: "state",
                plugin: "bench",
                ..New::default()
            };
            Flag::add(&new).expect("room for a hundred").0
        })
        .collect();
    let all = regions.stored().map(|(region, parent)| {
        let mut region = region.clone();
        for &flag in &flags {
            assert!(region.flags.set(flag, Value::State(Says::Deny)));
        }
        (region, parent.cloned())
    });
    RegionSet::build(all).0
}

/// S6: a player walks onto the next block, in a world that refuses steps and greets.
#[allow(clippy::expect_used, reason = "a benchmark may stop")]
fn steps(c: &mut Criterion) {
    let mut world = world(REGIONS, false);
    let first = world.regions.iter().next().expect("a region").0;
    let shut =
        |region: &mut Region| assert!(region.flags.set(flag::ENTRY, Value::State(Says::Deny)));
    world.regions.change(first, shut).expect("a region");
    let mut group = c.benchmark_group("step");
    for (name, inside) in [("no_region", false), ("up_to_four_regions", true)] {
        let places = places(REGIONS, PLACES, inside);
        let mut at = 0;
        group.bench_function(name, |b| {
            b.iter(|| {
                let from = next(&places, &mut at);
                let to = from.offset([1, 0, 0]);
                let at = |block| At {
                    world: &world,
                    block,
                };
                let acting = Acting::player(1, &Nobody);
                let may = movement::enter(Some(&at(from)), &at(to), How::Step, &acting);
                (may.is_ok(), world.regions.is_alike(from, to))
            });
        });
    }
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
    // The worst case: whoever removes a region has to look for its children among all.
    let towns: Vec<_> = (0..REGIONS / 100)
        .map(|town| {
            let id = RegionId::parse(&format!("town{town}_0")).expect("a name");
            let act = Act::Remove(Children::Release);
            RegionChange { id, act }
        })
        .collect();
    let plots: Vec<_> = (0..1000)
        .map(|number| {
            let from = from.offset([number % 32 * 300, 0, number / 32 * 300]);
            let shape = Some(Shape::Box(BlockBox::new(from, from.offset([9, 9, 9]))));
            let wanted = Box::new(Wanted {
                shape,
                ..Wanted::default()
            });
            let id = RegionId::parse(&format!("new{number}")).expect("a name");
            let act = Act::Make(IfExists::Refuse, wanted);
            RegionChange { id, act }
        })
        .collect();
    let view = state.get();
    let regions = &view.world(KEY).expect("a world").regions;
    for (name, changes) in [("make_1000", &plots), ("remove_500_with_children", &towns)] {
        group.bench_function(name, |b| {
            b.iter(|| regions.clone().apply(changes).expect("changes that fit"));
        });
    }
    group.sample_size(10);
    group.bench_function("build_50000", |b| {
        b.iter_batched(|| (), |()| world(REGIONS, false), BatchSize::LargeInput);
    });
    group.finish();
}

criterion_group!(benches, questions, steps, changes);
criterion_main!(benches);
