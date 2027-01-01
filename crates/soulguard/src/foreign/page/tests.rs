use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use soulguard_core::decide::Nobody;
use soulguard_core::flag::{self, Entries, Kind};
use soulguard_core::region::Person;
use soulguard_core::settings::{ONLY_SERVER, Settings};
use soulguard_core::view::WorldKey;
use soulkit::config::{Current, Own};
use soulkit::pos::{BlockBox, BlockPos};
use soulkit::testing::English;
use soulkit_api::Fault;
use soulkit_api::panel::testing::Trial;
use soulkit_api::panel::{
    Apply, Asked, Change, Changed, Counts, End, Limits, List, Order, Origin, Outcome, Owner as _,
    PageText, Person as Who, Reader, Sort, verify_page,
};
use soulkit_server::Wait;
use soulkit_server::api::version;
use soulkit_server::panel::{self, Pages, Panel};
use soulkit_server::sdk::Uuid;

use super::settings::{Home, Homes, SETTINGS_PAGE, WORLDS_PAGE};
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

fn pages(town: Arc<Town>) -> Pages {
    let english = english();
    Panel::new("soulguard")
        .table(regions(town))
        .words(move |message| english.text(message))
        .pages()
}

/// The texts as the console shows them.
fn english() -> English {
    English::read(
        "soulguard",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang"),
    )
}

/// The regions of this town, the settings, and those of the world `nether`, with their files in this
/// folder.
fn all_pages(town: Arc<Town>, folder: &str) -> Pages {
    let folder = soulkit::testing::folder(folder);
    let settings = Arc::new(Current::<Settings>::open(folder.join("config.toml")).0);
    let homes = Arc::new(Folder {
        path: folder,
        server: Settings::default(),
        own: Mutex::default(),
        reading: Mutex::default(),
    });
    let nether = homes.path.join("nether");
    fs::create_dir_all(&nether).unwrap();
    let file = nether.join("config.toml");
    fs::write(&file, "regions.max-claim-volume = 5000\n").unwrap();
    let of_nether = Own::load(&homes.server, &file, "", ONLY_SERVER).1;
    homes.put(vec![("nether".into(), of_nether), ("end".into(), None)]);
    let english = english();
    Panel::new("soulguard")
        .table(regions(town))
        .settings(panel::Settings::new(SETTINGS_PAGE, "Settings", &settings))
        .table(settings::worlds(homes))
        .words(move |message| english.text(message))
        .pages()
}

