use std::collections::BTreeMap;

use soulkit::polygon::Polygon;
use soulkit::testing::Rng;

use super::*;
use crate::flag::{self, Flag, State, Value};
use crate::region::{Person, Prism};
use crate::set::{Act, IfExists, RegionChange, Wanted};

fn id(text: &str) -> RegionId {
    RegionId::parse(text).unwrap()
}

fn within(random: &mut Rng, low: i32, high: i32) -> i32 {
    low + random.below(high.abs_diff(low) + 1).cast_signed()
}

/// Mostly small ones, some large, some polygons, some without a place.
fn shape(random: &mut Rng) -> Shape {
    let width = *random.pick(&[1, 5, 16, 17, 70, 300, 5000]).unwrap();
    let at = BlockPos::new(
        within(random, -200, 200),
        within(random, -64, 200),
        within(random, -200, 200),
    );
    let size = [0; 3].map(|_: i32| within(random, 0, width));
    match random.below(8) {
        0 => Shape::Nowhere,
        1 => {
            let [dx, dy, dz] = size;
            let corners = [[at.x, at.z], [at.x + dx, at.z], [at.x, at.z + dz]];
            let outline = Polygon::new(&corners).unwrap();
            Shape::Prism(Arc::new(Prism::new(outline, at.y, at.y + dy)))
        }
        _ => Shape::Box(BlockBox::new(at, at.offset(size))),
    }
}

fn point(random: &mut Rng) -> BlockPos {
    BlockPos::new(
        within(random, -260, 260),
        within(random, -64, 260),
        within(random, -260, 260),
    )
}

/// The slow version: a list.
#[derive(Clone, Default)]
struct Plain(BTreeMap<String, (Region, Option<String>)>);

impl Plain {
    fn children(&self, name: &str) -> Vec<String> {
        let all = self.0.iter();
        all.filter(|(_, (_, parent))| parent.as_deref() == Some(name))
            .map(|(name, _)| name.clone())
            .collect()
    }

    fn remove(&mut self, name: &str) {
        for child in self.children(name) {
            self.remove(&child);
        }
        self.0.remove(name);
    }
}

fn names(set: &RegionSet, mut numbers: Vec<RegionNo>) -> Vec<String> {
    numbers.sort_unstable();
    let count = numbers.len();
    numbers.dedup();
    assert_eq!(count, numbers.len(), "a region was found twice");
    let mut names: Vec<_> = numbers
        .iter()
        .map(|&number| set.get(number).unwrap().id.to_string())
        .collect();
    names.sort();
    names
}

fn check(set: &RegionSet, plain: &Plain, random: &mut Rng, seed: u64) {
    assert_eq!(set.len(), plain.0.len(), "seed {seed}");
    let stored: BTreeMap<_, _> = set
        .stored()
        .map(|(region, parent)| {
            (
                region.id.to_string(),
                (region.clone(), parent.map(ToString::to_string)),
            )
        })
        .collect();
    assert_eq!(stored, plain.0, "seed {seed}");
    let used: FlagSet = Flag::all()
        .filter(|&flag| plain.0.values().any(|(region, _)| region.flags.has(flag)))
        .collect();
    assert_eq!(*set.used(), used, "seed {seed}");
    for name in plain.0.keys() {
        let number = set.find(&id(&name.to_uppercase())).unwrap();
        assert_eq!(names(set, set.children(number)), plain.children(name));
    }
    let expected = |is_hit: &dyn Fn(&Shape) -> bool| {
        let hits = plain.0.values().filter(|(region, _)| is_hit(&region.shape));
        hits.map(|(region, _)| region.id.to_string())
            .collect::<Vec<_>>()
    };
    for _ in 0..20 {
        let at = point(random);
        let found = set.containing(at);
        let rank = |number: &RegionNo| {
            let region = set.get(*number).unwrap();
            (Reverse(region.priority), region.id.clone())
        };
        assert!(found.is_sorted_by_key(rank), "seed {seed}, {at:?}");
        assert_eq!(
            names(set, found),
            expected(&|shape| shape.contains(at)),
            "seed {seed}, {at:?}"
        );
        let size = *random.pick(&[3, 40, 500]).unwrap();
        let area = BlockBox::new(at, at.offset([size, size, size / 3]));
        assert_eq!(
            names(set, set.touching(&area)),
            expected(&|shape| shape.meets(&area)),
            "seed {seed}, {area:?}"
        );
    }
}

