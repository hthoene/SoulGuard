use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use soulkit::files::Problem;
use soulkit::polygon::Polygon;
use soulkit::pos::{BlockBox, BlockPos};
use soulkit::testing::{Rng, folder};

use super::*;
use crate::flag::{
    self, Flag, GameMode, Glide, Group, Kind, Level, List, Place, State, Value, Weather,
};
use crate::region::{Person, Prism, Region, RegionId, Shape};
use crate::set::RegionSet;

/// As the original writes it, and with what people add by hand.
const TEXT: &str = r#"
regions:
    spawn:
        type: cuboid
        min: {x: 1730.0, y: 0.0, z: 1175.0}
        max: {x: 1743.0, y: 255.0, z: 1200.0}
        priority: 5
        flags: {greeting: "&aWelcome,\nfriend", build: deny, entry-group: NON_OWNERS, pvp: DENY,
            blocked-cmds: [/spawn, home], my-flag: {deep: [1, '2', yes]}, heal-amount: many}
        owners:
            players: [Kim, 5]
            unique-ids: [0ea8eca3-dbf6-47cc-9d1a-c64b0ca8f3c5, nobody]
        members:
            groups: staff
            notes: {since: 2020-01-01}
        note: "a: b"
    Field_1:
        type: poly2d
        min-y: 60
        max-y: 80
        points:
        -   {x: 0, z: 0}
        -   {z: 0, x: 10}
        -   x: 10
            z: 12.9
        parent: SPAWN
        flags:
            teleport: {world: world, x: 1.5, y: 64.0, z: -3.25, pitch: 10.0, yaw: -90.0}
        members: {}
        owners:
    __global__:
        type: global
        priority: 0
        flags: {passthrough: allow}
"#;

fn loaded(text: &str) -> Loaded {
    read("regions.yml", text).unwrap_or_else(|problems| panic!("{:?}\n{text}", shown(&problems)))
}

fn text(regions: &RegionSet) -> String {
    let mut out = Vec::new();
    write(regions, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

fn shown(problems: &[Problem]) -> Vec<String> {
    let line = |problem: &Problem| problem.message().render(&|_| None);
    problems.iter().map(line).collect()
}

fn region<'a>(regions: &'a RegionSet, id: &str) -> &'a Region {
    let number = regions.find(&RegionId::parse(id).unwrap()).unwrap();
    regions.get(number).unwrap()
}

/// Everything a file says, for comparisons.
fn all(regions: &RegionSet) -> Vec<(Region, Option<RegionId>)> {
    let all = regions.stored().map(|(region, parent)| {
        let mut region = region.clone();
        // Those of owners and members move to their people.
        region.unread.sort_by(|a, b| a.key.cmp(&b.key));
        (region, parent.cloned())
    });
    all.collect()
}

fn town() -> RegionSet {
    let area = BlockBox::new(BlockPos::new(0, 0, 0), BlockPos::new(9, 9, 9));
    let mut regions = RegionSet::default();
    let town = Region::new(RegionId::parse("town").unwrap(), Shape::Box(area));
    regions.insert(town).unwrap();
    regions
}

/// The first of August 2026, midnight.
fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_hours(495_984)
}

#[test]
fn files_of_the_original_are_understood() {
    let Loaded { regions, problems } = loaded(TEXT);
    let spawn = region(&regions, "spawn");
    let corner = BlockPos::new(1743, 255, 1200);
    assert!(spawn.shape.contains(corner) && !spawn.shape.contains(corner.offset([1, 0, 0])));
    assert_eq!(spawn.priority, 5);
    let flags = &spawn.flags;
    assert_eq!(
        flags.get(flag::GREETING),
        Some(Value::Text("&aWelcome,\nfriend".into()))
    );
    assert_eq!(flags.state(flag::PVP), Some(State::Deny));
    assert_eq!(flags.own_group(flag::ENTRY), Some(Group::Nonowners));
    assert!(!flags.has(flag::ENTRY));
    let owner = 0x0ea8_eca3_dbf6_47cc_9d1a_c64b_0ca8_f3c5;
    assert!(spawn.owners.has_player(owner));
    assert_eq!(spawn.owners.names(), ["5".into(), "kim".into()]);
    assert_eq!(spawn.members.groups(), ["staff".into()]);

    let field = regions.find(&RegionId::parse("field_1").unwrap()).unwrap();
    let parent = regions.parent(field).and_then(|parent| regions.get(parent));
    assert_eq!(parent.unwrap().id.as_str(), "spawn");
    let field = regions.get(field).unwrap();
    assert_eq!(field.id.as_str(), "Field_1");
    assert!(field.shape.contains(BlockPos::new(10, 80, 12)));
    let place = Place {
        world: "world".into(),
        at: [1.5, 64.0, -3.25],
        yaw: -90.0,
        pitch: 10.0,
    };
    assert_eq!(
        field.flags.get(flag::TELEPORT),
        Some(Value::Place(Arc::new(place)))
    );
    assert!(regions.global().is_some());

    // The lines count from the beginning of the constant.
    assert_eq!(
        shown(&problems),
        [
            "regions.yml:9: my-flag: store.unknown-flag",
            "regions.yml:9: spawn.flags.heal-amount: store.wrong-value",
            "regions.yml:12: spawn.owners.unique-ids: store.wrong-value",
        ]
    );
}

