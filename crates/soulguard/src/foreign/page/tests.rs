use std::sync::Mutex;
use std::time::{Duration, Instant};

use soulguard_core::decide::Nobody;
use soulguard_core::flag::{self, Entries, Kind};
use soulguard_core::region::Person;
use soulguard_core::view::WorldKey;
use soulkit::pos::{BlockBox, BlockPos};
use soulkit_api::Fault;
use soulkit_api::panel::testing::Trial;
use soulkit_api::panel::{
    Apply, Asked, Change, Changed, End, List, Order, Outcome, Owner as _, Person as Who, Reader,
    Sort,
};
use soulkit_server::Wait;
use soulkit_server::api::version;
use soulkit_server::sdk::Uuid;

use super::*;

const ID: &str = "minecraft:overworld";
const KIM: u128 = 9;

/// A world without a server. Kim is in the game.
struct Town {
    view: Mutex<Arc<View>>,
    saving: Soon,
    /// What Kim may do.
    nodes: Vec<&'static str>,
    /// Why nothing gets into the file.
    problem: Mutex<Option<String>>,
}

impl Ground for Arc<Town> {
    fn view(&self) -> Arc<View> {
        Arc::clone(&self.view.lock().unwrap())
    }

    fn id(&self, _: &str) -> Option<String> {
        Some(ID.to_owned())
    }

    fn identity(&self) -> &dyn Identity {
        &Nobody
    }

    fn say(&self, message: &Message) -> String {
        message.render(&|key| Some(key.to_owned()))
    }

    fn is_online(&self, player: u128) -> bool {
        player == KIM
    }

    fn holds(&self, _: u128, node: &str) -> bool {
        self.nodes.contains(&node)
    }

    fn name(&self, player: u128) -> Option<String> {
        (player == KIM).then(|| "Kim".to_owned())
    }

    fn player(&self, name: &str) -> Option<u128> {
        name.eq_ignore_ascii_case("kim").then_some(KIM)
    }

    fn players(&self) -> Vec<u128> {
        vec![KIM]
    }

    fn exchange(&self, _: &Asker, all: &[Exchange]) -> bool {
        let mut view = self.view.lock().unwrap();
        let mut next = View::clone(&view);
        for one in all {
            let world = next.world_mut(one.world).unwrap();
            if !world.regions.is_same(&one.old) {
                return false;
            }
            world.regions = one.new.clone();
        }
        *view = Arc::new(next);
        self.saving.ask();
        true
    }

    fn saving(&self) -> &Soon {
        &self.saving
    }

    fn problem(&self, _: &Arc<str>) -> Option<String> {
        self.problem.lock().unwrap().clone()
    }
}

/// A town with the regions `r0`, `r1` and so on, in rows of 200. Each second one is Kim's.
fn town(count: i32, nodes: &[&'static str]) -> Arc<Town> {
    let key = WorldKey {
        index: 0,
        generation: 1,
    };
    let mut world = World::closed(key, "world");
    world.is_open = true;
    let regions = (0..count).map(|index| {
        let (x, z) = (index % 200 * 20, index / 200 * 20);
        let corner = |x, y, z| BlockPos { x, y, z };
        let area = BlockBox::new(corner(x, 60, z), corner(x + index % 15, 70, z + 9));
        let id = RegionId::parse(&format!("r{index}")).unwrap();
        let mut region = Region::new(id, Shape::Box(area));
        region.priority = index % 7;
        assert!(region.flags.set(flag::PVP, Value::State(flag::State::Deny)));
        if index % 2 == 0 {
            region.owners.add(Person::Player(KIM)).unwrap();
        }
        (region, None)
    });
    let (built, _) = soulguard_core::set::RegionSet::build(regions);
    world.regions = built;
    let mut view = View::default();
    view.insert(world);
    Arc::new(Town {
        view: Mutex::new(Arc::new(view)),
        saving: Soon::new(
            "Trying",
            Wait {
                quiet: Duration::ZERO,
                most: Duration::ZERO,
            },
            || Ok::<_, String>(()),
        ),
        nodes: nodes.to_vec(),
        problem: Mutex::default(),
    })
}

/// Somebody at a panel.
fn reader(pages: &Pages, who: Who) -> Reader<'_> {
    let ask = |function: &str, request: Data| Ok(pages.answer(function, &request));
    Reader::new(ask, Asked::by(who))
}