#[test]
fn random_changes_have_the_same_result_as_on_a_plain_list() {
    for seed in 0..40 {
        let mut random = Rng::new(seed);
        let (mut set, mut plain) = (RegionSet::default(), Plain::default());
        for step in 0..150 {
            let name = format!("r{}", random.below(90));
            let known = set.find(&id(&name));
            match (random.below(10), known) {
                (0..=4, None) => {
                    let region = Region::new(id(&name), shape(&mut random));
                    set.insert(region.clone()).unwrap();
                    plain.0.insert(name, (region, None));
                }
                (0..=4, Some(_)) => {
                    let again = Region::new(id(&name), Shape::Nowhere);
                    assert_eq!(set.insert(again), Err(Refused::Exists));
                }
                (5 | 6, Some(number)) => {
                    let shape = shape(&mut random);
                    let flag = *random.pick(&[flag::BUILD, flag::PVP, flag::USE]).unwrap();
                    let is_set = random.below(2) == 0;
                    let change = |region: &mut Region| {
                        region.shape = shape.clone();
                        region.priority += 1;
                        if is_set {
                            assert!(region.flags.set(flag, Value::State(State::Deny)));
                        } else {
                            region.flags.remove(flag);
                        }
                    };
                    set.change(number, change).unwrap();
                    change(&mut plain.0.get_mut(&name).unwrap().0);
                }
                (7 | 8, Some(number)) => {
                    let parent = format!("r{}", random.below(90));
                    let mut above = Some(parent.clone());
                    let mut is_circle = false;
                    while let Some(here) = above {
                        is_circle |= here == name;
                        above = plain.0.get(&here).and_then(|(_, parent)| parent.clone());
                    }
                    if let Some(found) = set.find(&id(&parent)) {
                        let done = set.set_parent(number, Some(found));
                        if is_circle {
                            assert_eq!(done, Err(Refused::Circle));
                        } else {
                            assert_eq!(done, Ok(()));
                            plain.0.get_mut(&name).unwrap().1 = Some(parent);
                        }
                    }
                }
                (9, Some(number)) => {
                    let children = plain.children(&name);
                    if !children.is_empty() {
                        let refused = set.remove(number, Children::Refuse);
                        assert_eq!(refused, Err(Refused::HasChildren));
                    }
                    let before = plain.0.len();
                    if step % 2 == 0 {
                        plain.remove(&name);
                        let gone = set.remove(number, Children::Remove);
                        assert_eq!(gone, Ok(before - plain.0.len()));
                    } else {
                        plain.0.remove(&name);
                        for child in children {
                            plain.0.get_mut(&child).unwrap().1 = None;
                        }
                        assert_eq!(set.remove(number, Children::Release), Ok(1));
                    }
                }
                _ => {}
            }
            if step == 75 {
                let (old, old_plain) = (set.clone(), plain.clone());
                let number = set
                    .insert(Region::new(id("later"), Shape::Nowhere))
                    .unwrap();
                check(&old, &old_plain, &mut random, seed);
                set.remove(number, Children::Refuse).unwrap();
            }
        }
        check(&set, &plain, &mut random, seed);

        let all = set
            .stored()
            .map(|(region, parent)| (region.clone(), parent.cloned()));
        let (built, problems) = RegionSet::build(all.collect::<Vec<_>>());
        assert_eq!(problems, []);
        check(&built, &plain, &mut random, seed);
    }
}

#[test]
fn building_says_what_it_leaves_out() {
    let plain = |name| Region::new(id(name), Shape::Nowhere);
    let mut global = Region::new(RegionId::global(), Shape::Nowhere);
    global.shape = Shape::Box(BlockBox::new(
        BlockPos::new(0, 0, 0),
        BlockPos::new(1, 1, 1),
    ));
    let (set, problems) = RegionSet::build([
        (plain("a"), Some(id("B"))),
        (plain("b"), Some(id("a"))),
        (plain("A"), None),
        (plain("c"), Some(id("nobody"))),
        (global, None),
    ]);
    assert_eq!(
        problems,
        [
            (id("a"), Refused::Exists),
            (RegionId::global(), Refused::Global),
            (id("b"), Refused::Circle),
            (id("c"), Refused::Missing),
        ]
    );
    let parents: Vec<_> = set.stored().map(|(_, parent)| parent.cloned()).collect();
    assert_eq!(parents, [Some(id("b")), None, None]);
}

