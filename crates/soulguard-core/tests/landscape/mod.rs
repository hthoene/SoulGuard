//! A world with many regions, for benchmarks and tests of memory: towns with plots in them, some
//! with a market above everything, and as much wilderness between them.

use soulguard_core::flag::{self, State, Value};
use soulguard_core::region::{Person, Region, RegionId, Shape};
use soulguard_core::set::RegionSet;
use soulguard_core::view::{World, WorldKey};
use soulkit::pos::{BlockBox, BlockPos};
use soulkit::testing::Rng;

pub const KEY: WorldKey = WorldKey {
    index: 0,
    generation: 0,
};

/// Regions of a town: itself, its market and its plots.
const TOWN: u32 = 100;
/// Blocks from one town to the next, half of which are wilderness.
const STEP: i32 = 1000;

/// So many regions, each with an owner and three flags. `own_texts`: each region greets with a
/// text of its own instead of one of ten.
#[allow(clippy::unwrap_used, reason = "a failure ends the benchmark or test")]
pub fn world(count: u32, own_texts: bool) -> World {
    let mut random = Rng::new(1);
    let towns = count.div_ceil(TOWN);
    let row = towns.isqrt() + 1;
    let regions = (0..count).map(|number| {
        let (town, part) = (number / TOWN, (number % TOWN).cast_signed());
        let corner = [town % row, town / row].map(|n| n.cast_signed() * STEP);
        let (from, size, low, priority) = match part {
            0 => ([0, 0], 500, -64, 0),
            1 => ([0, 0], 250, 60, 20),
            // Every seventh plot reaches into its neighbour.
            _ => {
                let from = [part % 10, part / 10].map(|n| n * 50);
                (from, if part % 7 == 0 { 60 } else { 40 }, 0, 10)
            }
        };
        let from = BlockPos::new(corner[0] + from[0], low, corner[1] + from[1]);
        let area = BlockBox::new(from, from.offset([size - 1, 255, size - 1]));
        let name = |part| RegionId::parse(&format!("town{town}_{part}")).unwrap();
        let mut region = Region::new(name(part), Shape::Box(area));
        region.priority = priority;
        let owner = u128::from(random.next_u64()) << 64 | u128::from(number);
        region.owners.add(Person::Player(owner)).unwrap();
        let text = if own_texts { number } else { number % 10 };
        let text = Value::Text(format!("Welcome to number {text}").into());
        assert!(region.flags.set(flag::GREETING, text));
        assert!(region.flags.set(flag::USE, Value::State(State::Allow)));
        assert!(region.flags.set(flag::PVP, Value::State(State::Deny)));
        (region, (part > 1).then(|| name(0)))
    });
    let (regions, problems) = RegionSet::build(regions);
    assert_eq!(problems, []);
    let mut world = World::closed(KEY, "world");
    world.regions = regions;
    world.is_open = true;
    world
}

/// So many random places inside towns or between them.
pub fn places(regions: u32, count: usize, inside: bool) -> Vec<BlockPos> {
    let mut random = Rng::new(2);
    let towns = regions / TOWN;
    let row = regions.div_ceil(TOWN).isqrt() + 1;
    (0..count)
        .map(|_| {
            let town = random.below(towns);
            let corner = [town % row, town / row].map(|n| n.cast_signed() * STEP);
            let [x, z] = [0; 2].map(|_: i32| random.below(499).cast_signed());
            let shift = if inside { 0 } else { STEP / 2 };
            let y = random.below(100).cast_signed();
            BlockPos::new(corner[0] + x + shift, y, corner[1] + z)
        })
        .collect()
}