#[test]
fn what_nobody_understands_is_written_back() {
    let first = loaded(TEXT).regions;
    let written = text(&first);
    for line in [
        "my-flag: {deep: [1, '2', yes]}",
        "heal-amount: many",
        "entry-group: NON_OWNERS",
        "unique-ids: [0ea8eca3-dbf6-47cc-9d1a-c64b0ca8f3c5, nobody]",
        "notes: {since: 2020-01-01}",
        "note: 'a: b'",
        "players: ['5', kim]",
        "parent: spawn",
    ] {
        let mut lines = written.lines().map(str::trim);
        assert!(lines.any(|other| other == line), "{line}\n{written}");
    }
    let again = loaded(&written);
    assert_eq!(all(&again.regions), all(&first));
    assert_eq!(again.problems.len(), 3);
    assert_eq!(text(&again.regions), written);
}

#[test]
fn what_is_permitted_to_an_unknown_group_is_permitted_to_nobody() {
    let file = "regions: {a: {type: global, flags: {build: allow, build-group: NONE, \
        use: deny, use-group: some, greeting: Hi, greeting-group: ALL}}}";
    let first = loaded(file).regions;
    for regions in [&first, &loaded(&text(&first)).regions] {
        let flags = &region(regions, "a").flags;
        assert!(!flags.has(flag::BUILD) && flags.has(flag::GREETING));
        assert_eq!(flags.state(flag::USE), Some(State::Deny));
    }
    let text = text(&first);
    assert!(
        text.contains("build: allow") && text.contains("build-group: NONE"),
        "{text}"
    );
}

