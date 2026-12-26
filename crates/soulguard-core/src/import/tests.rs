//! Old folders written by hand, as the original writes them.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use soulkit::files::Problem;
use soulkit::testing::{Rng, folder};

use super::*;
use crate::flag::Value;
use crate::region::{Region, RegionId};
use crate::set::RegionSet;
use crate::settings::{self, Settings};
use crate::store::{REGIONS, read};
use crate::view::{View, World, WorldKey};

/// A folder of plugins with the old one, and the worlds of a server.
struct Server {
    old: PathBuf,
    own: PathBuf,
    view: View,
}

impl Server {
    fn new(name: &str) -> Self {
        let plugins = folder(name);
        let mut view = View::default();
        for (index, name) in (0..).zip(["world", "world_nether"]) {
            let key = WorldKey {
                index,
                generation: 1,
            };
            let mut world = World::closed(key, name);
            world.is_open = true;
            view.insert(world);
        }
        Self {
            old: plugins.join("WorldGuard"),
            own: plugins.join("soulguard"),
            view,
        }
    }

    fn write(&self, file: &str, text: &str) -> &Self {
        let path = self.old.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        self
    }

    fn put(&mut self, world: &str, text: &str) {
        let key = self.view.find(world).unwrap().key;
        self.view.world_mut(key).unwrap().regions = set(text);
    }

    fn plan_with(&self, named: &Named) -> Result<Plan, Stop> {
        let old = Old::open(&self.old).map_err(Stop::Files)?;
        Plan::new(&old, &self.own, &self.view, named)
    }

    fn plan(&self) -> Plan {
        self.plan_with(&Named::new()).unwrap()
    }

    fn settings(&self) -> Settings {
        Settings::clone(&settings::load(&self.own).0.get())
    }
}

fn set(text: &str) -> RegionSet {
    read("", text).unwrap().regions
}

fn region<'a>(regions: &'a RegionSet, id: &str) -> Option<&'a Region> {
    regions.get(regions.find(&RegionId::parse(id).unwrap())?)
}

fn cuboid(name: &str, more: &str) -> String {
    format!(
        "  {name}: {{type: cuboid, min: {{x: 0, y: 0, z: 0}}, max: {{x: 9, y: 9, z: 9}}{more}}}\n"
    )
}

/// What is lost of the settings: the line, the key and the reason.
fn shown(problems: &[Problem]) -> Vec<String> {
    let shown = problems.iter().map(|problem| {
        let line = problem.line.unwrap_or_default();
        let what = problem.what.render(&|_| None);
        format!("{}:{line} {} {what}", problem.file, problem.key)
    });
    shown.collect()
}

fn lost(merged: &Merged) -> Vec<String> {
    let line = |lost: &Lost| {
        let regions: Vec<_> = lost.regions.iter().map(RegionId::as_str).collect();
        let why = lost.why.render(&|_| None);
        format!("{} {why} {}", lost.what, regions.join(","))
    };
    merged.lost.iter().map(line).collect()
}

