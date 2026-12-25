use std::sync::Arc;

use soulkit::testing::Rng;
use soulkit_protect::catalog::{Harm, Kind};
use soulkit_protect::testing::{
    ANNA, BEN, BLOCKS, FIGHTING, MACHINES, NATURE, Situation, USING, answers,
};
use soulkit_protect::{Being, Blast, BlockState, Mob, Origin, Subject, Thing, What, ask};

use super::*;
use crate::decide::{Nobody, Why};
use crate::flag::{self, Default, Entries, Flag, Group, Standing, State, Value};
use crate::outside::Worth;
use crate::region::{Person, Region, RegionId, Shape};
use crate::rule::movement::At;
use crate::rule::{Otherwise, items};
use crate::set::{RegionNo, RegionSet};
use crate::settings::{Blocks, Order, Settings, Soaked};
use crate::types::{
    self,
    testing::{being, block, find},
};
use crate::view::WorldKey;

mod wind;

const KIM: u128 = 3;
const LEE: u128 = 4;

fn id(text: &str) -> RegionId {
    RegionId::parse(text).unwrap()
}

/// All places of the tests lie in one row.
fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 64, 5)
}

fn world(regions: RegionSet) -> World {
    let key = WorldKey {
        index: 0,
        generation: 0,
    };
    let mut world = World::closed(key, "world");
    world.regions = regions;
    world.is_open = true;
    world
}

/// With `use-max-priority-association` on or off.
fn settings(use_max_priority_association: bool) -> Arc<Settings> {
    let mut settings = Settings::default();
    settings.protection.use_max_priority_association = use_max_priority_association;
    Arc::new(settings)
}

/// Regions written in a few words: `name 0..15`, then what they have: `p5` a priority, `<town` a
/// parent, `+3` a member, `*3` an owner, `flag=allow` or `flag=deny:group` a flag, `domain=a` a
/// name they share.
fn regions(lines: &[&str]) -> RegionSet {
    let read = |line: &&str| {
        let mut words = line.split(' ');
        let name = id(words.next().unwrap());
        let mut region = Region::new(name, Shape::Nowhere);
        let mut parent = None;
        for word in words.filter(|word| !word.is_empty()) {
            if let Some((from, to)) = word.split_once("..") {
                let [from, to] = [from, to].map(|x| x.parse().unwrap());
                let corners = [BlockPos::new(from, 0, 0), BlockPos::new(to, 99, 15)];
                region.shape = Shape::Box(BlockBox::new(corners[0], corners[1]));
            } else if let Some(name) = word.strip_prefix('<') {
                parent = Some(id(name));
            } else if let Some(who) = word.strip_prefix('+') {
                region
                    .members
                    .add(Person::Player(who.parse().unwrap()))
                    .unwrap();
            } else if let Some(who) = word.strip_prefix('*') {
                region
                    .owners
                    .add(Person::Player(who.parse().unwrap()))
                    .unwrap();
            } else if let Some(names) = word.strip_prefix("domain=") {
                let flag = flag::NONPLAYER_PROTECTION_DOMAINS;
                let names = Value::parse(flag.kind(), names, "").unwrap();
                assert!(region.flags.set(flag, names));
            } else if let Some((name, value)) = word.split_once('=') {
                let flag = Flag::find(name).unwrap();
                let (value, group) = value.split_once(':').unwrap_or((value, ""));
                let value = Value::parse(flag.kind(), value, "").unwrap();
                assert!(region.flags.set(flag, value));
                assert!(group.is_empty() || region.flags.set_group(flag, Group::find(group)));
            } else {
                region.priority = word.strip_prefix('p').unwrap().parse().unwrap();
            }
        }
        (region, parent)
    };
    let (set, problems) = RegionSet::build(lines.iter().map(read));
    assert_eq!(problems, []);
    set
}

/// Whether somebody may do something, asked in both ways and with the explanation.
fn may(world: &World, action: Action, who: Subject, place: i32) -> bool {
    let ground = Protection::new(world, &Nobody);
    let mut case = Case::new(action, What::Nothing);
    if let Subject::Place(from) = who {
        case.from = Some(from);
    }
    let answer = ask::all(&ground, &mut case, &[at(place)], || who);
    case.subject = who;
    let mut stays = 0;
    let sifted = ask::each(&ground, &mut case, &[at(place)], || who, |_| stays += 1);
    assert_eq!(answer.is_ok(), sifted.is_ok() && stays == 0);
    assert_eq!(answer, ground.explain(&case, at(place)).1);
    answer.is_ok()
}

const BREAK: Action = Action::Break;
const PLACE: Action = Action::Place;
const PUSH: Action = Action::PushBlock;

fn player(uuid: u128) -> Subject {
    Subject::Player(uuid)
}

fn thing(x: i32) -> Subject {
    Subject::Place(at(x))
}

/// The table of section 4.7 of the specification. Actions whose flags no rule asks yet are tried
/// through the value of the flag.
#[test]
fn the_examples_of_the_specification() {
    let state = |world: &World, name: &str, who, place| {
        let acting = Acting::new(who, world, &Nobody);
        Here::new(world, at(place)).state(Flag::find(name).unwrap(), &acting)
    };

    let town = world(regions(&["town 0..15"]));
    assert!(!may(&town, BREAK, player(KIM), 5));
    assert!(may(&town, PUSH, thing(4), 5));
    assert!(!may(&town, PUSH, thing(-1), 0));

    let overlap = world(regions(&["town 0..15", "market 10..25 +3"]));
    assert!(!may(&overlap, BREAK, player(KIM), 12) && may(&overlap, BREAK, player(KIM), 20));
    let above = world(regions(&["town 0..15", "market 10..25 +3 p10"]));
    assert!(may(&above, BREAK, player(KIM), 12));
    let child = world(regions(&["town 0..15 +4", "market 5..10 +3 <town"]));
    assert!(may(&child, BREAK, player(KIM), 7) && may(&child, BREAK, player(LEE), 7));
    assert!(!may(&child, BREAK, player(KIM), 3));
    let covered = world(regions(&["town 0..15 p5", "market 5..10 +3 <town"]));
    assert!(!may(&covered, BREAK, player(KIM), 7));

    let afar = world(regions(&["template p5", "plot 0..15 *3 <template"]));
    assert!(!may(&afar, BREAK, player(KIM), 7) && !may(&afar, PUSH, thing(6), 7));
    let breaking = world(regions(&[
        "template p5 block-break=allow:members",
        "plot 0..15 *3 <template",
    ]));
    assert!(may(&breaking, BREAK, player(KIM), 7) && !may(&breaking, PLACE, player(KIM), 7));
    let open = world(regions(&[
        "template *4",
        "plot 0..15 *3 <template passthrough=allow",
    ]));
    assert!(!may(&open, BREAK, player(KIM), 7) && may(&open, BREAK, player(LEE), 7));
    let twins = world(regions(&[
        "template use=deny:nonmembers",
        "east 0..15 +3 <template",
        "west 0..15 p-1 <template",
    ]));
    assert_eq!(state(&twins, "use", player(KIM), 7), Some(State::Deny));

    let apart = world(regions(&[
        "town 0..15 pvp=deny:nonmembers",
        "market 5..10 p1 +3",
    ]));
    assert_eq!(state(&apart, "pvp", player(KIM), 7), Some(State::Deny));
    let inside = world(regions(&[
        "town 0..15 pvp=deny:nonmembers",
        "market 5..10 p1 +3 <town",
    ]));
    assert_eq!(state(&inside, "pvp", player(KIM), 7), None);
    assert_eq!(state(&inside, "pvp", player(LEE), 7), Some(State::Deny));

    let event = world(regions(&[
        "town 0..15 +4",
        "event 5..10 p10 passthrough=allow pvp=allow",
    ]));
    assert_eq!(state(&event, "pvp", player(KIM), 7), Some(State::Allow));
    assert!(!may(&event, BREAK, player(KIM), 7) && may(&event, BREAK, player(LEE), 7));

    let public = world(regions(&["town 0..15 build=deny block-break=allow +3"]));
    assert!(may(&public, BREAK, player(LEE), 5) && !may(&public, PLACE, player(KIM), 5));
    assert!(!may(&public, PUSH, thing(4), 5));

    let doors = world(regions(&["town 0..15 use=allow", "plot 5..10 p10"]));
    assert_eq!(state(&doors, "use", player(KIM), 7), Some(State::Allow));

    let wild = world(regions(&["__global__ passthrough=deny", "town 0..15"]));
    assert!(!may(&wild, PUSH, thing(14), 16) && may(&wild, PUSH, thing(20), 21));

    let mall = world(regions(&[
        "mall 0..15 use=deny",
        "template use=allow <mall",
        "plot 5..10 <template",
    ]));
    assert_eq!(state(&mall, "use", player(KIM), 7), Some(State::Allow));
    assert_eq!(state(&mall, "use", player(KIM), 3), Some(State::Deny));
}

