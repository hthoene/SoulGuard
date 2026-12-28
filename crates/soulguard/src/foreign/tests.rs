use std::sync::Mutex;

use soulguard_api::{
    At, Change, Children, Flag, Flags, IfExists, List, NewFlags, Otherwise, Part, Person, Region,
    Seen, Shape, Standing, State, Stored, Test, Version, Versions, Which,
};
use soulguard_core::decide::Nobody;
use soulguard_core::view::{View, World, WorldKey};
use soulkit::message::Message;
use soulkit_api::{Fault, Refused};
use soulkit_server::sdk::{BlockPos, Uuid};

use super::change::{Reader, Stopped, conflict, make, refused};
use super::values::Values;
use super::{ask, flags, list, saved};
use crate::worlds::Written;

const ID: &str = "minecraft:overworld";

/// A server with one world, as another plugin sees it.
struct Town {
    view: View,
    runs_commands: bool,
}

impl Town {
    fn new() -> Self {
        let mut view = View::default();
        let key = WorldKey {
            index: 0,
            generation: 1,
        };
        let mut world = World::closed(key, "world");
        world.is_open = true;
        view.insert(world);
        Self {
            view,
            runs_commands: true,
        }
    }

    fn world(&self) -> &World {
        self.view.worlds().next().unwrap()
    }

    /// Does what the function does, without a server.
    fn change(&mut self, changes: Vec<Change>) -> Result<u32, Fault> {
        let say = |message: &Message| message.render(&|key| Some(key.to_owned()));
        let reader = Reader {
            view: &self.view,
            world: self.world(),
            id: ID,
            identity: &Nobody,
            runs_commands: self.runs_commands,
            say: &say,
        };
        let wish = reader.read(changes)?;
        let key = self.world().key;
        let regions = &mut self.view.world_mut(key).unwrap().regions;
        match make(regions, &wish, ("world", ID)) {
            Ok(changed) => Ok(changed),
            Err(Stopped::Same) => Ok(0),
            Err(Stopped::Failed(failed)) => Err(refused(failed, &wish.changes).into()),
            Err(Stopped::Seen(now)) => {
                let now = Values::of(&now, "world", ID);
                Err(conflict(&now, &wish.expected, |_, _| None).into())
            }
        }
    }

    fn region(&self, name: &str) -> Region {
        let which = Which::of(ID, name).with_versions();
        list::one(self.world(), &which).unwrap()
    }

    fn list(&self, wanted: &List) -> Vec<String> {
        let page = list::some(self.world(), &Nobody, wanted).unwrap();
        page.entries.into_iter().map(|region| region.name).collect()
    }
}

fn block(x: i32) -> BlockPos {
    BlockPos { x, y: 60, z: 0 }
}

fn area(from: i32, to: i32) -> Shape {
    let corners = [block(from), block(to)];
    let world = ID.to_owned();
    Shape::Cuboid { world, corners }
}

fn no(result: Result<impl std::fmt::Debug, Fault>) -> Refused {
    match result.unwrap_err() {
        Fault::Refused(refused) => refused,
        fault => panic!("{fault}"),
    }
}

/// The reason, which change it is about, and the field `more`.
fn reason(refused: &Refused, more: &str) -> (String, Option<u32>, Option<String>) {
    let reason = refused.reason.word().to_owned();
    (reason, refused.get("index"), refused.get(more))
}

fn is_wrong(result: Result<impl std::fmt::Debug, Fault>, field: &str) {
    let fault = result.unwrap_err().to_string();
    assert!(fault.contains(&format!("the field {field}: ")), "{fault}");
}