#[test]
fn settings_find_their_place_and_the_others_are_named() {
    let server = Server::new("import-settings");
    server.write(
        "config.yml",
        "\
# A comment.
regions:
    high-frequency-flags: yes
    max-claim-volume: 5000
    wand: STICK
    sql: {use: false, dsn: 'jdbc:x'}
    max-region-count-per-player: {default: 3, 'vip+': 20, wrong: many}
    fake-player-build-override: true
    uuid-migration: {keep-names-that-lack-uuids: false}
summary-on-start: false
custom-metrics-charts: true
fire:
    disable-fire-spread-blocks: [OAK_PLANKS, 'minecraft:bookshelf', 'a b']
dynamics:
    disable-ice-melting: true
    disable-leaf-decay: perhaps
    snow-fall-blocks:
build-permission-nodes: {enable: true, deny-message: Never!}
blacklist: {use-as-whitelist: true, logging: {file: {enable: true, open-files: 20, path: 'worldguard/logs/%Y-%m-%d.log'}, database: {dsn: x}}}
somebody-elses: 5
switched-off: false
regions.enable: false
op-permissions: true
",
    );
    let plan = server.plan();
    assert_eq!(
        shown(&plan.lost),
        [
            "WorldGuard/config.yml:7 regions.max-region-count-per-player import.why.wrong",
            "WorldGuard/config.yml:10 summary-on-start import.why.statistics",
            "WorldGuard/config.yml:13 fire.disable-fire-spread-blocks import.why.wrong",
            "WorldGuard/config.yml:16 dynamics.disable-leaf-decay import.why.wrong",
            "WorldGuard/config.yml:19 blacklist.logging.file.open-files import.why.inner",
            "WorldGuard/config.yml:20 somebody-elses import.why.unknown",
        ]
    );
    assert_eq!(plan.settings.len(), 1);
    assert_eq!(
        plan.settings[0].at_start().collect::<Vec<_>>(),
        Vec::<&str>::new()
    );
    assert_eq!(plan.settings[0].write().unwrap(), Vec::<String>::new());
    let new = server.settings();
    let mut expected = Settings::default();
    expected.regions.enable = false;
    expected.regions.high_frequency_flags = true;
    expected.regions.max_claim_volume = 5000;
    expected.regions.wand = "minecraft:stick".to_owned();
    expected.regions.max_region_count_per_player =
        [("default".to_owned(), 3), ("vip+".to_owned(), 20)].into();
    expected.regions.uuid_migration.keep_names_that_lack_uuids = false;
    expected.fire.disable_fire_spread_blocks = vec![
        "minecraft:oak_planks".to_owned(),
        "minecraft:bookshelf".to_owned(),
    ];
    expected.dynamics.disable_ice_melting = true;
    expected.blacklist.use_as_whitelist = true;
    expected.build_permission_nodes.enable = true;
    expected.build_permission_nodes.deny_message = "Never!".to_owned();
    expected.blacklist.logging.file.enable = true;
    assert_eq!(new, expected);

    let again = server.plan();
    assert!(again.settings.is_empty(), "{:?}", again.settings);
}

#[test]
fn the_settings_for_extra_flags_come_along() {
    let server = Server::new("import-extra");
    let read = |text: &str| {
        server.write("config-wgefp.yml", text);
        let plan = server.plan();
        let new = plan.settings.first().map(|new| new.values.clone());
        (new.unwrap_or_default(), shown(&plan.lost))
    };
    let usual = "\
godmode: {auto-give-godmode-region-left: false}
allow-block-break-settings: {waterlogged-material-check: both}
all-flags-control: {fly: true, hide-players: false, check-order: allow-first}
";
    assert_eq!(read(usual), (vec![], vec![]));
    server.write("messages-wgefp.yml", "");
    let (new, lost) = read(
        "\
godmode:
  auto-give-godmode-region-left: true
all-flags-control:
  console-command-timer: true
  deny-mob-spawn: false
  frostwalker: off
  teleport-on-exit-ignore-teleports: false
  fly: perhaps
  check-order: deny-first
allow-block-place: {require-membership: true}
allow-block-break-settings: {waterlogged-material-check: perhaps}
permit-workbenches: {permit-all-includes-enderchest: true, permit-workbench-block-placement-too: true}
keep-inventory-settings:
  combat-log-restore: false
other: 1
",
    );
    let off = r#"["hide-players", "console-command-repeat", "deny-mobspawn", "frostwalker"]"#;
    let expected = [
        ("extra-flags.allow-block-place-needs-membership", "true"),
        ("extra-flags.check-order", "\"deny-first\""),
        ("extra-flags.godmode-returns", "true"),
        ("extra-flags.permit-all-includes-enderchest", "true"),
        ("extra-flags.permit-workbenches-also-placing", "true"),
        ("extra-flags.switched-off", off),
        ("extra-flags.teleport-on-exit-ignores-teleports", "false"),
    ];
    assert_eq!(
        new,
        expected.map(|(key, value)| (key.to_owned(), value.to_owned()))
    );
    let file = "WorldGuard/config-wgefp.yml";
    assert_eq!(
        lost,
        [
            format!("{file}:8 all-flags-control.fly import.why.wrong"),
            format!(
                "{file}:11 allow-block-break-settings.waterlogged-material-check import.why.wrong"
            ),
            format!("{file}:14 keep-inventory-settings.combat-log-restore import.why.other-plugin"),
            format!("{file}:15 other import.why.unknown"),
            "WorldGuard/messages-wgefp.yml:0  import.why.extra-messages".to_owned(),
        ]
    );
}

