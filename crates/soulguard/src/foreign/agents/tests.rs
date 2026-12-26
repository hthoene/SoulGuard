use soulguard_core::decide::Nobody;
use soulguard_core::region::RegionId;
use soulguard_core::store::read;
use soulguard_core::view::WorldKey;

use super::*;

const ANNA: u128 = 1;
const BEN: u128 = 2;

/// The town with an inn in it and a rule for the whole world.
const REGIONS: &str = r"
regions:
    __global__:
        type: global
        flags: {tnt: deny, greeting: Welcome}
    town:
        type: cuboid
        min: {x: 0, y: 0, z: 0}
        max: {x: 99, y: 99, z: 99}
        flags: {pvp: deny, greeting: Town}
        owners: {unique-ids: [00000000-0000-0000-0000-000000000001]}
    inn:
        type: cuboid
        priority: 5
        min: {x: 0, y: 0, z: 0}
        max: {x: 9, y: 9, z: 9}
        parent: town
        flags: {greeting: Inn, chest-access: allow, entry: deny, entry-group: NON_MEMBERS}
        members: {groups: [staff]}
";

fn world() -> World {
    let key = WorldKey {
        index: 0,
        generation: 1,
    };
    let mut world = World::closed(key, "world");
    world.regions = read("regions.yml", REGIONS).unwrap().regions;
    world.is_open = true;
    world
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 5, 5)
}

fn place(world: &World, x: i32, flags: &[&str], shown: &[&str]) -> Place {
    let is_shown = |number: RegionNo| {
        let region = world.regions.get(number).unwrap();
        shown.is_empty() || shown.contains(&region.id.as_str())
    };
    let around = Around {
        world,
        identity: &Nobody,
        name: &|player| (player == ANNA).then(|| "Anna".to_owned()),
        is_shown: &is_shown,
    };
    let flags: Vec<_> = flags.iter().map(|&flag| flag.to_owned()).collect();
    around.place(at(x), None, &flags).unwrap()
}

/// The texts as the console has them, near enough.
fn say(message: &Message) -> String {
    message.render(&|key| Some(key.to_owned()))
}

fn ask(world: &World, player: u128, deed: &Deed, x: i32) -> May {
    let judged = judge(world, &Nobody, (player, deed), at(x)).unwrap();
    judged.tell(world, (false, None), &say)
}

#[test]
fn a_place_names_owners_and_whose_flag_counts() {
    let world = world();
    let inn = place(&world, 5, &[], &[]);
    let regions: Vec<_> = inn.regions.iter().map(|region| &*region.name).collect();
    assert_eq!(regions, ["inn", "town"]);
    assert_eq!(inn.regions[1].owners, ["Anna"]);
    assert_eq!(inn.regions[0].members, ["g:staff"]);
    let flag = |name: &str| {
        let holds = inn.flags.iter().find(|holds| holds.flag == name).unwrap();
        let region = holds.region.as_deref().unwrap_or_default();
        (holds.value.as_deref(), region, holds.not_counting.join(" "))
    };
    let expected = (Some("Inn"), "inn", "town __global__".to_owned());
    assert_eq!(flag("greeting"), expected);
    assert_eq!(flag("pvp"), (Some("deny"), "town", String::new()));
    assert_eq!(flag("tnt").1, "__global__");

    let one = place(&world, 500, &["enderchest-access", "chest-access"], &[]);
    assert!(one.regions.is_empty());
    let values: Vec<_> = one.flags.iter().map(|one| one.value.as_deref()).collect();
    assert_eq!(values, [Some("allow"), None]);
}

#[test]
fn what_a_player_may_not_look_at_is_not_named() {
    let world = world();
    let told = place(&world, 5, &[], &["inn", "__global__"]);
    assert_eq!(told.regions.len(), 1);
    assert_eq!(told.regions[0].parent, None);
    assert!(told.text.unwrap().starts_with("1 more"));
    let pvp = told.flags.iter().find(|holds| holds.flag == "pvp").unwrap();
    assert_eq!((pvp.value.as_deref(), &pvp.region), (Some("deny"), &None));
    let texts = format!("{:?}", told.flags);
    assert!(!texts.contains("town"), "{texts}");

    let may = |behind: &'static str| move |node: &str| node.strip_prefix(INFO) == Some(behind);
    let town = RegionId::parse("town").unwrap();
    let town = world.regions.find(&town).unwrap();
    let sees = |player, behind| sees(&world, town, (player, &Nobody), &may(behind));
    assert!(sees(BEN, "") && sees(BEN, ".town"));
    assert!(sees(ANNA, ".own.town"));
    assert!(!sees(BEN, ".own.town"));
}

#[test]
fn a_deed_is_decided_as_on_the_server() {
    let world = world();
    let told = |player, deed, x| {
        let may = ask(&world, player, deed, x);
        (
            may.allowed,
            may.region.unwrap_or_default(),
            may.flag.unwrap_or_default(),
        )
    };
    let named = |region: &str, flag: &str| (region.to_owned(), flag.to_owned());
    let expected = |allowed, region, flag| {
        let (region, flag) = named(region, flag);
        (allowed, region, flag)
    };
    assert_eq!(told(BEN, &Deed::Break, 5), expected(false, "inn", ""));
    assert_eq!(told(ANNA, &Deed::Break, 5), expected(true, "inn", ""));
    assert_eq!(
        told(BEN, &Deed::Open, 5),
        expected(true, "inn", "chest-access")
    );
    assert_eq!(
        told(ANNA, &Deed::HurtPlayer, 5),
        expected(false, "town", "pvp")
    );
    assert_eq!(told(BEN, &Deed::Enter, 5), expected(false, "inn", "entry"));
    assert_eq!(told(ANNA, &Deed::Enter, 5), expected(true, "", ""));
    assert!(told(BEN, &Deed::Break, 500).0);
    let judged = judge(&world, &Nobody, (BEN, &Deed::Break), at(5)).unwrap();
    let passing = judged.tell(&world, (true, None), &say);
    assert!(passing.allowed && passing.passes);
    let lacking = judged.tell(&world, (true, Some("build.break".to_owned())), &say);
    assert!(!lacking.allowed && lacking.why.contains("build.break"));
    assert!(judge(&world, &Nobody, (BEN, &Deed::Other("fly".into())), at(5)).is_err());
}

#[test]
fn flags_are_explained() {
    assert!(GUIDE.chars().count() <= soulkit_api::tools::MOST_GUIDE);
    let found = meanings(Some("Chest"), &say).flags;
    let chest = found.iter().find(|flag| flag.name == "chest-access");
    assert!(chest.unwrap().values.is_some());
    assert!(found.len() < Flag::all().count());
    let mut all = meanings(None, &say).flags;
    // Another test adds flags without a word about them.
    all.retain(|flag| flag.plugin.is_none());
    assert!(
        all.iter()
            .all(|flag| !flag.about.is_empty() && flag.values.is_none())
    );
}