#[test]
fn a_flag_with_its_old_name_is_written_with_the_new_one() {
    let file = "regions: {a: {type: global, flags: {permit-completely: [mace, SPEAR], \
        permit-completely-group: MEMBERS, disable-throw: [STICK]}}}";
    let text = text(&loaded(file).regions);
    for line in [
        "disable-completely: [MACE, SPEAR]",
        "disable-completely-group: MEMBERS",
        "disable-throw: [STICK]",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert!(!text.to_lowercase().contains("permit"), "{text}");
}

#[test]
fn a_wrong_parent_is_kept_until_another_one_is_set() {
    let text_of = |parent: &str| {
        let one = |id, parent| format!("  {id}: {{type: global, parent: {parent}}}\n");
        format!("regions:\n{}{}", one("a", parent), one("b", "a"))
    };
    for (parent, problem) in [
        ("gone", "regions.yml:2: a: store.no-parent"),
        ("a", "regions.yml:2: a: store.circle"),
        ("__global__", "regions.yml:2: a: store.no-parent"),
    ] {
        let Loaded {
            mut regions,
            problems,
        } = loaded(&text_of(parent));
        assert_eq!(shown(&problems), [problem]);
        let id = |id| RegionId::parse(id).unwrap();
        let (a, b) = (
            regions.find(&id("a")).unwrap(),
            regions.find(&id("b")).unwrap(),
        );
        assert_eq!((regions.parent(a), regions.parent(b)), (None, Some(a)));
        assert!(text(&regions).contains(&format!("parent: {parent}\n")) || parent == "__global__");
        regions.set_parent(b, None).unwrap();
        regions.set_parent(a, Some(b)).unwrap();
        assert_eq!(text(&regions).matches("parent:").count(), 1);
    }
}

#[test]
fn a_file_that_leaves_a_place_open_is_refused_with_all_its_lines() {
    let wrong = "regions:
  a: {type: cuboid, min: {x: 0, y: 0}, max: {x: 1, y: 1, z: 1}}
  b: {type: sphere}
  c: {type: poly2d, min-y: 0, max-y: 1, points: []}
  d: {type: cuboid, min: {x: 0, y: 0, z: 0}, max: {x: 1e99, y: 1, z: 1}}
  e: {type: global}
  E: {type: global}
  f g: {type: global}
  h: 5
";
    let problems = read("regions.yml", wrong).unwrap_err();
    assert_eq!(
        shown(&problems),
        [
            "regions.yml:2: a: store.no-place",
            "regions.yml:3: b: store.no-place",
            "regions.yml:4: c: store.no-place",
            "regions.yml:5: d: store.no-place",
            "regions.yml:7: E: store.twice",
            "regions.yml:8: f g: store.wrong-name",
            "regions.yml:9: h: store.not-region",
        ]
    );
}

#[test]
fn a_broken_file_is_refused_with_its_line() {
    let line = |text: &str| {
        let problems = read("", text).unwrap_err();
        assert_eq!(problems.len(), 1, "{:?}", shown(&problems));
        (
            problems[0].line,
            shown(&problems)[0].rsplit(' ').next().unwrap().to_owned(),
        )
    };
    let is = |line, what: &str| (Some(line), what.to_owned());
    assert_eq!(line(""), is(1, "store.no-regions"));
    assert_eq!(line("region: {}"), is(1, "store.unknown-part"));
    assert_eq!(line("regions: []"), is(1, "store.no-regions"));
    assert_eq!(line("regions: {}\n---\na: b"), is(2, "store.several"));
    assert_eq!(
        line("regions:\n  a: {type: global"),
        is(3, "common.config.syntax")
    );
    assert_eq!(line("regions:\n  a:\n   type: global\n  c: : d").0, Some(4));
    assert_eq!(
        line("regions:\n  a: {<<: {type: global}}"),
        is(2, "store.merge")
    );
    let deep = format!("regions:\n  a: {{x: {}", "[".repeat(100_000));
    assert_eq!(read("", &deep).unwrap_err().len(), 1);
    assert!(loaded("regions:").regions.is_empty() && loaded("regions: {}").regions.is_empty());
}

#[test]
fn a_file_cut_off_anywhere_is_noticed() {
    let whole = text(&loaded(TEXT).regions);
    let begin = whole.find("regions:").unwrap();
    for end in begin..whole.trim_end().len() {
        if whole.is_char_boundary(end) {
            assert!(read("", &whole[..end]).is_err(), "{}", &whole[..end]);
        }
    }
}

#[test]
fn names_within_a_file_stand_for_their_values() {
    let short = "regions:
  a: {type: cuboid, min: &m {x: 0, y: 0, z: 0}, max: {x: 9, y: 9, z: 9}, owners: &o {players: [&k kim, *k, lee]}}
  b: {type: cuboid, min: *m, max: {x: 5, y: 5, z: 5}, members: *o, flags: {other: *m}}
";
    let Loaded { regions, .. } = loaded(short);
    let b = region(&regions, "b");
    assert!(b.shape.contains(BlockPos::new(0, 0, 0)));
    assert_eq!(b.members.names(), ["kim".into(), "lee".into()]);
    assert!(text(&regions).contains("other: {x: 0, y: 0, z: 0}"));

    let mut bomb = "regions:\n  a:\n    x0: &n0 [a, a, a, a, a, a, a, a]\n".to_owned();
    for level in 1..30 {
        let below = format!("*n{}, ", level - 1).repeat(8);
        writeln!(bomb, "    x{level}: &n{level} [{below}]").unwrap();
    }
    let problems = read("", &bomb).unwrap_err();
    assert!(shown(&problems)[0].contains("store.too-many-repeats"));
}

/// Texts that look like something else in YAML.
const TEXTS: &[&str] = &[
    "",
    " ",
    "no",
    "NULL",
    "~",
    "12",
    "-5",
    "1e3",
    "0x1F",
    "a: b",
    "a #b",
    "- a",
    "'",
    "\"",
    "it's",
    "&aHi",
    "*",
    "{x",
    "[",
    "a,b",
    "\n",
    " a\nb ",
    "tab\there",
    "ü§6",
    "\u{1}\u{85}\u{2028}\u{feff}",
    "%s",
    "@a",
    "`",
    "? a",
    "!x",
    "a:",
    ":a",
    "2020-01-01",
    "<<",
    "=",
    "|",
    ">",
    "\u{1F600}",
    "\\n",
    "x",
];

fn random_value(random: &mut Rng, kind: Kind) -> Option<Value> {
    let decimal = |random: &mut Rng| (f64::from(random.below(1 << 20)) - 9000.0) / 64.0;
    let text = |random: &mut Rng| (*random.pick(TEXTS).unwrap()).to_owned();
    Some(match kind {
        Kind::State if random.below(2) == 0 => Value::State(State::Deny),
        Kind::State => Value::State(State::Allow),
        Kind::Switch => Value::Switch(random.below(2) == 0),
        Kind::Whole => Value::Whole(random.below(100).cast_signed() - 50),
        Kind::Decimal => Value::Decimal(decimal(random)),
        Kind::Text => Value::Text(text(random).into()),
        Kind::Time => Value::Text("+500".into()),
        Kind::GameMode => Value::GameMode(*random.pick(&GameMode::ALL)?),
        Kind::Weather => Value::Weather(Weather::Rain),
        Kind::Glide => Value::Glide(*random.pick(&Glide::ALL)?),
        Kind::Place => Value::Place(Arc::new(Place {
            world: text(random).into(),
            at: [decimal(random), 64.0, decimal(random)],
            yaw: 0.1,
            pitch: -90.0,
        })),
        Kind::Level => Value::Level(Arc::new(Level {
            number: random.below(100).into(),
            of: (random.below(2) == 0).then(|| "%player_level%".into()),
        })),
        Kind::Permission => Value::Text("vip.'area'".into()),
        Kind::Count => Value::Whole(random.below(100).cast_signed()),
        Kind::List(entries) => {
            let texts: Vec<_> = (0..random.below(4)).map(|_| text(random)).collect();
            Value::list(entries, texts.iter().map(String::as_str)).ok()?
        }
    })
}

fn random_regions(random: &mut Rng, count: u32) -> RegionSet {
    let flags: Vec<_> = Flag::ours().collect();
    let number = |random: &mut Rng| random.below(60_000).cast_signed() - 30_000;
    let regions = (0..count).map(|index| {
        let id = RegionId::parse(&["r", "12", "no", "a/b"][index as usize % 4].repeat(3));
        let id = RegionId::parse(&format!("{}{index}", id.unwrap())).unwrap();
        let mut at = || BlockPos::new(number(random), number(random), number(random));
        let shape = match index % 3 {
            0 => Shape::Box(BlockBox::new(at(), at())),
            1 => {
                let corners = [at(), at(), at(), at()].map(|at| [at.x, at.z]);
                Shape::Prism(Arc::new(Prism::new(
                    Polygon::new(&corners).unwrap(),
                    -64,
                    80,
                )))
            }
            _ => Shape::Nowhere,
        };
        let mut region = Region::new(id, shape);
        region.priority = random.below(3).cast_signed() - 1;
        for _ in 0..random.below(5) {
            let flag = *random.pick(&flags).unwrap();
            let value = random_value(random, flag.kind());
            // Empty lists of extra flags count as not set.
            let is_set = |value: &Value| !flag.is_extra() || *value != Value::List(List::default());
            if let Some(value) = value.filter(is_set) {
                assert!(region.flags.set(flag, value));
            }
            if random.below(3) == 0 {
                let _ = region
                    .flags
                    .set_group(flag, random.pick(&Group::ALL).copied());
            }
        }
        for _ in 0..random.below(4) {
            let text = random.pick(&TEXTS[1..]).unwrap();
            let person = match random.below(3) {
                0 => Person::Player(u128::from(random.next_u64()) << 64 | 5),
                1 => Person::Name((*text).into()),
                _ => Person::Group((*text).into()),
            };
            let people = [&mut region.owners, &mut region.members];
            people[index as usize % 2].add(person).unwrap();
        }
        (region, None)
    });
    let (mut set, refused) = RegionSet::build(regions.collect::<Vec<_>>());
    assert_eq!(refused, []);
    let all: Vec<_> = set.iter().map(|(number, _)| number).collect();
    for &child in &all {
        // Some would be circles.
        let _ = set.set_parent(child, random.pick(&all).copied());
    }
    set
}

#[test]
fn everything_written_is_read_again() {
    for seed in 0..60 {
        let regions = random_regions(&mut Rng::new(seed), 40);
        let written = text(&regions);
        let Loaded {
            regions: again,
            problems,
        } = loaded(&written);
        assert_eq!(shown(&problems), [""; 0], "seed {seed}\n{written}");
        assert_eq!(all(&again), all(&regions), "seed {seed}\n{written}");
    }
}

/// Whatever somebody does to a file: it is read as something that can be written and read again,
/// or it is refused.
#[test]
fn damaged_files_do_no_harm() {
    let whole = text(&loaded(TEXT).regions);
    for seed in 0..4000 {
        let mut random = Rng::new(seed);
        let source = if seed % 2 == 0 { TEXT } else { &whole };
        let mut damaged: Vec<char> = source.chars().collect();
        for _ in 0..=random.below(4) {
            let end = u32::try_from(damaged.len()).unwrap();
            let (at, length) = (random.below(end) as usize, random.below(30) as usize);
            let to = (at + length).min(damaged.len());
            match random.below(3) {
                0 => drop(damaged.drain(at..to)),
                1 => {
                    let copy = damaged[at..to].to_vec();
                    let to = random.below(end) as usize;
                    damaged.splice(to..to, copy);
                }
                _ => {
                    damaged[at] = *random
                        .pick(&['{', '}', '\n', ' ', ':', '&', '*', '\0', '"', '-', '#', '!'])
                        .unwrap();
                }
            }
        }
        let damaged: String = damaged.into_iter().collect();
        let Ok(Loaded { regions, .. }) = read("", &damaged) else {
            continue;
        };
        let written = text(&regions);
        let again = loaded(&written).regions;
        assert_eq!(
            all(&again),
            all(&regions),
            "seed {seed}\n{damaged}\n{written}"
        );
    }
}

/// The names of the files in a folder, in order.
fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<_> = entries
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn regions_come_back_from_their_file() {
    let folder = folder("store-file");
    let mut file = RegionFile::new(folder.join("world"), "worlds/world");
    assert_eq!(file.name(), "worlds/world/regions.yml");
    assert!(file.load().unwrap().regions.is_empty() && !folder.join("world").exists());
    assert!(matches!(
        file.save(&town(), now()).unwrap(),
        Saved::Done(None)
    ));
    let mut other = RegionFile::new(folder.join("world"), "");
    assert_eq!(all(&other.load().unwrap().regions), all(&town()));
    assert_eq!(names(&folder.join("world")), [REGIONS]);
}

#[test]
fn five_backups_stay_with_an_hour_between_them() {
    let folder = folder("store-backups");
    let mut file = RegionFile::new(folder.clone(), "");
    file.load().unwrap();
    let own = folder.join("backups/regions-before-the-party.yml");
    fs::create_dir_all(own.parent().unwrap()).unwrap();
    fs::write(&own, "mine").unwrap();
    let mut regions = RegionSet::default();
    for minute in 0..=8 * 60 {
        if minute % 20 == 0 {
            let now = now() + Duration::from_secs(minute * 60);
            let mut region = Region::new(RegionId::parse("a").unwrap(), Shape::Nowhere);
            region.priority = i32::try_from(minute).unwrap();
            regions = RegionSet::build([(region, None)]).0;
            assert!(matches!(
                file.save(&regions, now).unwrap(),
                Saved::Done(None)
            ));
        }
    }
    let backups = names(&folder.join("backups"));
    assert_eq!(
        backups,
        [
            "regions-20260801-032000.yml",
            "regions-20260801-042000.yml",
            "regions-20260801-052000.yml",
            "regions-20260801-062000.yml",
            "regions-20260801-072000.yml",
            "regions-before-the-party.yml",
        ]
    );
    // Each one is the file as it was before.
    let old = fs::read_to_string(folder.join("backups").join(&backups[0])).unwrap();
    assert_eq!(region(&loaded(&old).regions, "a").priority, 180);
    assert_eq!(region(&regions, "a").priority, 480);
}

#[test]
fn an_edit_by_hand_is_never_written_over() {
    let folder = folder("store-conflict");
    let mut file = RegionFile::new(folder.clone(), "");
    let path = folder.join(REGIONS);
    file.load().unwrap();
    // A file that appears, one that changes, one that is damaged.
    for edit in ["regions: {}", "regions: {a: {type: global}}", "regions: ["] {
        fs::write(&path, edit).unwrap();
        for _ in 0..2 {
            let saved = file.save(&town(), now()).unwrap();
            assert!(matches!(saved, Saved::Conflict(name) if name == "regions.conflict.yml"));
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), edit);
        let kept = fs::read_to_string(folder.join("regions.conflict.yml")).unwrap();
        assert_eq!(all(&loaded(&kept).regions), all(&town()));
        if file.load().is_ok() {
            assert!(matches!(
                file.save(&town(), now()).unwrap(),
                Saved::Done(None)
            ));
        }
    }
    // Repaired by taking the other file.
    fs::rename(folder.join("regions.conflict.yml"), &path).unwrap();
    assert_eq!(all(&file.load().unwrap().regions), all(&town()));
    assert!(matches!(
        file.save(&town(), now()).unwrap(),
        Saved::Done(None)
    ));
}

