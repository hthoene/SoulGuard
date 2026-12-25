use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::SystemTime;

use soulkit::pos::{BlockBox, BlockPos};
use soulkit::testing::folder;
use soulkit_protect::{Follow, State};

use super::*;
use crate::flag::{BUILD, ENTRY, FLY, GREETING, State as Says};
use crate::region::MAX_PEOPLE;
use crate::store::{BACKUPS, REGIONS, RegionFile, Saved};

fn id(text: &str) -> RegionId {
    RegionId::parse(text).unwrap()
}

fn place(at: i32) -> Shape {
    let from = BlockPos::new(at * 10, 0, 0);
    Shape::Box(BlockBox::new(from, from.offset([9, 9, 9])))
}

fn wanted(change: impl FnOnce(&mut Wanted)) -> Box<Wanted> {
    let mut wanted = Box::default();
    change(&mut wanted);
    wanted
}

fn make(name: &str, parent: Option<&str>) -> RegionChange {
    let act = Act::Make(
        IfExists::Refuse,
        wanted(|wanted| {
            wanted.shape = Some(place(0));
            wanted.parent = parent.map(|parent| Some(id(parent)));
        }),
    );
    RegionChange { id: id(name), act }
}

fn set(name: &str, change: impl FnOnce(&mut Wanted)) -> RegionChange {
    let act = Act::Set(wanted(change));
    RegionChange { id: id(name), act }
}

fn below(name: &str, parent: Option<&str>) -> RegionChange {
    set(name, |wanted| wanted.parent = Some(parent.map(id)))
}

fn remove(name: &str, children: Children) -> RegionChange {
    let act = Act::Remove(children);
    RegionChange { id: id(name), act }
}

fn failed(index: usize, why: impl Into<Unfit>) -> Result<(), Failed> {
    let why = why.into();
    Err(Failed { index, why })
}

/// The names with their parents, by the alphabet.
fn shown(set: &RegionSet) -> String {
    let regions = set.stored().map(|(region, parent)| match parent {
        Some(parent) => format!("{}<{parent}", region.id),
        None => region.id.to_string(),
    });
    let mut regions: Vec<_> = regions.collect();
    regions.sort();
    regions.join(" ")
}

fn made(changes: &[RegionChange]) -> RegionSet {
    let mut set = RegionSet::default();
    set.apply(changes).unwrap();
    set
}

#[test]
fn one_that_fails_undoes_all() {
    let mut set = made(&[make("town", None)]);
    let before = set.clone();
    let mut changes: Vec<_> = (0..1000)
        .map(|n| make(&format!("plot{n}"), Some("town")))
        .collect();
    changes[499] = make("Plot7", None);
    assert_eq!(set.apply(&changes), failed(499, Refused::Exists));
    assert!(set.is_same(&before) && set.len() == 1);
    changes.remove(499);
    assert_eq!(set.apply(&changes), Ok(()));
    let town = set.find(&id("town")).unwrap();
    assert_eq!((set.len(), set.children(town).len()), (1000, 999));
    assert_eq!(before.len(), 1);
}

#[test]
fn a_region_and_its_child_come_in_either_order() {
    let (town, inn) = (make("town", None), make("inn", Some("TOWN")));
    for changes in [[town.clone(), inn.clone()], [inn.clone(), town]] {
        assert_eq!(shown(&made(&changes)), "inn<town town");
    }
    let mut set = RegionSet::default();
    let changes = [make("moat", None), inn];
    assert_eq!(set.apply(&changes), failed(1, Unfit::NoParent));
}

#[test]
fn circles_count_only_at_the_end() {
    let mut set = made(&[make("a", None), make("b", None), make("c", None)]);
    let (a, b) = (below("a", Some("b")), below("b", Some("c")));
    let circle = [a.clone(), b.clone(), below("c", Some("a"))];
    assert_eq!(set.apply(&circle), failed(2, Refused::Circle));
    assert_eq!(
        set.apply(&[below("a", Some("a"))]),
        failed(0, Refused::Circle)
    );
    assert_eq!(shown(&set), "a b c");
    let news = ["b", "c", "a"].map(Some);
    let news = [0, 1, 2].map(|n| make(["a", "b", "c"][n], news[n]));
    let mut empty = RegionSet::default();
    assert!(empty.apply(&news).is_err() && empty.is_empty());

    set.apply(&[a, b]).unwrap();
    // Turned round: a stands above b before b is taken from c.
    let turned = [below("c", Some("a")), below("b", None)];
    set.apply(&turned).unwrap();
    assert_eq!(shown(&set), "a<b b c<a");
}