#[test]
fn a_region_comes_back_as_it_was_sent() {
    let mut town = Town::new();
    let shop = Change::make("Shop")
        .area(area(9, 0))
        .priority(3)
        .parent("mall")
        .flag("greeting", "Hi\\nyou")
        .flag("chest-access", "allow")
        .group("chest-access", "members")
        .add_owner(Uuid::from_u128(1))
        .add_member(Person::Name("Kim".to_owned()))
        .add_member(Person::Group("vip".to_owned()));
    // The child first: parents count at the end.
    assert_eq!(
        town.change(vec![shop.clone(), Change::make("mall")])
            .unwrap(),
        2
    );
    let told = town.region("shop");
    assert_eq!((told.name.as_str(), told.priority), ("Shop", 3));
    assert_eq!(
        told.area.unwrap().to_string(),
        "cuboid minecraft:overworld 0,60,0 9,60,0"
    );
    assert_eq!(told.parent.as_deref(), Some("mall"));
    assert_eq!(told.owners, [Person::Player(Uuid::from_u128(1))]);
    let people = [
        Person::Name("kim".to_owned()),
        Person::Group("vip".to_owned()),
    ];
    assert_eq!(told.members, people);
    assert_eq!(
        (told.flags["greeting"].as_str(), told.flags.len()),
        ("Hi\nyou", 2)
    );
    assert_eq!(
        (told.groups["chest-access"].as_str(), told.groups.len()),
        ("members", 1)
    );
    // Once more is no change at all.
    let again = shop.if_exists(IfExists::Replace);
    assert_eq!(town.change(vec![again]).unwrap(), 0);

    let less = Change::set("shop").no_flag("greeting").no_parent();
    let less = less.remove_member(Person::Group("VIP".to_owned()));
    let mut nowhere = Change::set("shop");
    nowhere.area = Some(None);
    assert_eq!(town.change(vec![less, nowhere]).unwrap(), 1);
    let told = town.region("shop");
    assert!(told.area.is_none() && told.parent.is_none());
    assert_eq!(
        (told.flags.len(), told.members.len(), told.priority),
        (1, 1, 3)
    );
}

#[test]
fn all_changes_count_or_none() {
    let mut town = Town::new();
    let many = |bad: Change| {
        let rooms =
            (0..999).map(|room| Change::make(format!("room-{room}")).area(area(room, room)));
        let mut many: Vec<_> = rooms.collect();
        many.insert(499, bad);
        many
    };
    let refusal = no(town.change(many(Change::set("nobody"))));
    assert_eq!(
        reason(&refusal, "what"),
        (
            "not-found".to_owned(),
            Some(499),
            Some("region nobody".to_owned())
        )
    );
    assert!(town.world().regions.is_empty());
    assert_eq!(town.change(many(Change::make("hotel"))).unwrap(), 1000);
    let mut more = many(Change::make("other"));
    more.push(Change::make("one-more"));
    let refusal = no(town.change(more));
    assert_eq!(
        (refusal.reason.word(), refusal.get::<u32>("limit")),
        ("limit", Some(1000))
    );
}