#[test]
fn the_region_for_the_whole_world_ranks_below_all_others() {
    let town = "town 0..15 p-5 +3";
    let open = world(regions(&["__global__ build=allow", town]));
    assert!(may(&open, BREAK, player(LEE), 20) && !may(&open, BREAK, player(LEE), 5));
    let shut = world(regions(&["__global__ build=deny", town]));
    assert!(!may(&shut, BREAK, player(KIM), 20) && may(&shut, BREAK, player(KIM), 5));
    assert!(!may(&shut, PUSH, thing(20), 21));
    let people = world(regions(&["__global__ +4", town]));
    assert!(!may(&people, BREAK, player(KIM), 20) && may(&people, BREAK, player(LEE), 20));
    let told = world(regions(&["__global__ +4 passthrough=allow", town]));
    assert!(may(&told, BREAK, player(KIM), 20));
    let breaking = world(regions(&["__global__ block-break=allow", town]));
    assert!(may(&breaking, BREAK, player(LEE), 5) && !may(&breaking, PLACE, player(LEE), 5));
}

#[test]
fn things_work_together_across_a_border_with_a_common_name() {
    let apart = ["a 0..9", "b 10..19"];
    assert!(!may(&world(regions(&apart)), PUSH, thing(9), 10));
    let joined = world(regions(&["a 0..9 domain=x,y", "b 10..19 domain=y"]));
    assert!(may(&joined, PUSH, thing(9), 10) && may(&joined, PUSH, thing(10), 9));
    let outwards = world(regions(&[
        "a 0..9 domain=x",
        "__global__ domain=x passthrough=deny",
    ]));
    assert!(may(&outwards, PUSH, thing(9), 10) && !may(&outwards, PUSH, thing(10), 9));
}

#[test]
fn a_place_belongs_only_to_its_highest_regions_if_that_is_set() {
    let mut town = world(regions(&["town 0..15", "plot 5..10 p1"]));
    assert!(may(&town, PUSH, thing(10), 11));
    town.settings = settings(true);
    assert!(!may(&town, PUSH, thing(10), 11) && may(&town, PUSH, thing(9), 10));
}

#[test]
fn a_flag_where_an_action_begins_counts_for_all_of_it() {
    let still = world(regions(&["a 0..9 pistons=deny", "b 10..19"]));
    assert!(!may(&still, PUSH, thing(5), 25) && !may(&still, PUSH, thing(15), 5));
    assert!(may(&still, PUSH, thing(15), 16));

    let ground = Protection::new(&still, &Nobody);
    let quiet = world(regions(&["a 0..9 other-explosion=deny", "b 10..19"]));
    let mut stay = Vec::new();
    let mut explode = |world: &World, blast: Blast, from: i32| {
        let mut case = Case::new(Action::Explode(blast), What::Nothing).from(at(from));
        let ground = Protection::new(world, &Nobody);
        stay.clear();
        let places = [at(9), at(10), at(25)];
        let answer = ask::each(
            &ground,
            &mut case,
            &places,
            || thing(from),
            |i| stay.push(i),
        );
        (answer.is_ok(), stay.clone())
    };
    // The rest of the explosion happens.
    assert_eq!(explode(&quiet, Blast::Other, 5), (true, vec![0, 1, 2]));
    // A flag at one block keeps all of them, being no member does not.
    assert_eq!(explode(&quiet, Blast::Other, 12), (true, vec![0, 1, 2]));
    assert_eq!(explode(&still, Blast::Other, 5), (true, vec![1]));
    let mut quiet = world(regions(&["a 0..9 tnt=deny", "b 10..19"]));
    assert_eq!(explode(&quiet, Blast::Tnt, 5), (true, vec![0, 1]));
    assert_eq!(explode(&quiet, Blast::Tnt, 12), (true, vec![0]));
    assert_eq!(explode(&quiet, Blast::WindCharge, 25), (true, vec![0, 1]));
    let mut settings = Settings::default();
    settings.strict.explosions = true;
    quiet.settings = Arc::new(settings);
    assert!(!explode(&quiet, Blast::Tnt, 5).0);
    assert_eq!(explode(&quiet, Blast::Tnt, 12), (true, vec![0]));
    assert!(
        ground
            .spot(Action::Explode(Blast::Other), BlockBox::new(at(30), at(31)))
            .is_none()
    );
}

#[test]
fn a_closed_world_refuses_everything() {
    let mut closed = world(regions(&["town 0..15 +3"]));
    closed.is_open = false;
    let ground = Protection::new(&closed, &Nobody);
    let mut case = Case::new(BREAK, What::Nothing);
    let answer = ask::all(&ground, &mut case, &[at(500)], || player(KIM));
    assert_eq!(answer, Err(Why::Closed));
}

#[test]
fn a_text_for_refusals_comes_from_the_place_that_refuses() {
    let mut world = world(regions(&[
        "a 0..4 deny-message=quiet",
        "b 5..9 +3 deny-message=hello",
        "c 10..14",
    ]));
    let mut case = Case::new(BREAK, What::Nothing);
    case.subject = player(KIM);
    let text = |world: &World, places: &[i32]| {
        let places: Vec<_> = places.iter().copied().map(at).collect();
        let text = Protection::new(world, &Nobody).deny_message(&case, &places);
        text.map(str::to_owned)
    };
    // Kim is a member of `b`, so what it says is not meant.
    assert_eq!(text(&world, &[5, 4]).as_deref(), Some("quiet"));
    assert_eq!(text(&world, &[5, 10]), None);
    world.is_open = false;
    assert_eq!(text(&world, &[4]), None);
}