#[test]
fn replacing_keeps_nothing_but_name_and_children() {
    let mut full = make("town", Some("land"));
    let Act::Make(_, all) = &mut full.act else {
        unreachable!()
    };
    all.priority = Some(5);
    all.flags = vec![(BUILD, Some(Value::State(Says::Deny)))];
    all.groups = vec![(BUILD, Some(Group::Members))];
    all.owners.add = vec![Person::Player(1)];
    all.members.all = Some(People::default());
    let mut set = made(&[full, make("land", None), make("inn", Some("town"))]);
    let town = set.find(&id("town")).unwrap();
    assert_eq!(set.get(town).unwrap().flags.group(BUILD), Group::Members);

    let again = |if_exists| {
        let act = Act::Make(if_exists, wanted(|wanted| wanted.shape = Some(place(3))));
        let id = id("Town");
        [RegionChange { id, act }]
    };
    let before = set.clone();
    assert_eq!(
        set.apply(&again(IfExists::Refuse)),
        failed(0, Refused::Exists)
    );
    set.apply(&again(IfExists::Keep)).unwrap();
    assert_eq!(set.changes(&before, 0), Some(Vec::new()));
    set.apply(&again(IfExists::Replace)).unwrap();
    assert_eq!(set.get(town), Some(&Region::new(id("town"), place(3))));
    assert_eq!(shown(&set), "inn<town land town");
}

#[test]
fn removing_takes_children_along_or_leaves_them() {
    let family = [
        make("town", None),
        make("inn", Some("town")),
        make("room", Some("inn")),
    ];
    let mut set = made(&family);
    let children = remove("town", Children::Refuse);
    assert_eq!(set.apply(&[children]), failed(0, Refused::HasChildren));
    let gone = remove("town", Children::Remove);
    // Whoever is gone already cannot be removed again.
    let twice = [gone.clone(), remove("room", Children::Remove)];
    assert_eq!(set.apply(&twice), failed(1, Refused::Missing));
    let mut released = set.clone();
    released
        .apply(&[remove("town", Children::Release)])
        .unwrap();
    assert_eq!(shown(&released), "inn room<inn");
    // One that waits for its parent is forgotten with its region.
    let room = remove("room", Children::Refuse);
    let anew = [below("room", Some("late")), room, make("room", None), gone];
    set.apply(&anew).unwrap();
    assert_eq!(shown(&set), "room");
}

#[test]
fn what_is_not_named_stays() {
    let mut set = made(&[make("town", None)]);
    let change = |change: fn(&mut Wanted)| [super::tests::set("town", change)];
    let changes = change(|wanted| {
        wanted.priority = Some(2);
        wanted.flags = vec![(GREETING, Some(Value::Text("Hi".into())))];
        wanted.members.add = vec![Person::Player(1), Person::Player(2)];
    });
    set.apply(&changes).unwrap();
    let changes = change(|wanted| {
        wanted.flags = vec![(ENTRY, Some(Value::State(Says::Deny)))];
        wanted.members.remove = vec![Person::Player(1), Person::Player(9)];
    });
    set.apply(&changes).unwrap();
    let town = set.get(set.find(&id("town")).unwrap()).unwrap();
    assert_eq!((town.priority, &town.shape), (2, &place(0)));
    assert!(town.flags.has(GREETING) && town.flags.has(ENTRY));
    assert_eq!(town.members.players().collect::<Vec<_>>(), [2]);
    let changes = change(|wanted| wanted.flags = vec![(GREETING, None), (ENTRY, None)]);
    set.apply(&changes).unwrap();
    let town = set.find(&id("town")).unwrap();
    assert!(set.get(town).unwrap().flags.is_empty() && set.used().is_empty());
}