#[test]
fn a_refusal_says_why() {
    let mut town = Town::new();
    let inn = Change::make("inn").area(area(0, 9));
    let room = Change::make("room").area(area(0, 1)).parent("inn");
    town.change(vec![inn.clone(), room]).unwrap();
    let mut check = |change: Change, word: &str, more: &str, value: Option<&str>| {
        let refusal = no(town.change(vec![change]));
        let expected = (word.to_owned(), Some(0), value.map(str::to_owned));
        assert_eq!(reason(&refusal, more), expected, "{refusal}");
    };
    check(inn, "exists", "", None);
    check(Change::remove("inn"), "has-children", "", None);
    check(Change::set("inn").parent("room"), "circle", "", None);
    check(
        Change::set("inn").parent("away"),
        "not-found",
        "what",
        Some("region away"),
    );
    check(Change::make("__global__"), "global", "", None);
    check(
        Change::set("__global__").area(area(0, 1)),
        "global",
        "",
        None,
    );
    check(
        Change::set("inn").flag("no-such", "x"),
        "not-found",
        "what",
        Some("flag no-such"),
    );
    for (change, field) in [
        (Change::make("an inn"), "name"),
        (Change::set("inn").parent("a b"), "parent"),
        (Change::set("inn").flag("pvp", "perhaps"), "flags.pvp"),
        (Change::set("inn").group("pvp", "friends"), "groups.pvp"),
        (
            Change::set("inn").group("nonplayer-protection-domains", "all"),
            "groups.nonplayer-protection-domains",
        ),
    ] {
        check(change, "unreadable", "field", Some(field));
    }
    let crowd = (0..=soulguard_core::region::MAX_PEOPLE).map(|who| who as u128 + 1);
    let mut crowded = Change::set("inn");
    crowded.owners = Some(
        crowd
            .map(|who| Person::Player(Uuid::from_u128(who)))
            .collect(),
    );
    check(crowded, "limit", "", None);

    let everybody = (0..soulguard_core::region::MAX_PEOPLE).map(|who| who as u128 + 1);
    let mut full = Change::set("room");
    let everybody = everybody.map(|who| Person::Player(Uuid::from_u128(who)));
    full.members = Some(everybody.collect());
    let mut global = Change::set("room").parent("__global__");
    for (change, field) in [
        (Change::make("inn"), "name"),
        (Change::set("nobody"), "name"),
        (Change::remove("inn"), "children"),
        (Change::set("inn").parent("room"), "parent"),
        (Change::set("inn").parent("away"), "parent"),
        (std::mem::replace(&mut global, full), "parent"),
        (Change::make("__global__"), "name"),
        (Change::set("__global__").area(area(0, 1)), "area"),
        (Change::set("inn").no_flag("no-such"), "flags.no-such"),
        (Change::set("inn").group("no-such", "all"), "groups.no-such"),
        (global.add_member(Uuid::from_u128(0)), "add-members"),
    ] {
        let refusal = no(town.change(vec![Change::set("inn"), change]));
        let (_, index, named) = reason(&refusal, "field");
        assert_eq!(
            (index, named.as_deref()),
            (Some(1), Some(field)),
            "{refusal}"
        );
    }

    let gone = Change::remove("inn").children(Children::Keep);
    assert_eq!(town.change(vec![gone]).unwrap(), 2);
    assert!(town.region("room").parent.is_none());
}

#[test]
fn what_makes_no_sense_is_a_mistake() {
    let mut town = Town::new();
    town.change(vec![Change::make("inn")]).unwrap();
    let mut check = |change: Change, field: &str| {
        let changes = vec![Change::set("inn"), change];
        is_wrong(town.change(changes), &format!("changes[1].{field}"));
    };
    check(Change::remove("inn").priority(1), "priority");
    check(Change::set("inn").children(Children::Keep), "children");
    check(Change::set("inn").if_exists(IfExists::Keep), "if-exists");
    let elsewhere = Shape::Cuboid {
        world: "minecraft:the_nether".to_owned(),
        corners: [block(0); 2],
    };
    check(Change::set("inn").area(elsewhere), "area");
    let nameless = Person::Name("a\nb".to_owned());
    check(Change::set("inn").add_member(nameless), "add-members[0]");
}

#[test]
fn a_sandbox_sets_no_flag_that_runs_commands() {
    let mut town = Town::new();
    let trap = Change::make("trap").flag("console-command-on-entry", "op %username%");
    town.runs_commands = false;
    let refusal = no(town.change(vec![trap.clone()]));
    assert_eq!(refusal.reason.word(), "off");
    // Taking it away harms nobody.
    let harmless = Change::make("inn").no_flag("console-command-on-entry");
    assert_eq!(town.change(vec![harmless]).unwrap(), 1);
    town.runs_commands = true;
    assert_eq!(town.change(vec![trap]).unwrap(), 1);
}