#[test]
fn a_file_that_was_only_touched_is_the_same() {
    let folder = folder("store-touched");
    let mut file = RegionFile::new(folder.clone(), "");
    assert!(matches!(
        file.save(&town(), now()).unwrap(),
        Saved::Done(None)
    ));
    let path = folder.join(REGIONS);
    let touched = fs::File::options().write(true).open(&path).unwrap();
    touched.set_modified(now()).unwrap();
    assert!(matches!(
        file.save(&town(), now()).unwrap(),
        Saved::Done(None)
    ));
    // The same length, another content.
    let edited = fs::read_to_string(&path).unwrap().replace("town", "tomb");
    fs::write(&path, edited).unwrap();
    // The clock of the files is too coarse to tell this from the moment of saving.
    let touched = fs::File::options().write(true).open(&path).unwrap();
    touched.set_modified(now()).unwrap();
    assert!(matches!(
        file.save(&town(), now()).unwrap(),
        Saved::Conflict(_)
    ));
}

/// A crash leaves what was done until then. Every step is one of: nothing new, a part of the new
/// file, the whole new one beside the old, the backup as well.
#[test]
fn a_crash_in_the_middle_of_saving_leaves_a_whole_file() {
    let folder = folder("store-crash");
    let old = text(&town());
    let new = text(&loaded(TEXT).regions);
    let path = folder.join(REGIONS);
    for length in (0..=new.len()).step_by(97).chain([new.len()]) {
        fs::write(&path, &old).unwrap();
        fs::write(folder.join("regions.yml.part"), &new.as_bytes()[..length]).unwrap();
        fs::create_dir_all(folder.join("backups")).unwrap();
        fs::write(
            folder.join("backups/regions-20260101-000000.yml.part"),
            "regi",
        )
        .unwrap();
        // The next start.
        let mut file = RegionFile::new(folder.clone(), "");
        let regions = file.load().unwrap().regions;
        assert_eq!(all(&regions), all(&town()));
        assert!(matches!(
            file.save(&regions, now()).unwrap(),
            Saved::Done(None)
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), old);
        assert!(!folder.join("regions.yml.part").exists());
    }
}