#[test]
fn the_region_for_the_whole_world_stands_apart() {
    let mut set = RegionSet::default();
    let town = set.insert(Region::new(id("town"), Shape::Nowhere)).unwrap();
    let global = set.insert(Region::new(RegionId::global(), Shape::Nowhere));
    let global = global.unwrap();
    assert_eq!(set.global(), Some(global));
    assert_eq!(set.set_parent(town, Some(global)), Err(Refused::Global));
    assert_eq!(set.set_parent(global, Some(town)), Err(Refused::Global));
    assert_eq!(set.set_parent(town, Some(town)), Err(Refused::Circle));
    let place = Shape::Box(BlockBox::new(
        BlockPos::new(0, 0, 0),
        BlockPos::new(1, 1, 1),
    ));
    assert_eq!(
        set.change(global, |region| region.shape = place),
        Err(Refused::Global)
    );
    set.change(global, |region| {
        region.id = id("other");
        assert_eq!(region.members.add(Person::Player(1)), Ok(true));
    })
    .unwrap();
    assert_eq!(set.find(&RegionId::global()), Some(global));
    set.remove(global, Children::Refuse).unwrap();
    assert_eq!((set.global(), set.len()), (None, 1));
}

#[test]
fn equal_flags_are_shared_when_many_regions_are_built() {
    let region = |name| {
        let mut region = Region::new(id(name), Shape::Nowhere);
        assert!(region.flags.set(flag::GREETING, Value::Text("Hi".into())));
        (region, None)
    };
    let (set, _) = RegionSet::build([region("a"), region("b")]);
    let texts: Vec<_> = set
        .iter()
        .map(|(_, region)| std::ptr::from_ref(region.flags.value(flag::GREETING).unwrap()))
        .collect();
    assert_eq!(texts[0], texts[1]);
}

#[test]
fn a_changed_copy_is_told_from_an_unchanged_one() {
    let mut set = RegionSet::default();
    assert!(set.is_same(&RegionSet::default()));
    let one = set.insert(Region::new(id("a"), Shape::Nowhere)).unwrap();
    let before = set.clone();
    assert!(set.is_same(&before) && !set.is_same(&RegionSet::default()));
    set.change(one, |region| region.priority = 1).unwrap();
    assert!(!set.is_same(&before));
}

/// What `apply` does, done one by one: the slow version. `None` if one of them is refused.
fn one_by_one(set: &RegionSet, changes: &[RegionChange]) -> Option<RegionSet> {
    let mut set = set.clone();
    for change in changes {
        let known = set.find(&change.id);
        let (number, wanted) = match &change.act {
            Act::Remove(children) => {
                set.remove(known?, *children).ok()?;
                continue;
            }
            Act::Make(_, wanted) => {
                let region = Region::new(change.id.clone(), Shape::Nowhere);
                (set.insert(region).ok()?, wanted)
            }
            Act::Set(wanted) => (known?, wanted),
        };
        let put = |region: &mut Region| {
            if let Some(shape) = &wanted.shape {
                region.shape = shape.clone();
            }
        };
        set.change(number, put).ok()?;
        if let Some(parent) = &wanted.parent {
            let parent = match parent {
                Some(parent) => Some(set.find(parent)?),
                None => None,
            };
            set.set_parent(number, parent).ok()?;
        }
    }
    Some(set)
}

#[test]
fn many_changes_at_once_come_to_the_same_as_one_by_one() {
    let mut compared = 0;
    for seed in 0..60 {
        let mut random = Rng::new(seed);
        let mut set = RegionSet::default();
        for _ in 0..60 {
            let name = |random: &mut Rng| id(&format!("r{}", random.below(60)));
            // Names are mostly right, or hardly a list would be accepted.
            let mut there: Vec<_> = set.iter().map(|(_, one)| one.id.clone()).collect();
            let mut changes = Vec::new();
            for _ in 0..=random.below(12) {
                let known = random.pick(&there).cloned();
                let wanted = Box::new(Wanted {
                    shape: Some(shape(&mut random)),
                    parent: match random.below(4) {
                        0 => Some(None),
                        1 => known.clone().map(Some),
                        _ => None,
                    },
                    ..Wanted::default()
                });
                let (id, act) = match (random.below(6), random.pick(&there).cloned()) {
                    (0, Some(gone)) => {
                        there.retain(|one| *one != gone);
                        let children =
                            *random.pick(&[Children::Remove, Children::Release]).unwrap();
                        (gone, Act::Remove(children))
                    }
                    (1 | 2, Some(id)) => (id, Act::Set(wanted)),
                    _ => (name(&mut random), Act::Make(IfExists::Refuse, wanted)),
                };
                there.push(id.clone());
                if matches!(act, Act::Remove(_)) {
                    there.pop();
                }
                changes.push(RegionChange { id, act });
            }
            let Some(expected) = one_by_one(&set, &changes) else {
                continue;
            };
            compared += 1;
            set.apply(&changes).unwrap();
            let mut plain = Plain::default();
            for (region, parent) in expected.stored() {
                let parent = parent.map(ToString::to_string);
                plain
                    .0
                    .insert(region.id.to_string(), (region.clone(), parent));
            }
            check(&set, &plain, &mut random, seed);
        }
    }
    assert!(compared > 500, "{compared}");
}