fn kim() -> Who {
    Who::player(Uuid::from_u128(KIM), "Kim")
}

fn on(region: &str) -> Change {
    Change::on(REGIONS_PAGE, Some(&format!("{ID} {region}")))
}

fn refusal(answer: Result<Outcome<Vec<Changed>>, Fault>) -> Refused {
    match answer {
        Err(Fault::Refused(refused)) => refused,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_page_keeps_to_the_interface() {
    let town = town(3, &[]);
    let pages = pages(Arc::clone(&town));
    let tried = Trial::new(&pages)
        .settled(|| town.saving.finish())
        .value("parent", "r2")
        .value("flags.time-lock", "+300")
        .run();
    assert_eq!((tried.pages, tried.values), (1, 1));
}

#[test]
fn every_flag_can_be_set_and_is_as_the_answer_says() {
    let town = town(1, &[]);
    let pages = pages(Arc::clone(&town));
    let console = reader(&pages, Who::new(Asks::Console));
    let sample = |flag: Flag| -> Data {
        let word = value::offered(flag.kind()).first().copied();
        match flag.kind() {
            Kind::Switch => true.into(),
            Kind::Whole | Kind::Count => 3.into(),
            Kind::Decimal => 1.5.into(),
            Kind::Text => "Hi\nyou".into(),
            Kind::Time => "+300".into(),
            Kind::Level => "5".into(),
            Kind::Permission => "zoo.enter".into(),
            Kind::Place => "1, 2, 3".into(),
            Kind::List(entries) => {
                let entry = match entries {
                    Entries::Repeats { .. } => "5 /say a, b",
                    Entries::Lines => "say a, b",
                    Entries::EffectNames => "speed",
                    Entries::Sounds | Entries::Effects => return Data::Null,
                    _ => word.unwrap_or("stone"),
                };
                Data::List(vec![entry.into()])
            }
            _ => word.unwrap_or_default().into(),
        }
    };
    let flags: Vec<_> = Flag::ours()
        .map(|flag| (format!("flags.{flag}"), sample(flag)))
        .filter(|(_, sample)| *sample != Data::Null)
        .collect();
    let object = format!("{ID} r0");
    let seen = console.read_all(REGIONS_PAGE, Some(&object)).unwrap();
    let change = flags.iter().fold(on("r0"), |change, (path, sample)| {
        change.set(path, sample.clone(), seen.values[path].version.clone())
    });
    let done = console.apply(Apply::new("1", vec![change]));
    let Ok(Outcome::Done { done, .. }) = done else {
        panic!("{done:?}");
    };
    let now = console.read_all(REGIONS_PAGE, Some(&object)).unwrap();
    for (path, _) in &flags {
        assert!(now.values[path].value.is_some(), "{path}");
        assert_eq!(
            done[0].values[path].version, now.values[path].version,
            "{path}"
        );
    }
}

#[test]
fn whoever_changes_regions_needs_the_permissions_of_the_commands() {
    let town = town(
        3,
        &[TO_SEE[0], TO_SEE[1], "soulguard.region.setpriority.own.r0"],
    );
    let pages = pages(Arc::clone(&town));
    let kim = reader(&pages, kim());
    let seen = |region: &str| region[1..].parse().unwrap();
    let rank = |id: &str, region: &str, reader: &Reader<'_>| {
        let change = on(region).set("priority", 40, version(Some(&Data::Int(seen(region)))));
        reader.apply(Apply::new(id, vec![change]))
    };
    assert!(matches!(rank("1", "r0", &kim), Ok(Outcome::Done { .. })));
    // It belongs to nobody.
    let refused = refusal(rank("2", "r1", &kim));
    assert_eq!(refused.reason, Reason::NotAllowed);
    assert_eq!(refused.places()[0].path.as_deref(), Some("priority"));
    let console = reader(&pages, Who::new(Asks::Console));
    assert!(matches!(
        rank("3", "r1", &console),
        Ok(Outcome::Done { .. })
    ));
    let guest = reader(&pages, Who::new(Asks::Guest));
    let refused = refusal(rank("4", "r2", &guest));
    assert_eq!(refused.reason, Reason::NotAllowed);
    let gone = Who::player(Uuid::from_u128(5), "Ann");
    let refused = refusal(rank("5", "r2", &reader(&pages, gone)));
    assert_eq!(refused.reason, Reason::Offline);
    let agent = reader(&pages, Who::new(Asks::Agent));
    assert!(matches!(rank("6", "r2", &agent), Ok(Outcome::Done { .. })));
}

#[test]
fn whoever_may_not_list_regions_does_not_see_them() {
    let pages = pages(town(1, &[TO_SEE[0]]));
    let refused = reader(&pages, kim()).list(List::new(REGIONS_PAGE));
    let refused = refused.unwrap_err().to_string();
    assert!(refused.contains("may not see"), "{refused}");
}

#[test]
fn whoever_was_slower_sees_the_conflict() {
    let town = town(3, &[]);
    let pages = pages(Arc::clone(&town));
    let console = reader(&pages, Who::new(Asks::Console));
    let object = format!("{ID} r1");
    let seen = console.read_all(REGIONS_PAGE, Some(&object)).unwrap();
    let pvp = |id: &str, word: &str| {
        let version = seen.values["flags.pvp"].version.clone();
        let change = on("r1").set("flags.pvp", word, version);
        console.apply(Apply::new(id, vec![change]))
    };
    assert!(matches!(pvp("1", "allow"), Ok(Outcome::Done { .. })));
    let refused = refusal(pvp("2", "deny"));
    assert_eq!(refused.reason, Reason::Conflict);
    assert_eq!(refused.places()[0].value, Some("allow".into()));
    // Another value of the same region is nobody's business.
    let version = seen.values["flags.build"].version.clone();
    let other = on("r1").set("flags.build", "deny", version);
    let done = console.apply(Apply::new("3", vec![other]));
    assert!(matches!(done, Ok(Outcome::Done { .. })));
}

#[test]
fn a_region_gets_another_place() {
    let town = town(
        2,
        &[TO_SEE[0], TO_SEE[1], "soulguard.region.redefine.own.r0"],
    );
    let pages = pages(Arc::clone(&town));
    let (kim, console) = (
        reader(&pages, kim()),
        reader(&pages, Who::new(Asks::Console)),
    );
    let place = |who: &Reader<'_>, id: &str, region: &str, area: Option<String>| {
        let object = format!("{ID} {region}");
        let seen = who.read_all(REGIONS_PAGE, Some(&object)).unwrap();
        let version = seen.values["area"].version.clone();
        let change = match area {
            Some(area) => on(region).set("area", area, version),
            None => on(region).unset("area", version),
        };
        who.apply(Apply::new(id, vec![change]))
    };
    let done = place(&kim, "1", "r0", Some(format!("cuboid {ID} 9,70,-3 0,60,5")));
    let Ok(Outcome::Done { done, .. }) = done else {
        panic!("{done:?}");
    };
    let sorted = format!("cuboid {ID} 0,60,-3 9,70,5");
    assert_eq!(done[0].values["area"].value, Some(sorted.into()));
    let outline = format!("poly2d {ID} 60 70 0,0 20,0 0,20");
    let done = place(&kim, "2", "r0", Some(outline));
    assert!(matches!(done, Ok(Outcome::Done { .. })), "{done:?}");
    // Not theirs, in another world, too few corners, and what has no place.
    let box_of = |world: &str| Some(format!("cuboid {world} 0,0,0 1,1,1"));
    for (id, who, region, area, reason) in [
        ("3", &kim, "r1", box_of(ID), Reason::NotAllowed),
        (
            "4",
            &kim,
            "r0",
            box_of("minecraft:the_nether"),
            Reason::Invalid,
        ),
        (
            "5",
            &kim,
            "r0",
            Some(format!("poly2d {ID} 0 9 0,0 5,5")),
            Reason::Invalid,
        ),
        ("6", &console, "__global__", box_of(ID), Reason::Invalid),
    ] {
        let refused = refusal(place(who, id, region, area));
        assert_eq!(refused.reason, reason, "{refused}");
        assert_eq!(
            refused.places()[0].path.as_deref(),
            Some("area"),
            "{refused}"
        );
    }
    let done = place(&console, "7", "r0", None);
    assert!(matches!(done, Ok(Outcome::Done { .. })), "{done:?}");
}