#[test]
fn the_explanation_names_every_step() {
    let town = world(regions(&[
        "town 0..15 block-break=allow:members",
        "event 5..10 p1 passthrough=allow",
        "__global__ block-place=deny",
    ]));
    let number = |name| town.regions.find(&id(name)).unwrap();
    let ground = Protection::new(&town, &Nobody);
    let explain = |action, place| {
        let mut case = Case::new(action, What::Nothing);
        case.subject = player(KIM);
        ground.explain(&case, at(place))
    };
    let steps = vec![
        Step::Unset(flag::BLOCK_BREAK),
        Step::Passthrough(number("event")),
        Step::NotMember(number("town")),
    ];
    let region = number("town");
    assert_eq!(explain(BREAK, 7), (steps, Err(Why::NotMember { region })));
    let steps = vec![Step::Unset(flag::BLOCK_BREAK), Step::Unprotected];
    assert_eq!(explain(BREAK, 20), (steps, Ok(())));
    let (flag, region) = (flag::BLOCK_PLACE, number("__global__"));
    let step = Step::Flag {
        flag,
        state: State::Deny,
        region,
        from: region,
    };
    assert_eq!(
        explain(PLACE, 20),
        (vec![step], Err(Why::Flag { flag, region }))
    );
}

#[test]
fn the_explanation_names_the_parent_that_decided_from_afar() {
    let world = world(regions(&[
        "template p5 block-place=deny",
        "plot 0..15 *3 <template passthrough=allow",
    ]));
    let [template, plot] = ["template", "plot"].map(|name| world.regions.find(&id(name)).unwrap());
    let ground = Protection::new(&world, &Nobody);
    let explain = |action| {
        let mut case = Case::new(action, What::Nothing);
        case.subject = player(KIM);
        ground.explain(&case, at(7))
    };
    let unset = Step::Unset(flag::BLOCK_BREAK);
    let refused = Err(Why::NotMember { region: template });
    let steps = vec![unset, Step::NotMember(template)];
    assert_eq!(explain(BREAK), (steps, refused));
    let (flag, region) = (flag::BLOCK_PLACE, template);
    let step = Step::Flag {
        flag,
        state: State::Deny,
        region,
        from: region,
    };
    assert_eq!(
        explain(PLACE),
        (vec![step], Err(Why::Flag { flag, region }))
    );

    let mut world = world;
    let lower = |region: &mut Region| region.priority = 0;
    world.regions.change(template, lower).unwrap();
    let case = Case::new(BREAK, What::Nothing);
    let (steps, answer) = Protection::new(&world, &Nobody).explain(&case, at(7));
    assert_eq!(answer, refused);
    assert_eq!(steps.len(), 3);
    assert!(steps.contains(&Step::Passthrough(plot)));
    assert_eq!(steps.last(), Some(&Step::NotMember(template)));
}

/// What the original answered where a region has a parent. The file says how to read it.
#[test]
fn parents_count_as_the_original_was_seen_to_count_them() {
    let mut seen = 0;
    let lines = include_str!("parents_seen.txt").lines();
    for line in lines.filter(|line| !line.starts_with('#')) {
        let mut words = line.split_whitespace();
        let [answers, places, priorities] = [(); 3].map(|()| words.next().unwrap());
        let mut child = "child 0..15 *1 +2".to_owned();
        let (mut above, mut parent_flags) = (" <parent", String::new());
        let mut others = Vec::new();
        for word in words.filter(|word| !word.is_empty()) {
            if let Some((who, flag)) = word.split_once(':') {
                let flags = match flag.strip_prefix("act=") {
                    Some(value) => format!(" block-break={value} block-place={value}"),
                    None => format!(" {flag}"),
                };
                match who {
                    "child" => child += &flags,
                    _ => parent_flags += &flags,
                }
            } else if let Some(priority) = word.strip_prefix("beside=") {
                others.push(format!("beside 0..15 p{priority} <parent"));
            } else if word == "between" {
                above = " <between";
                others.push("between <parent".to_owned());
            } else {
                assert_eq!(word, "alone");
                above = "";
            }
        }
        others.push(child + above);
        for (place, priority) in places
            .chars()
            .flat_map(|place| priorities.split(',').map(move |priority| (place, priority)))
        {
            let place = match place {
                'T' => "",
                'E' => " 50..60",
                _ => " 0..15",
            };
            let parent = format!("parent{place} p{priority} *3 +4{parent_flags}");
            let mut all = vec![parent.as_str()];
            all.extend(others.iter().map(String::as_str));
            let world = world(regions(&all));
            for (who, answer) in (1..).zip(answers.chars()) {
                for action in [BREAK, PLACE] {
                    let may = may(&world, action, player(who), 7);
                    assert_eq!(may, answer == 'y', "{action:?} by {who} in {all:?}");
                }
            }
            seen += 1;
        }
    }
    assert_eq!(seen, 540);
}

#[test]
fn texts_come_from_the_first_name_and_lists_from_all() {
    let world = world(regions(&[
        "b 0..15 greeting=B deny-spawn=cow",
        "a 0..15 greeting=A deny-spawn=pig,cow",
        "low 0..15 p-1 farewell=low greeting=low",
        "__global__ farewell=all time-lock=5",
    ]));
    let here = Here::new(&world, at(3));
    let nature = Acting::nature();
    let text = |flag| here.value(flag, &nature).map(ToString::to_string);
    assert_eq!(text(flag::GREETING).as_deref(), Some("A"));
    assert_eq!(text(flag::FAREWELL).as_deref(), Some("low"));
    assert_eq!(text(flag::TIME_LOCK).as_deref(), Some("5"));
    assert_eq!(text(flag::TELEPORT), None);
    let mut beings = std::collections::BTreeSet::new();
    assert!(here.list(flag::DENY_SPAWN, &nature, |being| {
        beings.insert(being.to_string());
    }));
    assert_eq!(
        beings.into_iter().collect::<Vec<_>>(),
        ["minecraft:cow", "minecraft:pig"]
    );
    assert!(!here.list(flag::BLOCKED_CMDS, &nature, |_| panic!("not set")));
    assert!(here.allows(flag::LEAF_DECAY, &nature) && !here.allows(flag::INVINCIBLE, &nature));
}

struct Staff;

impl Identity for Staff {
    fn is_named(&self, player: u128, name: &str) -> bool {
        player == KIM && name == "kim"
    }

    fn is_in_group(&self, player: u128, group: &str) -> bool {
        player == LEE && group == "staff"
    }
}

#[test]
fn names_and_groups_make_members() {
    let mut set = regions(&["town 0..15"]);
    let town = set.find(&id("town")).unwrap();
    set.change(town, |region| {
        region.members.add(Person::Name("Kim".into())).unwrap();
        region.owners.add(Person::Group("Staff".into())).unwrap();
    })
    .unwrap();
    let world = world(set);
    let standing = |uuid| {
        let acting = Acting::new(player(uuid), &world, &Staff);
        assert_eq!(
            acting.is_member(&world.regions, town),
            acting.standing(&world.regions, town) != Standing::Stranger
        );
        acting.standing(&world.regions, town)
    };
    assert_eq!(standing(KIM), Standing::Member);
    assert_eq!(standing(LEE), Standing::Owner);
    assert_eq!(standing(ANNA), Standing::Stranger);
}