#[test]
fn a_place_has_regions_and_flags() {
    let mut town = Town::new();
    let changes = vec![
        Change::make("town").area(area(0, 99)).flag("pvp", "deny"),
        Change::make("arena")
            .area(area(10, 19))
            .priority(5)
            .flag("pvp", "allow"),
        Change::make("alley").area(area(10, 19)).priority(5),
        Change::set("__global__").flag("tnt", "deny"),
    ];
    town.change(changes).unwrap();
    let asked = |at: Option<BlockPos>, places: Option<Vec<BlockPos>>| At {
        world: ID.to_owned(),
        at,
        places,
    };
    let ask = |asked: &At| ask::regions_at(town.world(), asked);
    let names = ask(&asked(Some(block(12)), None)).unwrap();
    assert_eq!(names.regions.unwrap(), ["alley", "arena", "town"]);
    let row = |length: i32| Some((0..length).map(block).collect());
    let names = ask(&asked(None, row(1000))).unwrap().places.unwrap();
    assert_eq!(names.iter().map(Vec::len).sum::<usize>(), 100 + 2 * 10);
    let refusal = no(ask(&asked(None, row(1001))));
    assert_eq!(refusal.get::<u32>("limit"), Some(1000));
    is_wrong(ask(&asked(None, None)), "at");
    is_wrong(ask(&asked(Some(block(0)), row(1))), "places");

    let flags = |names: &[&str], places: Option<Vec<BlockPos>>| {
        let asked = Flags {
            flags: names.iter().map(|&name| name.to_owned()).collect(),
            world: ID.to_owned(),
            at: places.is_none().then(|| block(12)),
            places,
            player: None,
        };
        ask::flags_at(town.world(), &Nobody, &asked)
    };
    let worth = flags(&["pvp", "tnt", "greeting", "build"], None)
        .unwrap()
        .flags
        .unwrap();
    let worth = ["pvp", "tnt", "greeting", "build"].map(|flag| worth[flag].as_deref());
    assert_eq!(worth, [Some("allow"), Some("deny"), None, Some("deny")]);
    let places = flags(&["pvp"], row(30)).unwrap().places.unwrap();
    let denied = places
        .iter()
        .filter(|flags| flags["pvp"].as_deref() == Some("deny"));
    assert_eq!(denied.count(), 20);
    assert_eq!(
        no(flags(&["pvpp"], None)).get::<String>("what").unwrap(),
        "flag pvpp"
    );
}

#[test]
fn flags_are_tested_for_somebody() {
    let mut town = Town::new();
    let chest = |region: Change| region.flag("chest-access", "allow");
    let shop = chest(Change::make("shop").area(area(0, 9)));
    let shop = shop.group("chest-access", "members");
    let shop = shop.add_member(Uuid::from_u128(1)).flag("tnt", "deny");
    town.change(vec![shop]).unwrap();

    let test = |flag: &str| Test {
        flags: vec![flag.to_owned()],
        world: ID.to_owned(),
        at: None,
        places: Some(vec![block(5), block(50)]),
        player: None,
        standing: None,
        from: None,
        otherwise: None,
    };
    let answer = |asked: &Test| ask::flags_test(town.world(), &Nobody, asked);
    let places = |asked: Test| answer(&asked).unwrap().places.unwrap();
    let chest = || test("chest-access");
    assert_eq!(places(chest()), [false, true]);
    for (player, inside) in [(1, true), (2, false)] {
        let player = Some(Uuid::from_u128(player));
        assert_eq!(places(Test { player, ..chest() }), [inside, true]);
    }
    let standing = Some(Standing::Member);
    assert_eq!(
        places(Test {
            standing,
            ..chest()
        }),
        [true, true]
    );
    for (from, inside) in [(6, true), (51, false)] {
        let from = Some(block(from));
        assert_eq!(places(Test { from, ..chest() }), [inside, true]);
    }
    assert_eq!(places(test("tnt")), [false, true]);
    let otherwise = Some(Otherwise::Deny);
    assert_eq!(
        places(Test {
            otherwise,
            ..test("tnt")
        }),
        [false, false]
    );
    let one = Test {
        at: Some(block(5)),
        places: None,
        ..chest()
    };
    assert_eq!(answer(&one).unwrap().allowed, Some(false));

    assert_eq!(reason(&no(answer(&test("pvpp"))), "limit").0, "not-found");
    let many = Test {
        places: Some(vec![block(0); 1001]),
        ..chest()
    };
    assert_eq!(reason(&no(answer(&many)), "limit").0, "limit");
    is_wrong(answer(&test("greeting")), "flags[0]");
    let two = Test {
        player: Some(Uuid::from_u128(1)),
        from: Some(block(1)),
        ..chest()
    };
    is_wrong(answer(&two), "from");
}

