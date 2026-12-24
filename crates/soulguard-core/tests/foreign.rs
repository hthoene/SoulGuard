//! Values of flags in files whose plugin comes later, or never again.

use soulguard_core::flag::{Flag, Group, New, State, Value};
use soulguard_core::region::{Region, RegionId};
use soulguard_core::set::RegionSet;
use soulguard_core::store::{Loaded, read, read_again, write};

const TEXT: &str = r#"
regions:
    town:
        type: cuboid
        min: {x: 0, y: 0, z: 0}
        max: {x: 9, y: 9, z: 9}
        flags: {job-pay: deny, job-pay-group: MEMBERS, job-worth: 2.5, job-names: ["a, b", c],
            job-place: {world: world, x: 1.5, y: 64.0, z: -3.0, pitch: 0.0, yaw: 90.0},
            job-note: "it's:\nfine", pvp: deny, job-level: many, nobodys: {deep: [1, '2']}}
    inn:
        type: global
        parent: town
        flags: {job-level: 3, job-note-group: [x], job-note: hello}
    twin:
        type: global
        flags: {job-pay: allow}
    double:
        type: global
        flags: {job-pay: allow}
"#;

#[allow(clippy::expect_used, reason = "a failure ends the test")]
fn load(text: &str) -> RegionSet {
    let loaded = read("regions.yml", text);
    loaded.expect("a readable file").regions
}

#[allow(clippy::expect_used, reason = "a failure ends the test")]
fn text(regions: &RegionSet) -> String {
    let mut out = Vec::new();
    write(regions, &mut out).expect("writing into memory");
    String::from_utf8(out).expect("a text")
}

#[allow(clippy::expect_used, reason = "a failure ends the test")]
fn region<'a>(regions: &'a RegionSet, name: &str) -> &'a Region {
    let number = regions.find(&RegionId::parse(name).expect("a name"));
    regions
        .get(number.expect("the region"))
        .expect("the region")
}

#[test]
fn values_wait_for_their_flag_and_outlive_it() {
    let before = load(TEXT);
    let written = text(&before);
    assert_eq!(text(&load(&written)), written);
    assert_eq!(region(&before, "town").flags.unread().len(), 8);

    let flags = [
        ("job-pay", "state"),
        ("job-worth", "decimal"),
        ("job-names", "list"),
        ("job-place", "place"),
        ("job-note", "text"),
        ("job-level", "whole"),
    ];
    let flags = flags.map(|(name, kind)| {
        let new = New {
            name,
            kind,
            plugin: "my-jobs",
            ..New::default()
        };
        Flag::add(&new).expect("a new flag").0
    });
    let [pay, worth, names, place, note, level] = flags;
    let all = flags.into_iter().collect();
    let Loaded { regions, problems } = read_again("regions.yml", &before, &all).expect("values");

    let town = &region(&regions, "town").flags;
    assert_eq!(
        (town.state(pay), town.group(pay)),
        (Some(State::Deny), Group::Members)
    );
    assert_eq!(town.get(worth), Some(Value::Decimal(2.5)));
    assert_eq!(town.get(note), Some(Value::Text("it's:\nfine".into())));
    assert!(matches!(town.value(names), Some(Value::List(list)) if list.len() == 2));
    assert!(matches!(town.value(place), Some(Value::Place(place)) if place.at[2] < -2.0));
    // Of the wrong kind, and of nobody.
    let unread: Vec<_> = town
        .unread()
        .iter()
        .map(|entry| (&*entry.key, &*entry.text))
        .collect();
    assert_eq!(
        unread,
        [("nobodys", "{deep: [1, '2']}"), ("job-level", "many")]
    );
    let inn = &region(&regions, "inn").flags;
    assert_eq!(inn.get(level), Some(Value::Whole(3)));
    // Nobody can say for whom it is meant.
    assert!(!inn.has(note) && inn.unread().len() == 2);
    let mut wrong: Vec<_> = problems
        .iter()
        .map(|problem| (&*problem.key, problem.line))
        .collect();
    wrong.sort();
    assert_eq!(
        wrong,
        [
            ("inn.flags.job-note-group", None),
            ("town.flags.job-level", None)
        ]
    );

    // One new state: the old one is as it was, and equal flags stay shared.
    assert!(!region(&before, "town").flags.has(pay));
    assert!(regions.used().has(pay) && !before.used().has(pay));
    assert_eq!(
        region(&regions, "twin").flags,
        region(&regions, "double").flags
    );
    // Reading the file now comes to the same.
    let anew = load(&written);
    for name in ["town", "inn", "twin", "double"] {
        let [one, other] = [&regions, &anew].map(|regions| {
            let mut flags = region(regions, name).flags.clone();
            let mut unread = flags.unread().to_vec();
            unread.sort_by(|a, b| a.key.cmp(&b.key));
            flags.set_unread(unread);
            flags
        });
        assert_eq!(one, other, "{name}");
    }
    let again = read_again("regions.yml", &regions, &all).expect("wrong values");
    assert!(again.regions.is_same(&regions) && again.problems.len() == 2);

    // A start without the plugin: under other names nobody knows them.
    let after = text(&regions).replace("job-", "gone-");
    let without = load(&after);
    assert!(!without.used().has(pay));
    assert_eq!(text(&load(&text(&without))), text(&without));
    let sorted = |text: &str| {
        let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
        lines.sort();
        lines
    };
    assert_eq!(sorted(&text(&without)), sorted(&after));
    let back = load(&text(&without).replace("gone-", "job-"));
    assert_eq!(region(&back, "twin").flags, region(&regions, "twin").flags);
    assert_eq!(region(&back, "town").flags.get(place), town.get(place));
    let nothing = read_again("regions.yml", &without, &all);
    assert!(nothing.is_none());
}