/// `UPDATE_PAGES=1` writes what the pages say of themselves into `lang/pages`.
#[test]
fn pages_have_their_texts() {
    let _alone = crate::foreign::tests::ADDS_FLAGS.lock();
    let pages = all_pages(town(0, &[]), "page-texts");
    pages.check_texts(concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang/pages"));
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
fn the_page_can_be_described_before_a_world_is_open() {
    let page = PageText::new(super::blocks::all(&[]));
    verify_page(&page, &Limits::new()).unwrap();
}

/// `RECORD_PANEL=<folder>` writes down what is said, for the recorded messages of SoulKit.
#[test]
fn the_pages_keep_to_the_interface() {
    let _alone = crate::foreign::tests::ADDS_FLAGS.lock();
    let town = town(3, &[]);
    let pages = all_pages(Arc::clone(&town), "page-interface");
    let wand = [("regions.wand".to_owned(), "minecraft:stick".into())];
    let mut trial = Trial::new(&pages)
        .settled(|| town.saving.finish())
        .value("parent", "r2")
        .value("flags.time-lock", "+300")
        .example(WORLDS_PAGE, "end", wand.into());
    if let Some(folder) = std::env::var_os("RECORD_PANEL") {
        trial = trial.write_down(folder, "soulguard");
    }
    let tried = trial.run();
    assert_eq!((tried.pages, tried.values, tried.objects), (3, 3, 2));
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
        &[
            TO_SEE[0],
            TO_SEE[1],
            concat!("soulguard.region.", "setpriority.own.r0"),
        ],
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
        &[
            TO_SEE[0],
            TO_SEE[1],
            concat!("soulguard.region.", "redefine.own.r0"),
        ],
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

#[test]
fn regions_are_made_and_removed_with_the_permissions_of_the_commands() {
    let nodes = [TO_SEE[0], TO_SEE[1], "soulguard.region.define"];
    let town = town(2, &nodes);
    let pages = pages(Arc::clone(&town));
    let console = reader(&pages, Who::new(Asks::Console));
    let kim = reader(&pages, kim());
    let area = |x: i32| format!("cuboid {ID} {x},0,0 {x},9,9");
    let make = |who: &Reader<'_>, id: &str, name: &str, values: &[(&str, Data)]| {
        let values = values
            .iter()
            .map(|(path, value)| ((*path).to_owned(), value.clone()));
        let mut change = Change::on(REGIONS_PAGE, Some(name));
        change.make = Some(values.collect());
        who.apply(Apply::new(id, vec![change]))
    };
    let owners: Data = vec!["g:staff".to_owned()].into_data();
    let place = |x| ("area", area(x).into());
    let done = make(&kim, "1", "Town", &[place(1), ("owners", owners)]);
    let Ok(Outcome::Done { done, .. }) = done else {
        panic!("{done:?}")
    };
    assert_eq!(done[0].object.as_deref(), Some(&*format!("{ID} Town")));
    // A flag needs the permission for flags, and /rg define alone does not give it.
    let flag = ("flags.pvp", "deny".into());
    let refused = refusal(make(&kim, "2", "inn", &[place(2), flag.clone()]));
    assert_eq!(refused.places()[0].path.as_deref(), Some("flags.pvp"));
    let parent = ("parent", "town".into());
    let child = make(&console, "3", "inn", &[place(2), flag, parent]);
    assert!(matches!(child, Ok(Outcome::Done { .. })), "{child:?}");
    for (id, name, reason) in [
        ("4", "town", Reason::Invalid),
        ("5", &*format!("{ID} TOWN"), Reason::Exists),
        ("6", &*format!("{ID} __global__"), Reason::Exists),
        ("7", &*format!("{ID} a b"), Reason::Invalid),
        ("8", "minecraft:the_moon town", Reason::Invalid),
    ] {
        let refused = refusal(make(&console, id, name, &[]));
        assert_eq!(refused.reason, reason, "{name}: {refused}");
    }

    let object = format!("{ID} Town");
    let version = console
        .read_all(REGIONS_PAGE, Some(&object))
        .unwrap()
        .version;
    let mut remove = on("Town");
    remove.remove = version;
    let refused = refusal(kim.apply(Apply::new("9", vec![remove.clone()])));
    assert_eq!(refused.reason, Reason::NotAllowed);
    let mut apply = Apply::new("10", vec![remove]);
    let asked = console.apply(apply.clone());
    let Ok(Outcome::Ask(text)) = &asked else {
        panic!("{asked:?}")
    };
    assert!(text.starts_with("Town is the parent of inn."), "{text}");
    (apply.id, apply.asked) = ("11".to_owned(), true);
    let done = console.apply(apply);
    assert!(matches!(done, Ok(Outcome::Done { .. })), "{done:?}");
    let inn = console
        .read_all(REGIONS_PAGE, Some(&format!("{ID} inn")))
        .unwrap();
    assert_eq!(inn.values["parent"].value, None);
    assert_eq!(
        inn.values["set-flags"].value,
        Some(Data::List(vec!["pvp".into()]))
    );
}

/// Worlds with files and without a server.
struct Folder {
    path: PathBuf,
    server: Settings,
    own: Mutex<BTreeMap<Arc<str>, Option<Own>>>,
    reading: Mutex<()>,
}

impl Homes for Arc<Folder> {
    fn homes(&self) -> Vec<Home> {
        let own = self.own.lock().unwrap();
        let home = |(name, own): (&Arc<str>, &Option<Own>)| Home {
            id: format!("minecraft:{name}"),
            name: Arc::clone(name),
            own: own.clone().map(Arc::new),
        };
        own.iter().map(home).collect()
    }

    fn server(&self) -> Arc<Settings> {
        Arc::new(self.server.clone())
    }

    fn file(&self, name: &str) -> (PathBuf, String) {
        let path = self.path.join(name).join("config.toml");
        (path, format!("worlds/{name}"))
    }

    fn hold(&self) -> MutexGuard<'_, ()> {
        self.reading.lock().unwrap()
    }

    fn put(&self, all: Vec<(Arc<str>, Option<Own>)>) {
        self.own.lock().unwrap().extend(all);
    }
}

#[test]
fn settings_of_a_world_are_in_its_file_and_the_rest_is_as_the_server() {
    let folder = soulkit::testing::folder("page-worlds");
    let nether = folder.join("nether");
    fs::create_dir_all(&nether).unwrap();
    let text = "# Mine.\nfire.disable-all-fire-spread = true\n";
    fs::write(nether.join("config.toml"), text).unwrap();
    let mut server = Settings::default();
    server.regions.max_claim_volume = 77;
    let homes = Arc::new(Folder {
        path: folder,
        server,
        own: Mutex::default(),
        reading: Mutex::default(),
    });
    let of_nether = || Own::load(&homes.server, &nether.join("config.toml"), "", ONLY_SERVER).1;
    homes.put(vec![("nether".into(), of_nether()), ("end".into(), None)]);
    let table = settings::worlds(Arc::clone(&homes));
    let pages = Panel::new("soulguard").table(table).pages();
    let example = [("regions.wand".to_owned(), "minecraft:stick".into())];
    let tried = Trial::new(&pages)
        .example(WORLDS_PAGE, "end", example.into())
        .run();
    assert_eq!((tried.pages, tried.objects), (1, 1));
    assert_eq!(
        fs::read_to_string(nether.join("config.toml")).unwrap(),
        text
    );

    let console = reader(&pages, Who::new(Asks::Console));
    let world = Some("minecraft:nether");
    let seen = console.read_all(WORLDS_PAGE, world).unwrap().values;
    let above = &seen["regions.max-claim-volume"];
    assert_eq!(
        (&above.value, &above.from),
        (&Some(77.into()), &Some(Origin::Above))
    );
    // Edited by hand meanwhile: that stays, and waits for a reload.
    let edited = format!("{text}mobs.block-other-explosions = true\n");
    fs::write(nether.join("config.toml"), &edited).unwrap();
    let set =
        Change::on(WORLDS_PAGE, world).set("regions.max-claim-volume", 5, above.version.clone());
    let done = console.apply(Apply::new("1", vec![set]));
    assert!(
        matches!(done, Ok(Outcome::Done { saved: true, .. })),
        "{done:?}"
    );
    let text = fs::read_to_string(nether.join("config.toml")).unwrap();
    assert!(
        text.starts_with(&edited) && text.ends_with("max-claim-volume = 5\n"),
        "{text}"
    );
    let own = homes.homes().remove(1).own.unwrap();
    let keys: Vec<_> = own.iter().map(|(key, _)| key).collect();
    assert_eq!(
        keys,
        ["fire.disable-all-fire-spread", "regions.max-claim-volume"]
    );
    let now = console.read_all(WORLDS_PAGE, world).unwrap().values;
    assert_eq!(
        now["mobs.block-other-explosions"].counts,
        Some(Counts::Reload)
    );
    assert_eq!(now["count"].value, Some(3.into()));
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