/// The shared situations with a region for each player. The gap between them belongs to nobody,
/// so it is open to all.
#[test]
fn blocks() {
    let world = world(regions(&[
        &format!("anna 0..15 *{ANNA}"),
        &format!("ben 20..35 *{BEN}"),
    ]));
    let ben = world.regions.find(&id("ben")).unwrap();
    let anna = world.regions.find(&id("anna")).unwrap();
    let no = |region| format!("no: {:?}", Why::NotMember { region });
    let expected = [
        ("a player breaks a block at home", "yes".to_owned()),
        ("a player breaks a block next door", no(ben)),
        ("a player breaks a block in between", "yes".to_owned()),
        ("a player breaks a block far away", "yes".to_owned()),
        ("a player places a bed over the edge", "yes".to_owned()),
        ("a block breaks one at home", "yes".to_owned()),
        ("a block breaks one next door", no(ben)),
        ("nobody known breaks a block", no(anna)),
        ("a piston pushes at home", "yes".to_owned()),
        ("a piston pushes over the edge", "yes".to_owned()),
        ("a piston far away pushes", "yes".to_owned()),
        ("an explosion near the edge", "all but 0, 1".to_owned()),
        ("an explosion in between", "all but 0, 2".to_owned()),
    ];
    assert_eq!(answers(&Protection::new(&world, &Nobody), BLOCKS), expected);
}

#[test]
fn using() {
    let mut world = world(regions(&[
        &format!("anna 0..15 *{ANNA}"),
        &format!("ben 20..35 *{BEN}"),
    ]));
    let ben = world.regions.find(&id("ben")).unwrap();
    let no = format!("no: {:?}", Why::NotMember { region: ben });
    let expected = [
        ("a player opens a chest at home", "yes".to_owned()),
        ("a player opens a chest next door", no.clone()),
        ("a player opens a chest far away", "yes".to_owned()),
        (
            "a player opens a double chest over the edge",
            "yes".to_owned(),
        ),
        ("a player uses a crafting table next door", "yes".to_owned()),
        ("a player steps on a plate next door", no.clone()),
        ("a player presses a button next door", no.clone()),
        ("a player walks through a tripwire next door", no.clone()),
        ("a player sets off a sensor next door", no.clone()),
        (
            "a burning player goes out in powder snow next door",
            no.clone(),
        ),
        ("a player lights a candle next door", no.clone()),
        ("a player puts out a candle next door", no.clone()),
        ("a player lights a campfire next door", no.clone()),
        ("a player puts out a campfire next door", no.clone()),
        ("a player uses bone meal on wheat next door", no.clone()),
        ("a player uses bone meal on grass next door", no.clone()),
        ("a player tills next door", no.clone()),
        ("a player writes on a sign next door", no.clone()),
        ("a player dyes a sign next door", no.clone()),
        ("a player takes the book of a lectern next door", no.clone()),
        (
            "a player copies a chest with its contents next door",
            "yes".to_owned(),
        ),
        ("a player turns what is in a frame next door", no.clone()),
        ("a player breaks a frame next door", no.clone()),
        ("a player takes a lead off its knot next door", no.clone()),
        ("a player clicks an interaction next door", no.clone()),
        ("a player trades next door", "yes".to_owned()),
        ("a player mounts a horse next door", no.clone()),
        ("a player dresses an armour stand next door", no.clone()),
        ("a player places an armour stand next door", no.clone()),
        ("a player places a boat next door", no.clone()),
    ];
    assert_eq!(answers(&Protection::new(&world, &Nobody), USING), expected);

    // What nobody can forbid is not refused in a closed world either.
    world.is_open = false;
    let allowed = answers(&Protection::new(&world, &Nobody), USING);
    let allowed: Vec<_> = allowed
        .iter()
        .filter(|(_, answer)| answer == "yes")
        .collect();
    let names: Vec<_> = allowed.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "a player uses a crafting table next door",
            "a player copies a chest with its contents next door",
        ]
    );
}

#[test]
fn machines() {
    let world = world(regions(&[
        &format!("anna 0..15 *{ANNA}"),
        &format!("ben 20..35 *{BEN}"),
    ]));
    let [anna, ben] = ["anna", "ben"].map(|name| world.regions.find(&id(name)).unwrap());
    let no = |region| format!("no: {:?}", Why::NotMember { region });
    let refused = [
        ("a hopper takes from a chest next door", no(ben)),
        ("a hopper in between takes from a chest at home", no(anna)),
        ("a hopper minecart takes from a chest at home", no(anna)),
        ("a dispenser lights TNT next door", no(ben)),
        ("sand from in between lands at home", no(anna)),
        ("sand from nowhere lands at home", no(anna)),
        (
            "a tree that nobody fertilized grows to next door",
            "all but 3".to_owned(),
        ),
        (
            "bone meal lets grass grow over the edge",
            "all but 2".to_owned(),
        ),
        (
            "a dispenser lets grass grow over the edge",
            "all but 0, 2".to_owned(),
        ),
    ];
    let answers = answers(&Protection::new(&world, &Nobody), MACHINES);
    let answers: Vec<_> = answers
        .into_iter()
        .filter(|(_, answer)| answer != "yes")
        .collect();
    assert_eq!(answers, refused);
}

/// What of a table is refused.
fn refusals(world: &World, table: &[Situation]) -> Vec<(&'static str, String)> {
    let answers = answers(&Protection::new(world, &Nobody), table).into_iter();
    answers.filter(|(_, answer)| answer != "yes").collect()
}

#[test]
fn fighting() {
    let world = world(regions(&[
        &format!("anna 0..15 *{ANNA}"),
        &format!("ben 20..35 *{BEN}"),
    ]));
    let [anna, ben] = ["anna", "ben"].map(|name| world.regions.find(&id(name)).unwrap());
    let no = |region| format!("no: {:?}", Why::NotMember { region });
    assert_eq!(
        refusals(&world, FIGHTING),
        [
            ("a player hits another next door", no(ben)),
            ("a player hits an animal next door", no(ben)),
            ("a player hits a tame animal next door", no(ben)),
            ("a player hits a villager next door", no(ben)),
            ("a player hits an armour stand next door", no(ben)),
            ("a player hits an end crystal next door", no(ben)),
            ("a player hits a boat next door", no(ben)),
            ("a player's firework hurts somebody next door", no(ben)),
            ("a player shoots at a pot next door", no(ben)),
            ("a player shoots at a bell next door", no(ben)),
            ("a player lights a candle with an arrow next door", no(ben)),
            ("a player makes a portal next door", no(ben)),
            ("a dying player leaves cobwebs next door", no(ben)),
            ("a wolf bites a sheep next door", no(ben)),
            ("a creeper explodes near the edge", "all but 2".to_owned()),
            (
                "a creeper that hunts Ben explodes there",
                "all but 0".to_owned()
            ),
            ("an enderman next door puts a block here", no(anna)),
            ("a skeleton shoots a painting next door", no(ben)),
        ]
    );
}

#[test]
fn flags_about_fighting_refuse_and_permit() {
    let anna = |flags: &str| {
        let world = world(regions(&[&format!("anna 0..15 *{ANNA} {flags}")]));
        let refused = refusals(&world, FIGHTING).into_iter();
        refused.map(|(name, _)| name).collect::<Vec<_>>()
    };
    let puts = "an enderman next door puts a block here";
    assert_eq!(anna(""), ["a creeper that hunts Ben explodes there", puts]);
    let flags = "creeper-explosion=deny mob-damage=deny mob-spawning=deny enderman-grief=deny \
                 block-place=allow block-break=allow pvp=deny damage-animals=deny";
    assert_eq!(
        anna(flags),
        [
            "a player hits another at home",
            "a mob hurts a player at home",
            "a wolf bites a sheep at home",
            "a creeper explodes near the edge",
            "a creeper that hunts Ben explodes there",
            "a mob appears at home",
            "an enderman takes a block at home",
            puts,
        ]
    );
}