#[test]
fn worlds_get_only_what_differs_there_and_what_an_admin_has_set_stays() {
    let server = Server::new("import-worlds");
    server
        .write(
            "config.yml",
            "mobs: {disable-snowman-trails: true}\nignition: {block-lighter: true}",
        )
        .write(
            "worlds/world/config.yml",
            "ignition: {block-lighter: false}\nregions: {announce-bypass-status: true}\n\
            protection: {use-max-priority-association: true}\nphysics: {no-physics-sand: true}",
        );
    let here = server.own.join("worlds/world");
    fs::create_dir_all(&here).unwrap();
    let mine = "# Mine.\nregions.wand = \"bone\"\nphysics.no-physics-gravel = true\n";
    fs::write(here.join(settings::FILE), mine).unwrap();
    fs::write(
        server.own.join(settings::FILE),
        "regions.max-claim-volume = 5\n",
    )
    .unwrap();
    server.write("config.yml", "mobs: {disable-snowman-trails: true}\nignition: {block-lighter: true}\nregions: {max-claim-volume: 7}");

    let plan = server.plan();
    assert_eq!(
        shown(&plan.lost),
        [
            "config.toml:0 regions.max-claim-volume import.why.set",
            "WorldGuard/worlds/world/config.yml:2 regions.announce-bypass-status common.config.only-main",
        ]
    );
    for file in &plan.settings {
        assert_eq!(file.write().unwrap(), Vec::<String>::new());
    }
    let settings = server.settings();
    assert!(settings.mobs.disable_snowman_trails && settings.ignition.block_lighter);
    assert_eq!(settings.regions.max_claim_volume, 5);
    let (world, _, problems) = settings::load_world(&settings, &here, "");
    assert_eq!(problems, []);
    assert!(!world.ignition.block_lighter && world.mobs.disable_snowman_trails);
    assert!(world.protection.use_max_priority_association);
    assert!(world.physics.no_physics_sand && world.physics.no_physics_gravel);
    let text = fs::read_to_string(here.join(settings::FILE)).unwrap();
    assert!(
        text.starts_with("# Mine.\n") && text.contains("wand = \"bone\""),
        "{text}"
    );
    assert!(server.plan().settings.is_empty());
}

