use std::sync::Arc;

use soulkit::testing::Rng;
use soulkit_protect::testing::{ANNA, BEN, BLOCKS, USING, answers};
use soulkit_protect::{Subject, What, ask};

use super::*;
use crate::decide::{Nobody, Why};
use crate::flag::{self, Flag, Group, Standing, State, Value};
use crate::region::{Person, Region, RegionId, Shape};
use crate::rule::Otherwise;
use crate::set::{RegionNo, RegionSet};
use crate::settings::Settings;
use crate::view::WorldKey;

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
        for word in words {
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
fn a_flag_where_an_action_begins_refuses_all_of_it() {
    let still = world(regions(&["a 0..9 pistons=deny", "b 10..19"]));
    assert!(!may(&still, PUSH, thing(5), 25) && !may(&still, PUSH, thing(15), 5));
    assert!(may(&still, PUSH, thing(15), 16));

    let ground = Protection::new(&still, &Nobody);
    let quiet = world(regions(&["a 0..9 other-explosion=deny", "b 10..19"]));
    let mut stay = Vec::new();
    let mut explode = |world: &World, from: i32| {
        let mut case = Case::new(Action::Explode, What::Nothing).from(at(from));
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
    assert!(!explode(&quiet, 5).0);
    assert_eq!(explode(&quiet, 12), (true, vec![0]));
    assert_eq!(explode(&still, 5), (true, vec![1]));
    assert!(
        ground
            .spot(Action::Explode, BlockBox::new(at(30), at(31)))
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
        ("a player steps on a plate next door", no),
    ];
    assert_eq!(answers(&Protection::new(&world, &Nobody), USING), expected);

    // What nobody can forbid is not refused in a closed world either.
    world.is_open = false;
    let allowed = answers(&Protection::new(&world, &Nobody), USING);
    let allowed: Vec<_> = allowed
        .iter()
        .filter(|(_, answer)| answer == "yes")
        .collect();
    assert_eq!(allowed.len(), 1);
    assert_eq!(allowed[0].0, "a player uses a crafting table next door");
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

    /// What a region says about a flag to this subject.
    fn value(&self, number: RegionNo, flag: Flag) -> Option<State> {
        let here = self.at(self.place);
        self.line(number).into_iter().find_map(|number| {
            let region = self.region(number);
            let mut standing = self.standing(number);
            for &child in here.iter().filter(|&&child| self.is_child(child, number)) {
                let is_above = region.priority > self.region(child).priority;
                if !(here.contains(&number) && is_above) {
                    standing = standing.max(self.standing(child));
                }
            }
            let state = region.flags.state(flag)?;
            region.flags.group(flag).holds(standing).then_some(state)
        })
    }

    /// The regions with each priority, the highest first, then that for the whole world.
    fn levels(&self) -> Vec<Vec<RegionNo>> {
        let here = self.at(self.place);
        let mut priorities: Vec<_> = here.iter().map(|&n| self.region(n).priority).collect();
        priorities.sort_unstable();
        priorities.dedup();
        let level = |&priority: &i32| {
            let same = here
                .iter()
                .filter(|&&n| self.region(n).priority == priority);
            same.copied().collect()
        };
        let global = self.world.regions.global().map(|number| vec![number]);
        priorities.iter().rev().map(level).chain(global).collect()
    }

    /// 4.6: the values of a flag that count on a level.
    fn values(&self, level: &[RegionNo], flag: Flag) -> Vec<State> {
        let has_child = |&number: &RegionNo| {
            let mut others = level.iter();
            others.any(|&o| self.is_child(o, number) && self.value(o, flag).is_some())
        };
        let left = level.iter().filter(|number| !has_child(number));
        left.filter_map(|&number| self.value(number, flag))
            .collect()
    }

    fn flag(&self, flag: Flag) -> Option<State> {
        let levels = self.levels();
        let mut values = levels.iter().map(|level| self.values(level, flag));
        let values = values.find(|values| !values.is_empty())?;
        let is_denied = values.contains(&State::Deny);
        Some(if is_denied { State::Deny } else { State::Allow })
    }

    /// 4.4 and 3.4
    fn build(&self) -> bool {
        for level in self.levels() {
            let is_global = |number| self.region(number).id.is_global();
            let build = |number| {
                let value = self.value(number, flag::BUILD);
                value.filter(|&value| !(is_global(number) && value == State::Allow))
            };
            let passes = |number| {
                let region = self.region(number);
                let is_plain = region.owners.is_empty() && region.members.is_empty();
                let value = self.value(number, flag::PASSTHROUGH);
                value.map_or(is_global(number) && is_plain, |state| state == State::Allow)
            };
            let mut remaining = level.clone();
            remaining.retain(|&number| !passes(number) || build(number).is_some());
            let mut values = self.values(&remaining, flag::BUILD);
            values.retain(|_| {
                remaining
                    .iter()
                    .all(|&n| !is_global(n) || build(n).is_some())
            });
            if !values.is_empty() {
                return !values.contains(&State::Deny);
            }
            if !remaining.is_empty() {
                let is_parent = |number| remaining.iter().any(|&o| self.is_child(o, number));
                let mut asked = remaining.iter().filter(|&&number| !is_parent(number));
                return asked.all(|&number| self.standing(number) != Standing::Stranger);
            }
        }
        true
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
            let actions = [BREAK, PLACE, PUSH, Action::Explode];
            let action = *random.pick(&actions).unwrap();
            let mut case = Case::new(action, What::Nothing);
            if random.below(2) == 0 {
                case.from = Some(block(&mut random));
            }
            let places: Vec<_> = (0..=random.below(6)).map(|_| block(&mut random)).collect();
            let rule = rule::of(action);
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