/// Knows the types of a small server.
struct Types;

impl Identity for Types {
    fn is_named(&self, _: u128, _: &str) -> bool {
        false
    }

    fn is_in_group(&self, _: u128, _: &str) -> bool {
        false
    }

    fn is_type(&self, number: u32, name: &str) -> bool {
        name.strip_prefix("minecraft:").map(being) == Some(number)
    }

    fn find_types(&self, of: Entries, names: &[Arc<str>]) -> Option<Arc<types::Types>> {
        Some(find(of, names))
    }
}

#[test]
fn lists_of_beings_keep_only_these_away() {
    let mut world = world(regions(&["town 0..15 *3 deny-spawn=bat"]));
    let appears = |world: &World, number: u32, origin: Origin, place: i32| {
        let being = What::Being(Being {
            kind: Kind::Other,
            harm: Harm::Nothing,
            is_tame: false,
            number,
            id: 0,
        });
        let mut case = Case::new(Action::Appear(origin), being);
        let ground = Protection::new(world, &Types);
        let answer = ask::all(&ground, &mut case, &[at(place)], || Subject::Unknown);
        assert_eq!(answer, ground.explain(&case, at(place)).1);
        answer
    };
    let [bat, pig] = ["bat", "villager"].map(being);
    assert!(matches!(
        appears(&world, bat, Origin::Nature, 5),
        Err(Why::Flag { flag, .. }) if flag == flag::DENY_SPAWN
    ));
    assert_eq!(appears(&world, pig, Origin::Nature, 5), Ok(()));
    assert_eq!(appears(&world, bat, Origin::Nature, 50), Ok(()));

    let mut settings = Settings::default();
    settings.mobs.block_creature_spawn = vec!["minecraft:villager".to_owned()];
    world.settings = Arc::new(settings.clone());
    for place in [5, 50] {
        let answer = appears(&world, pig, Origin::Nature, place);
        assert_eq!(answer, Err(Why::Setting));
        assert_eq!(appears(&world, pig, Origin::Tame, place), Ok(()));
    }
    let by_plugin = |settings: &mut Settings, is_asked| {
        settings.mobs.block_plugin_spawning = is_asked;
        let mut world = world.clone();
        world.settings = Arc::new(settings.clone());
        appears(&world, bat, Origin::Plugin, 5).is_err()
    };
    assert!(by_plugin(&mut settings, true) && !by_plugin(&mut settings, false));
}

#[test]
fn armour_stands_are_peaceful_beings_and_frames_are_none() {
    let world = world(regions(&["town 0..15 +3 deny-mobspawn=ALL_PEACEFUL"]));
    let places = |name| {
        let being = What::Being(Being {
            kind: Kind::Other,
            harm: Harm::Nothing,
            is_tame: false,
            number: being(name),
            id: 0,
        });
        let mut case = Case::new(Action::PlaceThing, being);
        ask::all(
            &Protection::new(&world, &Types),
            &mut case,
            &[at(5)],
            || player(KIM),
        )
    };
    assert_eq!(places("oak_boat"), Ok(()));
    assert!(matches!(
        places("armor_stand"),
        Err(Why::Flag { flag, .. }) if flag == flag::DENY_MOBSPAWN
    ));
}

#[test]
fn a_list_of_items_holds_for_members_and_only_where_it_counts() {
    let world = world(regions(&[
        "town 0..15 +3 deny-item-drops=stick,mace deny-item-pickup=egg:nonmembers",
        "shop 5..9 p5 deny-item-drops=egg",
    ]));
    let is_listed = |flag, item: &str, who, place| {
        let at = At {
            world: &world,
            block: at(place),
        };
        let has = |types: &types::Types| types.has_item(being(item));
        items::is_listed(&at, flag, &Acting::player(who, &Types), &Types, has)
    };
    let drops = |item, place| is_listed(flag::DENY_ITEM_DROPS, item, KIM, place);
    assert!(drops("stick", 1) && drops("mace", 1) && !drops("egg", 1));
    assert!(!drops("stick", 6) && drops("egg", 6) && !drops("stick", 50));
    let takes = |who| is_listed(flag::DENY_ITEM_PICKUP, "egg", who, 1);
    assert!(takes(ANNA) && !takes(3));
}

#[test]
fn lists_of_blocks_decide_before_everything_else() {
    use Action::{Break, Light, Place};
    let mut world = world(regions(&[
        "town 0..15 +3 block-place=deny allow-block-place=stone,torch deny-block-place=stone,fire \
         allow-block-break=water deny-block-break=oak_slab,#logs",
        "__global__ deny-block-place=torch:nonmembers",
    ]));
    let ask = |world: &World, action, what, who, place| {
        let mut case = Case::new(action, what);
        let ground = Protection::new(world, &Types);
        let answer = ask::all(&ground, &mut case, &[at(place)], || who);
        assert_eq!(answer, ground.explain(&case, at(place)).1);
        match answer {
            Ok(()) => "yes",
            Err(Why::Flag { flag, .. }) => flag.name(),
            Err(why) => panic!("{why:?}"),
        }
    };
    let place = |world: &World, name, who| ask(world, Place, What::Block(block(name)), who, 5);
    let [kim, lee] = [KIM, LEE].map(player);
    for who in [kim, lee] {
        assert_eq!(place(&world, "torch", who), "yes");
        assert_eq!(place(&world, "wall_torch", who), "yes");
        assert_eq!(place(&world, "stone", who), "yes");
        assert_eq!(place(&world, "crafting_table", who), "block-place");
        assert_eq!(
            ask(&world, Light, What::Nothing, who, 5),
            "deny-block-place"
        );
        assert_eq!(
            ask(&world, Break, What::Block(block("oak_log")), who, 5),
            "deny-block-break"
        );
    }
    // A piston or dispenser is no player, and an editing tool names no block.
    let by_piston = Subject::Place(at(6));
    assert_eq!(
        ask(&world, Break, What::Block(block("oak_log")), by_piston, 5),
        "yes"
    );
    assert_eq!(ask(&world, Break, What::Nothing, kim, 5), "yes");
    let torch = What::Block(block("torch"));
    assert_eq!(ask(&world, Place, torch, lee, 50), "deny-block-place");

    let set = |world: &mut World, change: &dyn Fn(&mut Settings)| {
        let mut settings = Settings::default();
        change(&mut settings);
        world.settings = Arc::new(settings);
    };
    set(&mut world, &|settings| {
        settings.extra_flags.check_order = Order::DenyFirst;
    });
    assert_eq!(place(&world, "stone", kim), "deny-block-place");
    set(&mut world, &|settings| {
        settings.extra_flags.allow_block_place_needs_membership = true;
    });
    assert_eq!(
        (place(&world, "torch", kim), place(&world, "torch", lee)),
        ("yes", "block-place")
    );

    // A slab in water: one list permits water, the other one refuses slabs.
    let slab = What::Block(block("oak_slab"));
    for (check, order, expected) in [
        (Soaked::Both, Order::AllowFirst, "yes"),
        (Soaked::Both, Order::DenyFirst, "deny-block-break"),
        (Soaked::Host, Order::AllowFirst, "deny-block-break"),
        (Soaked::Liquid, Order::DenyFirst, "yes"),
    ] {
        set(&mut world, &|settings| {
            settings.extra_flags.waterlogged_check = check;
            settings.extra_flags.check_order = order;
        });
        assert_eq!(
            ask(&world, Break, slab, kim, 5),
            expected,
            "{check:?} {order:?}"
        );
    }
}