#[test]
fn regions_come_with_everything_and_their_losses_are_named() {
    let server = Server::new("import-regions");
    let regions = [
        "regions:\n",
        "  __global__: {type: global, priority: 0, flags: {}, owners: {}}\n",
        &cuboid(
            "Town",
            ", priority: 5, owners: {players: [anna], groups: [staff]}",
        ),
        &cuboid(
            "inn",
            ", parent: Town, flags: {worth: 5, pvp: perhaps, chorus-fruit-teleport: deny}",
        ),
        &cuboid(
            "mill",
            ", parent: nowhere, flags: {worth: 6, spawn: {world: old, x: 1.5, y: 2.0, z: 3.0}}",
        ),
        &cuboid(
            "far",
            ", flags: {teleport: {world: moon, x: 1.5, y: 2.0, z: 3.0}, \
             entry-max-level: 9 %wgefp_players_in_region_inn%}",
        ),
        &cuboid(
            "odd",
            ", flags: {build: allow, build-group: NONE, use: deny, use-group: NONE, \
             command-on-entry: [], command-on-exit: ['/\"tell @s {a', '/b}\"'], \
             join-location: {world: old, x: 1.5, y: 2.0, z: 3.0}}",
        ),
    ];
    server.write("worlds/old/regions.yml", &regions.concat());
    server.write(
        "worlds/old/blacklist.txt",
        "# Ours.\n\n[tnt]\non-place=deny\non-fly=deny\n",
    );
    assert_eq!(server.plan().without_world, ["old"]);

    let named = vec![("old".to_owned(), Some(Arc::from("world")))];
    let plan = server.plan_with(&named).unwrap();
    assert_eq!(
        shown(&plan.lost),
        ["WorldGuard/worlds/old/blacklist.txt:5 on-fly listed.unknown-key"]
    );
    let [list] = &plan.blacklists[..] else {
        panic!("one blacklist: {:?}", plan.blacklists)
    };
    assert_eq!((&*list.world, list.sections), ("world", 1));
    list.write().unwrap();
    let text = fs::read_to_string(server.own.join("worlds/world/blacklist.txt")).unwrap();
    assert_eq!(text, "# Ours.\n\n[tnt]\non-place=deny\n# on-fly=deny\n");
    let again = server.plan_with(&named).unwrap();
    assert!(again.blacklists.is_empty() && again.lost.is_empty());
    server.write("worlds/old/blacklist.txt", "[tnt]\non-place=log\n");
    let again = server.plan_with(&named).unwrap();
    assert!(again.blacklists.is_empty());
    assert_eq!(
        shown(&again.lost),
        ["WorldGuard/worlds/old/blacklist.txt:0  import.why.blacklist"]
    );
    let [world] = &plan.worlds[..] else {
        panic!("one world: {:?}", plan.worlds)
    };
    // A region for the whole world that says nothing is none.
    assert_eq!((&*world.name, world.after.added), ("world", 5));
    assert_eq!(
        lost(&world.after),
        [
            "build import.region.flag-value odd",
            "build-group import.region.flag-value odd",
            "chorus-fruit-teleport import.region.waits inn",
            "command-on-exit import.region.cut-command odd",
            "owners import.region.names Town",
            "parent import.region.no-parent mill",
            "priority import.region.below-parent inn",
            "pvp import.region.flag-value inn",
            "teleport import.region.no-world far",
            "use-group import.region.flag-value odd",
            "worth import.region.unknown-flag inn,mill",
        ]
    );
    let all = &world.after.regions;
    let spawn = region(all, "mill").unwrap().flags.get(crate::flag::SPAWN);
    let Some(Value::Place(spawn)) = spawn else {
        panic!("{spawn:?}")
    };
    assert_eq!((&*spawn.world, spawn.at), ("world", [1.5, 2.0, 3.0]));
    // For whom it was allowed is not known, so it is allowed for nobody.
    let odd = &region(all, "odd").unwrap().flags;
    assert!(!odd.has(crate::flag::BUILD) && odd.has(crate::flag::USE));
    // The add-on leaves an empty list behind where somebody has taken a flag away.
    assert!(!odd.has(crate::flag::COMMAND_ON_ENTRY));
    let joins = odd.get(crate::flag::JOIN_LOCATION);
    assert!(matches!(joins, Some(Value::Place(place)) if &*place.world == "world"));
    let far = &region(all, "far").unwrap().flags;
    let most = far
        .get(crate::flag::ENTRY_MAX_LEVEL)
        .map(|level| level.to_string());
    let ours = "9 %soulguard_players_in_region_inn%";
    assert_eq!(most.as_deref(), Some(ours));
}

#[test]
fn regions_that_are_here_already_stay_and_nothing_hangs_on_a_stranger() {
    let mut server = Server::new("import-merge");
    let town = cuboid("town", "");
    let regions = [
        "regions:\n",
        &town,
        &cuboid("shop", ", parent: town"),
        &cuboid("room", ", parent: shop"),
        &cuboid("mill", ""),
        &cuboid("lake", ", flags: {swim: deny}"),
    ];
    server.write("worlds/world/regions.yml", &regions.concat());
    let stranger = cuboid("town", ", owners: {players: [ben]}");
    let here = [
        "regions:\n",
        &stranger,
        &cuboid("own", ""),
        &cuboid("mill", ""),
    ];
    server.put("world", &here.concat());
    let plan = server.plan();
    let after = &plan.worlds[0].after;
    assert_eq!((after.added, after.same, after.regions.len()), (1, 1, 4));
    assert_eq!(
        lost(after),
        [
            " import.region.differs town",
            " import.region.other-parent room,shop",
            "swim import.region.unknown-flag lake",
        ]
    );
    assert_eq!(
        region(&after.regions, "town").unwrap().owners.names().len(),
        1
    );

    // What came over is the same after it went through our file.
    let mut file = Vec::new();
    crate::store::write(&after.regions, &mut file).unwrap();
    server.put("world", &String::from_utf8(file).unwrap());
    let again = server.plan();
    let after = &again.worlds[0].after;
    assert_eq!((after.added, after.same, after.regions.len()), (0, 2, 4));
    assert!(after.regions.is_same(&again.worlds[0].before));
}