#[test]
fn a_change_that_is_not_in_the_file_is_not_called_saved() {
    let town = town(1, &[]);
    let pages = pages(Arc::clone(&town));
    let console = reader(&pages, Who::new(Asks::Console));
    *town.problem.lock().unwrap() = Some("somebody has edited the file".to_owned());
    let change = on("r0").set("priority", 3, version(Some(&Data::Int(0))));
    let done = console.apply(Apply::new("1", vec![change]));
    assert!(matches!(done, Ok(Outcome::Done { saved: false, .. })));
    town.saving.finish();
    let order = console.order(Order::new("1")).unwrap();
    assert_eq!(order.end, Some(End::Unsaved));
    assert_eq!(order.text.as_deref(), Some("somebody has edited the file"));
}

#[test]
fn regions_are_found_by_their_people() {
    let town = town(5, &[]);
    let pages = pages(Arc::clone(&town));
    let console = reader(&pages, Who::new(Asks::Console));
    let find = |text: &str| {
        let mut list = List::new(REGIONS_PAGE);
        list.search = Some(text.to_owned());
        console.list(list).unwrap().total.unwrap()
    };
    // The region of the whole world is always there.
    assert_eq!((find(""), find("R3"), find("kim")), (6, 1, 3));
    assert_eq!(find("minecraft"), 0);
}