#[test]
fn a_bucket_asks_for_the_water_and_the_block_it_goes_into() {
    let world = world(regions(&[
        "town 0..15 +3 deny-block-place=oak_slab",
        "sea 20..30 +3 deny-block-place=water",
    ]));
    let pours = |into, place| {
        let water = What::Block(block("water"));
        let mut case = Case::new(Action::Place, water).poured_into(into);
        ask::all(
            &Protection::new(&world, &Types),
            &mut case,
            &[at(place)],
            || player(KIM),
        )
        .is_ok()
    };
    assert!(pours(None, 5) && !pours(Some(block("oak_slab")), 5));
    assert!(!pours(None, 25) && !pours(Some(block("oak_slab")), 25));
}

#[test]
fn settings_forbid_explosions_and_what_mobs_do() {
    let mut world = world(regions(&[]));
    let mut settings = Settings::default();
    settings.mobs.block_creeper_explosions = true;
    settings.mobs.block_wither_block_damage = true;
    settings.mobs.disable_enderman_griefing = true;
    settings.mobs.block_painting_destroy = true;
    settings.ignition.block_tnt_block_damage = true;
    world.settings = Arc::new(settings);
    let ask = |action| {
        let mut stays = Vec::new();
        let mut case = Case::new(action, What::Nothing).from(at(5));
        let ground = Protection::new(&world, &Nobody);
        let places = [at(5), at(6)];
        let who = || Subject::Unknown;
        let answer = ask::each(&ground, &mut case, &places, who, |index| stays.push(index));
        (answer, stays)
    };
    let refused = (Err(Why::Setting), vec![]);
    assert_eq!(ask(Action::Explode(Blast::Creeper)), refused);
    // They still explode, but nothing breaks.
    for blast in [Blast::Tnt, Blast::Wither] {
        assert_eq!(ask(Action::Explode(blast)), (Ok(()), vec![0, 1]));
    }
    assert_eq!(ask(Action::Explode(Blast::Fireball)), (Ok(()), vec![]));
    assert_eq!(ask(Action::MobBreaks(Mob::Enderman)), refused);
    assert_eq!(ask(Action::MobBreaks(Mob::Wither)), refused);
    assert_eq!(ask(Action::MobBreaks(Mob::Other)), (Ok(()), vec![]));
    assert_eq!(ask(Action::DestroyThing(Thing::Painting)), refused);
    assert_eq!(ask(Action::DestroyThing(Thing::Frame)), (Ok(()), vec![]));
}

#[test]
fn nature_asks_only_flags_and_a_player_is_no_exception() {
    let rows = |lines: &[&str]| {
        let mut world = world(regions(lines));
        let mut settings = Settings::default();
        settings.regions.high_frequency_flags = true;
        world.settings = Arc::new(settings);
        let answers = answers(&Protection::new(&world, &Nobody), NATURE);
        let refused = answers.into_iter().filter(|(_, answer)| answer != "yes");
        refused.map(|(name, _)| name).collect::<Vec<_>>()
    };
    let underfoot = "water freezes underfoot";
    assert_eq!(rows(&["anna 0..15 +1"]), [underfoot]);
    assert_eq!(
        rows(&[
            "anna 0..15 vine-growth=deny fire-spread=deny lava-fire=deny frosted-ice-form=allow"
        ]),
        [
            "fire spreads",
            "a block burns away",
            "lava lights a fire",
            "kelp grows",
            "vines grow"
        ]
    );

    let world = world(regions(&["town 0..15 *3 leaf-decay=deny:nonmembers"]));
    // Nobody is behind it, whoever the handler names.
    assert!(!may(&world, Action::DecayLeaves, player(KIM), 5));
}

#[test]
fn plants_cross_a_border_unless_the_world_is_strict() {
    let mut world = world(regions(&["town 0..15 *3"]));
    let spreads = |world: &World, from, to| {
        let mut case = Case::new(Action::SpreadGrass, What::Nothing).from(at(from));
        let ground = Protection::new(world, &Nobody);
        let who = || Subject::Place(at(from));
        ask::all(&ground, &mut case, &[at(to)], who).is_ok()
    };
    let ways = [(16, 15), (15, 14), (15, 16), (17, 16)];
    let all = |world: &World| ways.map(|(from, to)| spreads(world, from, to));
    assert_eq!(all(&world), [true; 4]);
    let mut settings = Settings::default();
    settings.strict.spreading = true;
    world.settings = Arc::new(settings);
    assert_eq!(all(&world), [false, true, true, true]);
}

#[test]
fn a_setting_forbids_everybody_and_everywhere() {
    let torch = BlockState(7);
    let mut world = world(regions(&["town 0..15 *3"]));
    let mut settings = Settings::default();
    settings.ignition.block_lighter = true;
    settings.dynamics.disable_leaf_decay = true;
    settings.physics.disable_water_damage_blocks = vec!["torch".to_owned()];
    let states = (0..9).map(|state| if state == 7 { "torch" } else { "stone" }.to_owned());
    world.blocks = Arc::new(Blocks::find(&settings, states).0);
    world.settings = Arc::new(settings);
    let answer = |action, what, place| {
        let mut case = Case::new(action, what);
        let ground = Protection::new(&world, &Nobody);
        let places = [at(place)];
        let all = ask::all(&ground, &mut case, &places, || player(KIM));
        let each = ask::each(&ground, &mut case, &places, || player(KIM), |_| {});
        assert_eq!(all, each);
        assert_eq!(all, ground.explain(&case, places[0]).1);
        all
    };
    for place in [5, 500] {
        for action in [Action::Light, Action::DecayLeaves] {
            assert_eq!(answer(action, What::Nothing, place), Err(Why::Setting));
        }
        assert_eq!(answer(Action::GrowCrop, What::Nothing, place), Ok(()));
        let flows = |block| answer(Action::FlowWater, What::Block(block), place);
        assert_eq!(flows(torch), Err(Why::Setting));
        assert_eq!(flows(BlockState(6)), Ok(()));
    }
}

/// Section 4 of the specification word for word: through all regions, without order or shortcut.
struct Slow<'a> {
    world: &'a World,
    subject: Subject,
    place: BlockPos,
}