#[test]
fn a_broken_file_or_a_database_stops_everything() {
    let stopped = |server: &Server| match server.plan_with(&Named::new()) {
        Err(Stop::Files(problems)) => shown(&problems),
        other => panic!("{other:?}"),
    };
    let server = Server::new("import-broken");
    server
        .write("config.yml", "regions:\n  sql:\n    use: true\n")
        .write(
            "worlds/world/regions.yml",
            "regions:\n  a: {type: cuboid}\n",
        );
    assert_eq!(
        stopped(&server),
        [
            "WorldGuard/config.yml:3 regions.sql.use import.why.sql",
            "WorldGuard/worlds/world/regions.yml:2 a store.no-place",
        ]
    );
    server.write("config.yml", "regions: {a: [}\n");
    server.write("worlds/world/config.yml", "- a\n");
    let told = stopped(&server);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(
        told[0].starts_with("WorldGuard/config.yml:1  common.config.syntax"),
        "{told:?}"
    );

    // Our own file is not written over either.
    let server = Server::new("import-own-broken");
    server.write("config.yml", "ignition: {block-lighter: true}");
    fs::create_dir_all(&server.own).unwrap();
    fs::write(server.own.join(settings::FILE), "regions = ").unwrap();
    assert!(stopped(&server)[0].starts_with("config.toml:1  common.config.syntax"));

    let mut server = Server::new("import-closed");
    server.write("worlds/world/regions.yml", "regions: {}\n");
    let key = server.view.find("world").unwrap().key;
    server.view.world_mut(key).unwrap().is_open = false;
    let stop = server.plan_with(&Named::new());
    assert!(matches!(stop, Err(Stop::Closed(_))));
    assert!(server.plan_with(&vec![("world".to_owned(), None)]).is_ok());
}

#[test]
fn damaged_settings_do_no_harm() {
    let text = "regions:\n  wand: &a 'x'\n  max-region-count-per-player: {default: 7, *a : [1]}\n\
        host-keys: {}\nfire: {lava-spread-blocks: [a, {b: c}, ~, 1.5]}\n";
    let mut random = Rng::new(81);
    let mut below = |end: usize| random.below(u32::try_from(end).unwrap()) as usize;
    for _ in 0..3000 {
        let mut bytes = text.as_bytes().to_vec();
        for _ in 0..=below(3) {
            let at = below(bytes.len().max(1));
            match below(3) {
                _ if bytes.is_empty() => {}
                0 => drop(bytes.remove(at)),
                1 => bytes[at] = b":{}[]-,\n #&*'\"~1"[below(16)],
                _ => bytes.truncate(at.max(1)),
            }
        }
        let text = String::from_utf8(bytes).unwrap();
        if let Ok(options) = options::Options::read("", &text) {
            let mut lost = Vec::new();
            options.over(&Settings::default(), options::Of::Server, &mut lost);
        }
    }
}

#[test]
fn an_old_folder_is_recognised_by_what_is_in_it() {
    let server = Server::new("import-find");
    let places = || [server.own.clone(), server.old.clone()];
    fs::create_dir_all(&server.old).unwrap();
    assert_eq!(find(places()), None);
    server.write("worlds/world/regions.yml", "regions: {}");
    assert_eq!(find(places()).as_deref(), Some(Path::new(&server.old)));
    assert!(server.old.join("worlds/world").join(REGIONS).exists());
    let plan = server.plan();
    assert!(plan.worlds[0].after.is_nothing() && plan.settings.is_empty());
    assert_eq!(plan.lost, []);
}