#[test]
fn saving_that_fails_leaves_the_old_file() {
    let folder = folder("store-full");
    let mut file = RegionFile::new(folder.clone(), "");
    assert!(matches!(
        file.save(&town(), now()).unwrap(),
        Saved::Done(None)
    ));
    fs::create_dir(folder.join("regions.yml.part")).unwrap();
    assert!(file.save(&RegionSet::default(), now()).is_err());
    assert_eq!(all(&file.load().unwrap().regions), all(&town()));
    // Without room for a backup the regions are saved all the same.
    fs::remove_dir(folder.join("regions.yml.part")).unwrap();
    fs::write(folder.join("backups"), "in the way").unwrap();
    assert!(matches!(
        file.save(&RegionSet::default(), now()).unwrap(),
        Saved::Done(Some(_))
    ));
    assert!(file.load().unwrap().regions.is_empty());
}

#[test]
fn folders_with_a_former_name_are_taken_over_once() {
    let worlds = folder("store-former");
    let put = |file: &str, text: &str| {
        let file = worlds.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    let text = |file: &str| fs::read_to_string(worlds.join(file)).ok();
    let take = |name: &str| take_over(&worlds, name, &format!("world_dimensions_minecraft_{name}"));
    let taken = |from: &[&str], left: &[&str]| TakenOver {
        from: from.iter().map(|name| (*name).to_owned()).collect(),
        left: left.iter().map(|name| (*name).to_owned()).collect(),
    };
    assert_eq!(take("extra").unwrap(), TakenOver::default());

    // Everything, beside what the world has already.
    let former = "world_dimensions_minecraft_extra";
    put(&format!("{former}/regions.yml"), "former");
    put(&format!("{former}/config.toml"), "former");
    put(&format!("{former}/backups/regions-1.yml"), "backup");
    put("extra/config.toml", "own");
    let left = format!("{former}/config.toml");
    assert_eq!(take("extra").unwrap(), taken(&[former], &[&left]));
    assert_eq!(text("extra/regions.yml").as_deref(), Some("former"));
    assert_eq!(
        text("extra/backups/regions-1.yml").as_deref(),
        Some("backup")
    );
    assert_eq!(text("extra/config.toml").as_deref(), Some("own"));
    assert_eq!(text(&left).as_deref(), Some("former"));

    // With regions in both nothing changes.
    let left = format!("{former}/regions.yml");
    put(&left, "later");
    put(&format!("{former}/blacklist.txt"), "later");
    assert_eq!(take("extra").unwrap(), taken(&[], &[&left]));
    assert_eq!(text("extra/regions.yml").as_deref(), Some("former"));
    assert_eq!(text("extra/blacklist.txt"), None);
    assert_eq!(text(&left).as_deref(), Some("later"));

    // A folder that was brought along can have capital letters.
    put("Plots/regions.yml", "brought");
    assert_eq!(take("plots").unwrap(), taken(&["Plots"], &[]));
    assert_eq!(text("plots/regions.yml").as_deref(), Some("brought"));
    assert!(!names(&worlds).contains(&"Plots".to_owned()));
    assert_eq!(take("plots").unwrap(), TakenOver::default());
}

/// A folder of a world whose regions are only a word, which is enough to tell them apart.
struct Home(std::path::PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        Self(folder(name))
    }

    fn put(&self, regions: &str) {
        fs::write(self.0.join(REGIONS), regions).unwrap();
    }

    fn has(&self) -> String {
        fs::read_to_string(self.0.join(REGIONS)).unwrap_or_default()
    }

    /// A world with this identity comes and begins empty if it is another one.
    fn settle(&self, world: u128) -> Settled {
        settle(&self.0, world, true, UNIX_EPOCH).unwrap()
    }

    /// The same if regions go by the name.
    fn keep(&self, world: u128) -> Settled {
        settle(&self.0, world, false, UNIX_EPOCH).unwrap()
    }
}