#[test]
fn the_rules_of_the_commands_hold() {
    let mut set = made(&[make("town", None)]);
    let all = set.clone();
    let mut refused = |name, change: fn(&mut Wanted)| {
        let failed = set.apply(&[super::tests::set(name, change)]).unwrap_err();
        assert!(set.is_same(&all));
        failed.why
    };
    let global = Unfit::Region(Refused::Global);
    let missing = Unfit::Region(Refused::Missing);
    assert_eq!(refused("inn", |_| ()), missing);
    let whole = |wanted: &mut Wanted| wanted.shape = Some(place(0));
    assert_eq!(refused("__global__", whole), global);
    let parent = |wanted: &mut Wanted| wanted.parent = Some(Some(RegionId::global()));
    assert_eq!(refused("town", parent), global);
    let kind = |wanted: &mut Wanted| wanted.flags = vec![(FLY, Some(Value::Whole(1)))];
    assert_eq!(refused("town", kind), Unfit::Value(FLY));
    let kept = |wanted: &mut Wanted| {
        wanted.flags = vec![(CHUNK_UNLOAD, Some(Value::State(Says::Deny)))];
    };
    assert_eq!(refused("__global__", kept), Unfit::Value(CHUNK_UNLOAD));
    let group = |wanted: &mut Wanted| wanted.groups = vec![(CHUNK_UNLOAD, Some(Group::All))];
    assert_eq!(refused("town", group), Unfit::Group(CHUNK_UNLOAD));
    let people = |wanted: &mut Wanted| {
        wanted.owners.add = (0..=MAX_PEOPLE as u128).map(Person::Player).collect();
    };
    assert_eq!(refused("town", people), Unfit::Owners);
    let world = [make("__global__", None)];
    assert_eq!(set.apply(&world), failed(0, Refused::Global));

    let deny = |wanted: &mut Wanted| wanted.flags = vec![(BUILD, Some(Value::State(Says::Deny)))];
    set.apply(&[super::tests::set("__global__", deny)]).unwrap();
    assert!(set.global().is_some());
    let nothing = |wanted: &mut Wanted| wanted.flags = vec![(BUILD, None)];
    set.apply(&[super::tests::set("__global__", nothing)])
        .unwrap();
    assert_eq!(set.global(), None);
}

/// Counts the states.
#[derive(Default)]
struct States(AtomicUsize);

impl Follow<RegionSet> for States {
    fn before(&self, _: &RegionSet) {}

    fn after(&self, _: &RegionSet) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

fn change(state: &State<RegionSet>, follow: &impl Follow<RegionSet>, changes: &[RegionChange]) {
    let done = state.change(follow, |set| {
        let mut next = set.clone();
        next.apply(changes).map(|()| (next, ()))
    });
    done.unwrap();
}

#[test]
fn a_thousand_changes_are_one_state_and_one_file() {
    let (state, states) = (State::new(RegionSet::default()), States::default());
    let changes: Vec<_> = (0..1000).map(|n| make(&format!("r{n}"), None)).collect();
    change(&state, &states, &changes);
    assert_eq!(states.0.into_inner(), 1);
    let folder = folder("a-thousand-changes");
    let mut file = RegionFile::new(folder.clone(), "world");
    let saved = file.save(&state.get(), SystemTime::now()).unwrap();
    assert!(matches!(saved, Saved::Done(None)) && BACKUPS > 0);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    assert!(folder.join(REGIONS).exists());
    let loaded = RegionFile::new(folder, "world").load().unwrap();
    assert_eq!(loaded.regions.len(), 1000);
}

#[test]
fn changes_at_the_same_moment_do_not_lose_each_other() {
    const EACH: usize = 40;
    const TIMES: usize = 30;
    let state = &State::new(RegionSet::default());
    thread::scope(|scope| {
        for caller in ["a", "b"] {
            scope.spawn(move || {
                for time in 0..TIMES {
                    let name = |n| format!("{caller}{time}_{n}");
                    let changes: Vec<_> = (0..EACH).map(|n| make(&name(n), None)).collect();
                    change(state, &(), &changes);
                }
            });
        }
        scope.spawn(move || {
            for time in 0..TIMES {
                let region = Region::new(id(&format!("typed{time}")), Shape::Nowhere);
                let done = state.change(&(), |set| {
                    let mut next = set.clone();
                    next.insert(region.clone()).map(|_| (next, ()))
                });
                done.unwrap();
            }
        });
        scope.spawn(move || {
            for _ in 0..2000 {
                let set = state.get();
                let typed = set
                    .iter()
                    .filter(|(_, one)| one.id.as_str().starts_with('t'));
                assert_eq!((set.len() - typed.count()) % EACH, 0);
                thread::yield_now();
            }
        });
    });
    assert_eq!(state.get().len(), 2 * TIMES * EACH + TIMES);
}