impl Slow<'_> {
    fn region(&self, number: RegionNo) -> &Region {
        self.world.regions.get(number).unwrap()
    }

    fn at(&self, place: BlockPos) -> Vec<RegionNo> {
        let all = self.world.regions.iter();
        all.filter(|(_, region)| region.shape.contains(place))
            .map(|(number, _)| number)
            .collect()
    }

    /// The region, its parent, the parent's parent and so on.
    fn line(&self, number: RegionNo) -> Vec<RegionNo> {
        let above = |&number: &RegionNo| self.world.regions.parent(number);
        std::iter::successors(Some(number), above).collect()
    }

    fn is_child(&self, child: RegionNo, parent: RegionNo) -> bool {
        child != parent && self.line(child).contains(&parent)
    }

    fn domains(&self, number: RegionNo) -> Vec<String> {
        let flag = flag::NONPLAYER_PROTECTION_DOMAINS;
        let values = self.line(number);
        let mut values = values
            .iter()
            .filter_map(|&number| self.region(number).flags.get(flag));
        let text = values.next().map(|value| value.to_string());
        text.map_or(vec![], |text| text.split(',').map(str::to_owned).collect())
    }

    /// 4.3
    fn standing(&self, number: RegionNo) -> Standing {
        let line = self.line(number);
        match self.subject {
            Subject::Unknown => Standing::Stranger,
            Subject::Player(uuid) => {
                let is_in = |list: fn(&Region) -> &crate::region::People| {
                    line.iter().any(|&n| list(self.region(n)).has_player(uuid))
                };
                if is_in(|region| &region.owners) {
                    Standing::Owner
                } else if is_in(|region| &region.members) {
                    Standing::Member
                } else {
                    Standing::Stranger
                }
            }
            Subject::Place(from) => {
                let mut own = self.at(from);
                if self.world.max_priority_association() {
                    let highest = own.iter().map(|&n| self.region(n).priority).max();
                    own.retain(|&n| Some(self.region(n).priority) == highest);
                }
                let is_wild = self.region(number).id.is_global() && own.is_empty();
                let domains = self.domains(number);
                let shares = |&n: &RegionNo| self.domains(n).iter().any(|d| domains.contains(d));
                if is_wild || own.iter().any(|n| line.contains(n)) || own.iter().any(shares) {
                    Standing::Owner
                } else {
                    Standing::Stranger
                }
            }
        }
    }

    /// 4.6: what a region says about a flag to this subject.
    fn value(&self, number: RegionNo, flag: Flag) -> Option<State> {
        self.line(number).into_iter().find_map(|above| {
            let flags = &self.region(above).flags;
            let state = flags.state(flag)?;
            flags
                .group(flag)
                .holds(self.standing(number))
                .then_some(state)
        })
    }

    /// 4.2: the regions at the place and all their parents, and that for the whole world.
    fn counted(&self) -> Vec<RegionNo> {
        let here = self.at(self.place);
        let mut all: Vec<_> = here.iter().flat_map(|&number| self.line(number)).collect();
        all.extend(self.world.regions.global());
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Those of these regions that no child among them covers, with the highest priority first,
    /// those with the same one together.
    fn levels(&self, counted: &[RegionNo]) -> Vec<Vec<RegionNo>> {
        let rank = |number| {
            let region = self.region(number);
            (!region.id.is_global(), region.priority)
        };
        let is_covered = |&number: &RegionNo| {
            let mut others = counted.iter();
            others.any(|&other| self.is_child(other, number) && rank(other) >= rank(number))
        };
        let mut levels = std::collections::BTreeMap::<_, Vec<_>>::new();
        for &number in counted.iter().filter(|number| !is_covered(number)) {
            levels.entry(rank(number)).or_default().push(number);
        }
        levels.into_values().rev().collect()
    }

    /// 4.6
    fn flag(&self, flag: Flag) -> Option<State> {
        let levels = self.levels(&self.counted());
        let mut values = levels.iter().map(|level| {
            let values = level.iter().filter_map(|&number| self.value(number, flag));
            values.collect::<Vec<_>>()
        });
        let values = values.find(|values| !values.is_empty())?;
        let is_denied = values.contains(&State::Deny);
        Some(if is_denied { State::Deny } else { State::Allow })
    }

    /// 4.4 and 3.4
    fn build(&self) -> bool {
        let build = |number| {
            let is_global = self.region(number).id.is_global();
            let value = self.value(number, flag::BUILD);
            value.filter(|&value| !(is_global && value == State::Allow))
        };
        let passes = |number| {
            let region = self.region(number);
            let is_plain = region.owners.is_empty() && region.members.is_empty();
            let value = self.value(number, flag::PASSTHROUGH);
            value.map_or(region.id.is_global() && is_plain, |state| {
                state == State::Allow
            })
        };
        let mut remaining = self.counted();
        remaining.retain(|&number| !passes(number) || build(number).is_some());
        // The first level decides, whatever it says.
        let levels = self.levels(&remaining);
        let Some(level) = levels.first() else {
            return true;
        };
        let values: Vec<_> = level.iter().filter_map(|&number| build(number)).collect();
        if values.is_empty() {
            let mut level = level.iter();
            level.all(|&number| self.standing(number) != Standing::Stranger)
        } else {
            !values.contains(&State::Deny)
        }
    }

    /// 4.5
    fn may(&self, questions: &[crate::rule::Question]) -> bool {
        questions.iter().all(|question| {
            let values: Vec<_> = question
                .flags
                .iter()
                .filter_map(|&f| self.flag(f))
                .collect();
            if values.contains(&State::Deny) {
                false
            } else {
                !values.is_empty() || question.otherwise == Otherwise::Permitted || self.build()
            }
        })
    }
}

/// A few regions close together, with much that can go wrong between them.
fn random_world(random: &mut Rng) -> World {
    let mut set = RegionSet::default();
    let count = 1 + random.below(9);
    let mut numbers = Vec::new();
    for index in 0..=count {
        let (name, shape) = match index {
            0 => ("__global__".to_owned(), Shape::Nowhere),
            _ if random.below(6) == 0 => (format!("r{index}"), Shape::Nowhere),
            _ => {
                let from = random.below(12).cast_signed();
                let to = from + random.below(12).cast_signed();
                let corners = [BlockPos::new(from, 60, 0), BlockPos::new(to, 70, 9)];
                (
                    format!("r{index}"),
                    Shape::Box(BlockBox::new(corners[0], corners[1])),
                )
            }
        };
        if index == 0 && random.below(2) == 0 {
            continue;
        }
        let mut region = Region::new(id(&name), shape);
        region.priority = *random.pick(&[0, 0, 0, 1, 5, -1]).unwrap();
        for _ in 0..random.below(3) {
            let person = Person::Player(u128::from(random.below(4)));
            let list = if random.below(2) == 0 {
                &mut region.owners
            } else {
                &mut region.members
            };
            list.add(person).unwrap();
        }
        let flags = [
            flag::BUILD,
            flag::PASSTHROUGH,
            flag::BLOCK_BREAK,
            flag::PISTONS,
        ];
        for flag in flags {
            if random.below(4) == 0 {
                let state = *random.pick(&[State::Allow, State::Deny]).unwrap();
                assert!(region.flags.set(flag, Value::State(state)));
                if random.below(2) == 0 {
                    assert!(
                        region
                            .flags
                            .set_group(flag, random.pick(&Group::ALL).copied())
                    );
                }
            }
        }
        if random.below(5) == 0 {
            let names = *random.pick(&["a", "b", "a,b"]).unwrap();
            let flag = flag::NONPLAYER_PROTECTION_DOMAINS;
            assert!(
                region
                    .flags
                    .set(flag, Value::parse(flag.kind(), names, "").unwrap())
            );
        }
        numbers.push(set.insert(region).unwrap());
    }
    for &number in &numbers {
        if random.below(2) == 0 {
            // A circle or the whole world as parent is refused, which is fine here.
            let _ = set.set_parent(number, random.pick(&numbers).copied());
        }
    }
    let mut world = world(set);
    world.settings = settings(random.below(4) == 0);
    world
}