#[test]
fn regions_follow_the_identity_of_their_world() {
    let place = Home::new("regions-of-an-identity");
    place.put("old");
    fs::create_dir(place.0.join("backups")).unwrap();
    fs::write(place.0.join("config.toml"), "").unwrap();
    // As it is after an update: they belong to the world that is there.
    assert_eq!(place.settle(1), Settled::default());
    assert_eq!(place.settle(1), Settled::default());
    assert_eq!(place.has(), "old");

    let new = place.settle(2);
    assert!(new.aside.is_some() && new.back.is_none());
    assert_eq!(place.has(), "");
    assert!(!place.0.join("backups").exists());
    assert!(place.0.join("config.toml").exists());
    place.put("new");

    let back = place.settle(1);
    assert_eq!((back.back, place.has()), (new.aside, "old".to_owned()));
    assert!(place.0.join("backups").exists());
    assert!(place.settle(2).back.is_some());
    assert_eq!(place.has(), "new");
}

#[test]
fn regions_stay_with_the_name_unless_a_world_starts_empty() {
    let place = Home::new("regions-of-a-name");
    assert_eq!(place.keep(1), Settled::default());
    assert_eq!(place.keep(2), Settled::default(), "nothing to keep");
    place.put("old");
    let kept = Settled {
        is_kept: true,
        ..Settled::default()
    };
    assert_eq!(place.keep(3), kept);
    // A map that is copied afresh each time.
    for world in [3, 4, 5] {
        assert_eq!(place.keep(world), Settled::default());
    }
    assert_eq!(place.has(), "old");

    // The setting changes nothing about the world that is there.
    assert_eq!(place.settle(5), Settled::default());
    let aside = place.settle(6).aside;
    assert!(aside.is_some() && place.has().is_empty());
    place.put("new");
    // Without it nothing comes back by itself, and nothing is lost.
    assert_eq!(place.keep(5), kept);
    assert_eq!(place.has(), "new");
    let taken = take_back(&place.0, 5, None, UNIX_EPOCH).unwrap().unwrap();
    assert_eq!((taken.back, place.has()), (aside, "old".to_owned()));
}