#[test]
fn an_answer_that_is_too_large_says_what_fits() {
    let mut town = Town::new();
    let long = "x".repeat(20_000);
    town.change(vec![
        Change::make("inn").area(area(0, 99)).flag("greeting", long),
    ])
    .unwrap();
    let asked = |count: i32| Flags {
        flags: vec!["greeting".to_owned()],
        world: ID.to_owned(),
        at: None,
        places: Some((0..count).map(block).collect()),
        player: None,
    };
    let ask = |count| ask::flags_at(town.world(), &Nobody, &asked(count));
    let fits = no(ask(100)).get::<i32>("limit").unwrap();
    assert!((20..30).contains(&fits), "{fits}");
    assert_eq!(
        ask(fits).unwrap().places.unwrap().len(),
        usize::try_from(fits).unwrap()
    );
}

#[test]
fn lists_have_what_was_asked_for() {
    let mut town = Town::new();
    let rooms = (0..250).map(|room| {
        let one = Change::make(format!("room-{room:03}"))
            .area(area(room, room))
            .parent("hotel");
        one.flag("pvp", "deny").priority(2)
    });
    let owner = Uuid::from_u128(7);
    let hotel = Change::make("hotel").add_owner(owner);
    town.change(rooms.chain([hotel]).collect()).unwrap();
    let all = List::of(ID);
    let first = list::some(town.world(), &Nobody, &all).unwrap();
    assert_eq!(
        (first.entries.len(), first.next.as_deref()),
        (100, Some("room-098"))
    );

    // The region named by `next` can go meanwhile.
    town.change(vec![Change::remove("room-098")]).unwrap();
    let rest = List {
        after: first.next,
        count: 1000,
        ..all.clone()
    };
    let rest = town.list(&rest);
    assert_eq!((rest.len(), rest[0].as_str()), (151, "room-099"));

    let near = List {
        area: Some(area(3, 5)),
        ..all.clone()
    };
    assert_eq!(town.list(&near), ["room-003", "room-004", "room-005"]);
    // Through their parent as well.
    let own = List {
        owner: Some(owner),
        count: 1000,
        ..all.clone()
    };
    assert_eq!(town.list(&own).len(), 250);
    let strange = List {
        member: Some(Uuid::from_u128(8)),
        ..all.clone()
    };
    assert_eq!(town.list(&strange), [""; 0]);

    let only = List {
        only: Some(vec![Part::Flags]),
        after: Some("room-000".to_owned()),
        count: 1,
        ..all.clone()
    };
    let only = list::some(town.world(), &Nobody, &only).unwrap();
    let room = &only.entries[0];
    assert_eq!((room.priority, room.flags.len()), (0, 1));
    assert!(room.area.is_none() && room.parent.is_none());
    for (list, field) in [
        (
            List {
                count: 0,
                ..all.clone()
            },
            "count",
        ),
        (
            List {
                count: 1001,
                ..all.clone()
            },
            "count",
        ),
        (
            List {
                after: Some("a b".to_owned()),
                ..all
            },
            "after",
        ),
    ] {
        is_wrong(list::some(town.world(), &Nobody, &list), field);
    }
}