#[test]
fn random_regions_are_decided_as_the_specification_says() {
    for seed in 0..3000 {
        let mut random = Rng::new(seed);
        let world = random_world(&mut random);
        let ground = Protection::new(&world, &Nobody);
        let block = |random: &mut Rng| at(random.below(28).cast_signed() - 2);
        for _ in 0..12 {
            let subject = match random.below(5) {
                0..=1 => Subject::Player(u128::from(random.below(5))),
                2..=3 => Subject::Place(block(&mut random)),
                _ => Subject::Unknown,
            };
            let actions = [BREAK, PLACE, PUSH, Action::Explode(Blast::Other)];
            let action = *random.pick(&actions).unwrap();
            let mut case = Case::new(action, What::Nothing);
            if random.below(2) == 0 {
                case.from = Some(block(&mut random));
            }
            let places: Vec<_> = (0..=random.below(6)).map(|_| block(&mut random)).collect();
            let rule = rule::of(action, &world.settings);
            let slow = |place, questions| {
                let slow = Slow {
                    world: &world,
                    subject,
                    place,
                };
                slow.may(questions)
            };
            let is_open = case.from.is_none_or(|from| slow(from, rule.source));
            let expected: Vec<_> = places.iter().map(|&at| slow(at, rule.questions)).collect();

            let hint = format!("seed {seed}, {subject:?}, {case:?}, {places:?}");
            let all = ask::all(&ground, &mut case, &places, || subject);
            let every = expected.iter().all(|&may| may);
            assert_eq!(all.is_ok(), is_open && every, "{hint}");
            let mut may = vec![true; places.len()];
            let each = ask::each(&ground, &mut case, &places, || subject, |i| may[i] = false);
            assert_eq!(each.is_ok(), is_open, "{hint}");
            if is_open {
                assert_eq!(may, expected, "{hint}");
            }
            case.subject = subject;
            let explained = ground.explain(&case, places[0]).1.is_ok();
            assert_eq!(explained, is_open && expected[0], "{hint}");
        }
    }
}

/// What other plugins are told of a flag is what decides, as `/soulguard why` names it.
#[test]
fn what_flags_come_to_is_what_the_explanation_says() {
    let tables = [BLOCKS, USING, MACHINES, NATURE, FIGHTING].concat();
    let mut told = 0;
    for seed in 0..200 {
        let mut random = Rng::new(seed);
        let mut world = random_world(&mut random);
        let numbers: Vec<_> = world.regions.iter().map(|(number, _)| number).collect();
        for number in numbers {
            let change = |region: &mut Region| {
                let states = Flag::ours().filter(|flag| flag.kind() == flag::Kind::State);
                for flag in states {
                    if random.below(5) == 0 {
                        let state = *random.pick(&[State::Allow, State::Deny]).unwrap();
                        assert!(region.flags.set(flag, Value::State(state)));
                        let group = random.pick(&Group::ALL).copied();
                        let _ = region
                            .flags
                            .set_group(flag, group.filter(|_| state == State::Deny));
                    }
                }
            };
            world.regions.change(number, change).unwrap();
        }
        let ground = Protection::new(&world, &Nobody);
        for situation in &tables {
            let player = match situation.case.subject {
                Subject::Player(player) => Some(player),
                Subject::Unknown => None,
                Subject::Place(_) => continue,
            };
            // What is said of the place an action comes from belongs to that place.
            let mut case = situation.case;
            case.from = None;
            for &block in situation.places {
                let place = At {
                    world: &world,
                    block,
                };
                let worth = Worth::new(&place, player, &Nobody);
                for step in ground.explain(&case, block).0 {
                    let (flag, expected) = match step {
                        Step::Flag { flag, state, .. } => (flag, Some(state)),
                        Step::Unset(flag) => match flag.default() {
                            Default::State(state) => (flag, Some(state)),
                            Default::Build if worth.may_build() => (flag, Some(State::Allow)),
                            Default::Build => (flag, Some(State::Deny)),
                            _ => (flag, None),
                        },
                        _ => continue,
                    };
                    let name = situation.name;
                    let expected = expected.map(Value::State);
                    assert_eq!(worth.of(flag), expected, "seed {seed}, {name}, {step:?}");
                    told += 1;
                }
            }
        }
    }
    assert!(told > 10_000, "{told}");
}

/// The same world, but each region has values and groups for a hundred flags of other plugins.
fn crowded(world: &World, random: &mut Rng) -> World {
    let flags = flag::hundred();
    let mut world = world.clone();
    let numbers: Vec<_> = world.regions.iter().map(|(number, _)| number).collect();
    for number in numbers {
        let crowd = |region: &mut Region| {
            for &flag in &flags {
                let text = match flag.kind() {
                    flag::Kind::State => *random.pick(&["allow", "deny"]).unwrap(),
                    flag::Kind::Switch => "true",
                    flag::Kind::Place => "1,2,3",
                    _ => "7",
                };
                let value = Value::parse(flag.kind(), text, "world").unwrap();
                assert!(region.flags.set(flag, value));
                let group = random.pick(&Group::ALL).copied();
                assert!(region.flags.set_group(flag, group));
            }
        };
        world.regions.change(number, crowd).unwrap();
    }
    world
}

#[test]
fn flags_of_other_plugins_change_no_decision() {
    let tables = [BLOCKS, USING, MACHINES, NATURE, FIGHTING];
    let all = |world: &World| {
        let ground = Protection::new(world, &Nobody);
        tables.map(|table| answers(&ground, table))
    };
    for seed in 0..200 {
        let mut random = Rng::new(seed);
        let mut world = random_world(&mut random);
        let numbers: Vec<_> = world.regions.iter().map(|(number, _)| number).collect();
        let ours: Vec<_> = Flag::ours().collect();
        for &number in &numbers {
            let more = |region: &mut Region| {
                for _ in 0..10 {
                    let flag = *random.pick(&ours).unwrap();
                    let state = *random.pick(&[State::Allow, State::Deny]).unwrap();
                    // Only some of the flags have a state.
                    let _ = region.flags.set(flag, Value::State(state));
                }
            };
            world.regions.change(number, more).unwrap();
        }
        let crowded = crowded(&world, &mut random);
        assert_eq!(all(&world), all(&crowded), "seed {seed}");
        let needs = [&world, &crowded].map(|world| world.needs(false));
        assert_eq!(needs[0].moves, needs[1].moves, "seed {seed}");
        for action in [BREAK, PLACE, PUSH, Action::Explode(Blast::Other)] {
            assert_eq!(world.asks(action), crowded.asks(action));
            for place in -2..26 {
                let case = Case::new(action, What::Nothing).from(at(3));
                let [one, other] = [&world, &crowded].map(|world| {
                    let ground = Protection::new(world, &Nobody);
                    ground.explain(&case, at(place))
                });
                assert_eq!(one, other, "seed {seed}, {action:?} at {place}");
            }
        }
    }
}

#[test]
fn many_regions_at_one_place_are_no_problem() {
    let lines: Vec<_> = (0..100)
        .map(|n| format!("r{n} 0..{} +3", 5 + n % 7))
        .collect();
    let lines: Vec<_> = lines.iter().map(String::as_str).collect();
    let world = world(regions(&lines));
    assert!(may(&world, BREAK, player(KIM), 3) && !may(&world, BREAK, player(LEE), 3));
    let ground = Protection::new(&world, &Nobody);
    let mut case = Case::new(BREAK, What::Nothing);
    let mut stay = Vec::new();
    let places = [at(3), at(20), at(11)];
    let done = ask::each(
        &ground,
        &mut case,
        &places,
        || player(LEE),
        |i| stay.push(i),
    );
    assert_eq!((done, stay), (Ok(()), vec![0, 2]));
}