#[test]
fn regions_go_and_come_back_with_a_world_that_was_deleted_on_purpose() {
    let place = Home::new("regions-of-a-deleted-world");
    let part = |gone, next| part(&place.0, gone, next, UNIX_EPOCH).unwrap();
    place.put("first");
    place.keep(1);
    let gone = part(1, None).aside;
    assert!(gone.is_some() && place.has().is_empty());
    // Told once more after a crash.
    assert_eq!(part(1, None), Settled::default());
    // A new world of the name begins empty, and the old one gets its own again.
    assert_eq!(place.keep(2), Settled::default());
    place.put("second");
    assert_eq!(place.keep(2), Settled::default());
    // The next one was there before the news were: it has kept them already.
    assert!(place.keep(3).is_kept);
    let settled = part(2, Some(1));
    assert_eq!((settled.back, place.has()), (gone, "first".to_owned()));
    assert_eq!(place.keep(1), Settled::default());
    assert_eq!(part(2, Some(1)), Settled::default());
    assert_eq!(place.has(), "first");

    // Where a new world starts empty, that has happened before the news.
    let aside = place.settle(2);
    assert!(aside.aside.is_some() && place.has() == "second");
    assert_eq!(part(1, Some(2)), Settled::default());
    // Restored under another name.
    let other = Home::new("regions-of-another-name");
    assert!(bring(&place.0, &other.0, 1).unwrap());
    assert!(!bring(&place.0, &other.0, 1).unwrap());
    other.keep(1);
    assert_eq!(
        (other.has(), place.has()),
        ("first".to_owned(), "second".to_owned())
    );

    // A copy gets the same ones, and keeps its own if it has some.
    let twin = Home::new("regions-of-a-copy");
    twin.keep(9);
    assert!(copy(&other.0, &twin.0, Some(1)).unwrap());
    assert!(!copy(&place.0, &twin.0, None).unwrap());
    let third = Home::new("regions-of-a-later-copy");
    other.settle(4);
    assert!(!copy(&other.0, &third.0, Some(7)).unwrap());
    assert!(copy(&other.0, &third.0, Some(1)).unwrap() && third.has() == "first");
    assert_eq!(
        (twin.keep(9), twin.has()),
        (Settled::default(), "first".to_owned())
    );
}