#[test]
fn a_polygon_can_have_many_corners() {
    let mut town = Town::new();
    // A comb: up on even places, down on odd ones, and back along the bottom.
    let mut corners: Vec<_> = (0..4094).map(|x| [x, 10 + 10 * (x % 2)]).collect();
    corners.extend([[4093, 0], [0, 0]]);
    let comb = Shape::Polygon {
        world: ID.to_owned(),
        heights: [70, 60],
        corners: corners.clone(),
    };
    town.change(vec![Change::make("comb").area(comb)]).unwrap();
    match town.region("comb").area.unwrap() {
        Shape::Polygon {
            corners: told,
            heights,
            ..
        } => {
            assert_eq!((told, heights), (corners, [60, 70]));
        }
        other => panic!("{other}"),
    }
    let at = |z| BlockPos { x: 2001, y: 65, z };
    let asked = At {
        world: ID.to_owned(),
        at: None,
        places: Some(vec![at(5), at(25)]),
    };
    let names = ask::regions_at(town.world(), &asked)
        .unwrap()
        .places
        .unwrap();
    assert_eq!((names[0].len(), names[1].len()), (1, 0));
}

#[test]
fn a_place_is_told_as_it_is_read() {
    let mut town = Town::new();
    let place = Change::make("inn").flag("teleport", "5,60,7,90,0");
    town.change(vec![place]).unwrap();
    let told = town.region("inn").flags["teleport"].clone();
    let again = Change::set("inn").flag("teleport", told);
    assert_eq!(town.change(vec![again]).unwrap(), 0);
}

/// All tests share the flags. Whoever adds some while others look at all of them holds this.
pub static ADDS_FLAGS: Mutex<()> = Mutex::new(());

#[test]
fn flags_of_two_plugins_come_and_come_back() {
    // They stay for the tests after this one, so without words, which the pages would have to know.
    const TAX: Flag<i32> = Flag::new("town-tax", "").default("5");
    const DUEL: Flag<State> = Flag::new("town-duel", "");
    let _alone = ADDS_FLAGS.lock();
    let taxes = NewFlags {
        flags: vec![TAX.describe(), DUEL.describe()],
    };
    let (new, refused) = flags::take_in("taxes", &taxes);
    let names: Vec<_> = new.iter().map(soulguard_core::flag::Flag::name).collect();
    assert_eq!((names, refused.len()), (vec!["town-tax", "town-duel"], 0));

    let mut town = Town::new();
    let inn = Change::make("inn").flag("town-tax", "7");
    town.change(vec![inn.flag("town-duel", "deny")]).unwrap();
    assert_eq!(town.region("inn").flags["town-tax"], "7");

    // One is shared, one belongs to somebody else, one is ours, and one is of a kind to come.
    let mut other = vec![
        TAX.describe(),
        Flag::<String>::new("town-duel", "").describe(),
        Flag::<State>::new("pvp", "").describe(),
        DUEL.describe(),
        Flag::<bool>::new("town-gate", "").describe(),
    ];
    other[3].kind = "weekday".into();
    let (new, refused) = flags::take_in("fights", &NewFlags { flags: other });
    assert_eq!(new.iter().count(), 1);
    let why = [
        "town-duel in vain: taxes has a flag with this name already, of the kind state",
        "pvp in vain: SoulGuard has",
        "town-duel in vain: the kinds are state, ",
    ];
    assert_eq!(refused.len(), why.len());
    for (line, why) in refused.iter().zip(why) {
        assert!(
            line.starts_with(&format!("fights adds the flag {why}")),
            "{line}"
        );
    }
    // The plugin was loaded anew.
    let (new, refused) = flags::take_in("taxes", &taxes);
    assert!(new.is_empty() && refused.is_empty());
}