/// How long the page takes for many regions: `cargo test --profile trial -p soulguard --lib costs
/// -- --ignored --nocapture`.
#[test]
#[ignore = "measures"]
fn costs() {
    let town = town(50_000, &[]);
    let pages = pages(Arc::clone(&town));
    let console = reader(&pages, Who::new(Asks::Console));
    let time = |what: &str, run: &dyn Fn()| {
        let mut times: Vec<_> = (0..20)
            .map(|_| {
                let start = Instant::now();
                run();
                start.elapsed()
            })
            .collect();
        times.sort_unstable();
        println!("{what}: {:?}, at most {:?}", times[10], times[19]);
    };
    let list = |search: &str, sort: &str| {
        let mut list = List::new(REGIONS_PAGE);
        list.search = Some(search.to_owned());
        list.sort = vec![Sort::by(sort)];
        list
    };
    for (what, search, sort) in [
        ("all, by size", "", "size"),
        ("found, by owners", "r12", "owners"),
        ("found by player, by flags", "kim", "flag-count"),
    ] {
        time(what, &|| {
            console.list(list(search, sort)).unwrap();
        });
    }
    time("a region", &|| {
        let name = format!("{ID} r777");
        console.read_all(REGIONS_PAGE, Some(&name)).unwrap();
    });
    let id = std::cell::Cell::new(0);
    time("a change", &|| {
        id.set(id.get() + 1);
        let now = town.view().worlds().next().unwrap().regions.clone();
        let number = now.find(&RegionId::parse("r777").unwrap()).unwrap();
        let rank = now.get(number).unwrap().priority;
        let version = version(Some(&Data::Int(rank.into())));
        let change = on("r777").set("priority", rank + 1, version);
        let done = console.apply(Apply::new(id.get().to_string(), vec![change]));
        assert!(matches!(done, Ok(Outcome::Done { .. })));
    });
}