#[test]
fn regions_put_aside_come_back_for_whoever_asks() {
    let place = Home::new("regions-taken-back");
    place.put("moved");
    place.settle(1);
    let take = |which: Option<&str>| take_back(&place.0, 2, which, UNIX_EPOCH).unwrap();
    let aside = place.settle(2).aside.unwrap();
    assert_eq!(take(Some("../x")), None);
    place.put("begun");
    let taken = take(None).unwrap();
    assert_eq!(
        (taken.back.as_ref(), place.has()),
        (Some(&aside), "moved".to_owned())
    );
    // It belongs to the world now, and once more changes both again.
    assert_eq!(place.settle(2), Settled::default());
    assert_eq!(take(None).unwrap().back, taken.aside);
    assert_eq!(place.has(), "begun");
}

#[test]
fn regions_of_two_worlds_never_mix_however_an_exchange_ends() {
    let name = format!("19700101-000000-{}", soulkit::uuid::write(1));
    let begun = |text: &str| {
        let place = Home::new("regions-half-exchanged");
        fs::create_dir_all(place.0.join(OTHERS).join(&name).join("backups")).unwrap();
        let world = soulkit::uuid::write(1);
        fs::write(
            place.0.join(IDENTITY),
            format!("world: {world}\n{text}: {name}\n"),
        )
        .unwrap();
        place.put("old");
        place
    };
    for text in ["aside", "back"] {
        let place = begun(text);
        place.settle(1);
        assert_eq!(place.has(), "old", "{text}");
        assert!(place.0.join("backups").exists(), "{text}");
        let place = begun(text);
        assert!(place.settle(2).aside.is_some(), "{text}");
        assert_eq!(place.has(), "", "{text}");
        place.settle(1);
        assert_eq!(place.has(), "old", "{text}");
        assert!(place.0.join("backups").exists(), "{text}");
        let place = begun(text);
        assert!(place.keep(2).is_kept, "{text}");
        assert_eq!(place.has(), "old", "{text}");
        assert!(place.0.join("backups").exists(), "{text}");
    }
}

#[test]
fn a_damaged_identity_empties_nothing() {
    let place = Home::new("regions-of-nobody-knows-whom");
    place.put("some");
    for text in ["", "world: x", "world"] {
        fs::write(place.0.join(IDENTITY), text).unwrap();
        assert!(place.settle(1).was_damaged, "{text:?}");
        assert_eq!(place.has(), "some");
        assert_eq!(place.settle(1), Settled::default());
    }
}