#[test]
fn nobody_overwrites_what_they_have_not_seen() {
    let mut town = Town::new();
    let inn = Change::make("inn").area(area(0, 9)).flag("pvp", "allow");
    town.change(vec![inn, Change::make("mall")]).unwrap();
    // Two callers read the region, and both change the same flag.
    let seen = town.region("inn");
    let set = |value: &str| Change::set("inn").flag("pvp", value);
    let pvp = || seen.version("flags.pvp");
    town.change(vec![set("deny").expect("flags.pvp", pvp())])
        .unwrap();
    let late = Change::set("mall").priority(4);
    let refusal = no(town.change(vec![late, set("allow").expect("flags.pvp", pvp())]));
    assert_eq!(refusal.reason.word(), "conflict");
    let (_, index, field) = reason(&refusal, "field");
    assert_eq!((index, field.as_deref()), (Some(1), Some("flags.pvp")));
    let [conflict] = &refusal.conflicts()[..] else {
        panic!("{refusal:?}");
    };
    assert_eq!(conflict.value, Some("deny".into()));
    assert_eq!(conflict.version, town.region("inn").version("flags.pvp"));
    // Nothing of the call counts.
    assert_eq!(town.region("mall").priority, 0);

    // Another flag of the same region is no conflict, also one that was not there.
    let other = Change::set("inn").flag("tnt", "deny");
    let other = other.expect("flags.tnt", seen.version("flags.tnt"));
    assert_eq!(town.change(vec![other]).unwrap(), 1);
    // Whoever removes the region has not seen that flag.
    let gone = |seen: &Region| {
        let mut gone = Change::remove("inn");
        gone.expects.clone_from(&seen.versions);
        gone
    };
    let refusal = no(town.change(vec![gone(&seen)]));
    let names: Vec<_> = refusal
        .conflicts()
        .into_iter()
        .map(|one| one.field)
        .collect();
    assert_eq!(names, ["flags", "flags.pvp"]);
    assert_eq!(town.change(vec![gone(&town.region("inn"))]).unwrap(), 1);

    // It is gone, which is a conflict as well and not a mistake.
    let refusal = no(town.change(vec![
        set("deny").expect("priority", seen.version("priority")),
    ]));
    let conflict = &refusal.conflicts()[0];
    assert_eq!(
        (&conflict.value, &conflict.version),
        (&None, &Version::none())
    );
    let wrong = Change::set("mall").expect("colour", Version::none());
    is_wrong(town.change(vec![wrong]), "changes[0].expects.colour");
}

#[test]
fn versions_say_what_is_on_the_disk() {
    let mut town = Town::new();
    town.change(vec![Change::make("inn").flag("pvp", "allow")])
        .unwrap();
    let in_file = town.world().regions.clone();
    let first = town.region("inn").versions;
    town.change(vec![Change::set("inn").flag("pvp", "deny")])
        .unwrap();
    let second = town.region("inn").versions;
    let ask = |town: &Town, versions: &Versions, problem: Option<&str>| {
        let written = Written {
            regions: in_file.clone(),
            problem: problem.map(Into::into),
            why: None,
        };
        let seen = |name: &str, versions: &Versions| Seen {
            name: name.to_owned(),
            versions: versions.clone(),
        };
        let gone = Versions::from([("priority".to_owned(), Version::none())]);
        let asked = [seen("inn", versions), seen("gone", &gone)];
        let kept = saved::are_saved(list::values(town.world(), ID), written, &asked).unwrap();
        assert_eq!(kept.regions[1], Stored::Saved);
        (kept.all, kept.text, kept.regions[0].clone())
    };
    assert_eq!(ask(&town, &second, None), (false, None, Stored::Waiting));
    let full = Some("the disk is full");
    assert_eq!(
        ask(&town, &second, full),
        (false, full.map(str::to_owned), Stored::Failed)
    );
    assert_eq!(ask(&town, &first, None).2, Stored::Different);
    // The server was killed before it could write, and has read the file again.
    let key = town.world().key;
    town.view.world_mut(key).unwrap().regions = in_file.clone();
    assert_eq!(ask(&town, &second, None), (true, None, Stored::Different));
    assert_eq!(ask(&town, &first, None).2, Stored::Saved);
}
