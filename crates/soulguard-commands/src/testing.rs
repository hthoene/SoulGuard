//! A small server for the tests of the commands: two worlds, a few players, and senders in it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

use soulguard_core::decide::Identity;
use soulguard_core::flag::Flag;
use soulguard_core::region::{People, Person, Region, RegionId, Shape};
use soulguard_core::settings::{self, Settings};
use soulguard_core::view::{View, World, WorldKey};
use soulkit::command::caller::OnlinePlayer;
use soulkit::command::spec::all;
use soulkit::config;
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::pos::{BlockBox, BlockPos};
use soulkit::report::{AboutServer, Troubles};
use soulkit::testing::{English, Somebody, type_line};

use crate::seen::{Edit, Location, NoPlayer, Renewed, Seen, Server, Whereabouts};
use crate::{COMMANDS, Effect, Running, SoulGuard};

/// A player who is not online. Anna has the UUID 1, Ben 2, and both are.
pub const KIM: u128 = 7;

const WORLD: WorldKey = key(0);
const ANNA_AT: [f64; 3] = [10.5, 64.0, -4.5];

fn player(id: u128, name: &str) -> OnlinePlayer {
    let name = name.to_owned();
    OnlinePlayer { id, name }
}

const fn key(index: u32) -> WorldKey {
    WorldKey {
        index,
        generation: 1,
    }
}

/// The texts as players see them.
pub fn english() -> English {
    English::read(
        "soulguard",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang"),
    )
}

/// The worlds `world` and `world_nether`. Copies are the same server.
#[derive(Clone)]
pub struct Town(Arc<Mutex<State>>);

struct State {
    view: View,
    selection: Option<String>,
    groups: Option<Vec<String>>,
    bypass: bool,
    is_spectator: bool,
    backups: usize,
    warnings: Vec<Message>,
    folder: PathBuf,
    report: String,
    others: Vec<(OnlinePlayer, WorldKey, [f64; 3])>,
    announced: Vec<Message>,
    flushed: Vec<u128>,
    running: Running,
}

impl Town {
    pub fn new() -> Self {
        let mut view = View::default();
        for (index, name) in (0..).zip(["world", "world_nether"]) {
            let mut world = World::closed(key(index), name);
            world.is_open = true;
            view.insert(world);
        }
        Self(Arc::new(Mutex::new(State {
            view,
            selection: None,
            groups: Some(vec!["staff".to_owned()]),
            bypass: true,
            is_spectator: false,
            backups: 0,
            warnings: Vec::new(),
            folder: PathBuf::new(),
            report: String::new(),
            others: vec![(player(2, "Ben"), WORLD, ANNA_AT)],
            announced: Vec::new(),
            flushed: Vec::new(),
            running: Running::default(),
        })))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap()
    }

    fn seen(&self) -> Seen {
        let state = self.state();
        Seen {
            view: Arc::new(state.view.clone()),
            server: Arc::new(self.clone()),
            running: state.running.clone(),
        }
    }

    /// A player in `world` with all permissions.
    pub fn anna(&self) -> Somebody<SoulGuard> {
        self.among_others(Somebody::player(self.seen()))
    }

    pub fn console(&self) -> Somebody<SoulGuard> {
        self.among_others(Somebody::console(self.seen()))
    }

    fn among_others(&self, mut who: Somebody<SoulGuard>) -> Somebody<SoulGuard> {
        let state = self.state();
        who.others = state.others.iter().map(|other| other.0.clone()).collect();
        who
    }

    /// Who is in the game besides Anna: the name, the number of the world, and how many blocks
    /// away from her.
    pub fn online(&self, others: &[(&str, u32, i32)]) {
        let others = (10..).zip(others).map(|(id, &(name, world, away))| {
            let [x, y, z] = ANNA_AT;
            (player(id, name), key(world), [x + f64::from(away), y, z])
        });
        self.state().others = others.collect();
    }

    /// What everybody was told.
    pub fn announced(&self) -> Vec<String> {
        let english = english();
        let announced = &self.state().announced;
        announced.iter().map(|line| english.text(line)).collect()
    }

    /// Of whom everything was forgotten last.
    pub fn flushed(&self) -> Vec<u128> {
        self.state().flushed.clone()
    }

    /// The last file written.
    pub fn written(&self) -> String {
        self.state().report.clone()
    }

    /// Anna with these permissions only, as far as the commands ask for others.
    pub fn anna_with(&self, nodes: &[&str]) -> Somebody<SoulGuard> {
        let flags = [
            "use.deny",
            "use.allow",
            "use.unset",
            "greeting.unset",
            "command-on-exit",
            "command-on-exit./sayhi",
            "console-command-on-entry",
            "console-command-on-entry./sayhi",
        ];
        let flags = flags.map(|flag| format!("soulguard.region.flag.flags.{flag}"));
        let players = ["god", "heal", "slay"].map(|name| format!("soulguard.{name}.other"));
        let others = [
            "flag.regions",
            "select",
            "list.own",
            "bypass",
            "teleportcenter",
            "unlimited",
        ];
        let others = others.map(|node| format!("soulguard.region.{node}"));
        let commands = all(COMMANDS).map(|command| command.permission.to_owned());
        let view = self.state().view.clone();
        let regions = view.worlds().flat_map(|world| world.regions.iter());
        let ids: Vec<_> = regions
            .map(|(_, region)| region.id.as_str().to_lowercase())
            .collect();
        let mut anna = self.anna();
        for node in commands.chain(flags).chain(others).chain(players) {
            for id in &ids {
                for through in ["", "own.", "member."] {
                    anna = anna.without(&format!("{node}.{through}{id}"));
                }
            }
            anna = anna.without(&node);
        }
        for node in nodes {
            anna.denied.remove(*node);
        }
        anna
    }

    /// A cube in `world`.
    pub fn region(&self, id: &str, from: i32, to: i32) {
        let corner = |n| BlockPos::new(n, n, n);
        let shape = Shape::Box(BlockBox::new(corner(from), corner(to)));
        let region = Region::new(RegionId::parse(id).unwrap(), shape);
        let mut state = self.state();
        let world = state.view.world_mut(WORLD).unwrap();
        world.regions.insert(region).unwrap();
    }

    /// What the plugin for selections answers; `None` without one.
    pub fn select(&self, selection: Option<&str>) {
        self.state().selection = selection.map(str::to_owned);
    }

    pub fn without_groups(&self) {
        self.state().groups = None;
    }

    /// Lets Anna be a spectator.
    pub fn watch(&self) {
        self.state().is_spectator = true;
    }

    /// How many copies of files have been made.
    pub fn backups(&self) -> usize {
        self.state().backups
    }

    /// What the console was told.
    pub fn warnings(&self) -> Vec<String> {
        let english = english();
        let warnings = &self.state().warnings;
        warnings.iter().map(|what| english.text(what)).collect()
    }

    /// Gives the plugin a folder.
    pub fn lies_in(&self, folder: &Path) {
        self.state().folder = folder.to_owned();
    }

    /// The last file for an admin.
    pub fn report(&self) -> String {
        self.state().report.clone()
    }

    pub fn close(&self) {
        self.state().view.world_mut(WORLD).unwrap().is_open = false;
    }

    /// Asks something of `world` as it is.
    pub fn look<R>(&self, ask: impl FnOnce(&World) -> R) -> R {
        let view = self.state().view.clone();
        ask(view.world(WORLD).unwrap())
    }

    pub fn settings(&self, change: impl FnOnce(&mut Settings)) {
        let mut state = self.state();
        let world = state.view.world_mut(WORLD).unwrap();
        change(Arc::make_mut(&mut world.settings));
    }

    /// Everything a region of `world` is and says.
    pub fn show(&self, id: &str) -> String {
        let state = self.state();
        let regions = &state.view.world(WORLD).unwrap().regions;
        let Some(number) = regions.find(&RegionId::parse(id).unwrap()) else {
            return "none".to_owned();
        };
        let region = regions.get(number).unwrap();
        let mut out = region.id.to_string();
        match region.shape.bounds() {
            Some(area) => {
                for at in [area.min(), area.max()] {
                    write!(out, " {},{},{}", at.x, at.y, at.z).unwrap();
                }
            }
            None => out.push_str(" nowhere"),
        }
        if region.priority != 0 {
            write!(out, " priority {}", region.priority).unwrap();
        }
        if let Some(parent) = regions.parent(number) {
            write!(out, " parent {}", regions.get(parent).unwrap().id).unwrap();
        }
        for (name, people) in [("owners", &region.owners), ("members", &region.members)] {
            if !people.is_empty() {
                write!(out, " {name} [{}]", show_people(people)).unwrap();
            }
        }
        for flag in Flag::all() {
            let (value, group) = (region.flags.get(flag), region.flags.own_group(flag));
            if value.is_some() || group.is_some() {
                write!(out, " {flag}").unwrap();
            }
            if let Some(value) = value {
                write!(out, "={value}").unwrap();
            }
            if let Some(group) = group {
                write!(out, "/{}", group.name()).unwrap();
            }
        }
        out
    }
}

fn show_people(people: &People) -> String {
    let people = people.iter().map(|person| match person {
        Person::Player(uuid) => uuid.to_string(),
        Person::Name(name) => name.to_string(),
        Person::Group(group) => group.to_string(),
    });
    people.collect::<Vec<_>>().join(", ")
}

impl Identity for Town {
    fn is_named(&self, player: u128, name: &str) -> bool {
        self.player_name(player)
            .is_some_and(|own| own.to_lowercase() == name)
    }

    fn is_in_group(&self, _: u128, _: &str) -> bool {
        false
    }
}

impl Server for Town {
    fn world(&self, id: &str) -> Option<WorldKey> {
        match id {
            "minecraft:overworld" => Some(key(0)),
            "minecraft:the_nether" => Some(key(1)),
            _ => None,
        }
    }

    fn change(&self, world: WorldKey, edit: Edit<'_>) -> Result<(), Message> {
        let mut state = self.state();
        let world = state.view.world_mut(world).unwrap();
        let mut regions = world.regions.clone();
        edit(&mut regions)?;
        world.regions = regions;
        Ok(())
    }

    fn selection(&self, _: u128) -> Option<String> {
        self.state().selection.clone()
    }

    fn chosen_world(&self, _: u128) -> Option<String> {
        None
    }

    fn location(&self, _: u128) -> Option<Location> {
        Some(Location {
            world: WORLD,
            at: ANNA_AT,
            yaw: 90.0,
            pitch: 0.0,
        })
    }

    fn is_spectator(&self, _: u128) -> bool {
        self.state().is_spectator
    }

    fn heights(&self, _: WorldKey) -> Option<[i32; 2]> {
        Some([-64, 319])
    }

    fn back_up(&self, _: WorldKey) -> Result<(), Message> {
        self.state().backups += 1;
        Ok(())
    }

    fn folder(&self) -> PathBuf {
        self.state().folder.clone()
    }

    fn plugins(&self) -> Option<PathBuf> {
        self.folder().parent().map(Path::to_owned)
    }

    fn may_read(&self, _: &str) -> bool {
        true
    }

    fn renew_settings(&self) -> Renewed {
        let mut state = self.state();
        let file = state.folder.join(settings::FILE);
        let none = Settings::default();
        let (server, mut problems) = config::load_part(&none, &file, settings::FILE, &[]);
        let folder = state.folder.join("worlds/world");
        let (world, _, wrong) = settings::load_world(&server, &folder, "worlds/world");
        problems.extend(wrong);
        let mut notes = Vec::new();
        if problems.iter().all(Problem::is_notice) {
            state.view.settings = Arc::new(server);
            state.view.world_mut(WORLD).unwrap().settings = Arc::new(world);
            notes = std::mem::take(&mut problems);
        }
        Renewed { problems, notes }
    }

    fn renew_regions(&self) -> Vec<Message> {
        let line = Message::new("region.load.done").arg("world").arg(0);
        vec![line]
    }

    fn stop_fire(&self, world: WorldKey, is_stopped: bool) -> bool {
        let mut state = self.state();
        let world = state.view.world_mut(world).unwrap();
        std::mem::replace(&mut world.is_fire_stopped, is_stopped) != is_stopped
    }

    fn halt(&self, is_halted: bool) {
        self.state().view.is_halted = is_halted;
    }

    fn announce(&self, line: Message) {
        self.state().announced.push(line);
    }

    fn announce_to(&self, _: &str, line: Message) {
        self.announce(line);
    }

    fn whereabouts(&self) -> Vec<Whereabouts> {
        let place = |player, world, at| Whereabouts { player, world, at };
        let state = self.state();
        let others = state.others.iter();
        let others = others.map(|(other, world, at)| place(other.id, *world, *at));
        others.chain([place(1, WORLD, ANNA_AT)]).collect()
    }

    fn flush(&self, players: &[u128]) {
        self.state().flushed = players.to_vec();
    }

    fn about(&self) -> AboutServer {
        AboutServer {
            system: "linux x86_64".to_owned(),
            plugins: vec![("souledit".to_owned(), "0.3.0".to_owned())],
            players: 2,
        }
    }

    fn troubles(&self) -> Troubles {
        let mut troubles = Troubles::new();
        let kind = "PermissionDenied".to_owned();
        troubles.note("saving regions", kind, SystemTime::UNIX_EPOCH);
        troubles
    }

    fn write(&self, _: &str, text: &str) -> Result<(), Message> {
        text.clone_into(&mut self.state().report);
        Ok(())
    }

    fn write_report(&self, lines: &[Message]) -> Result<String, Message> {
        let english = english();
        let lines: Vec<_> = lines.iter().map(|line| english.text(line)).collect();
        self.state().report = lines.join("\n");
        Ok("import-report.txt".to_owned())
    }

    fn warn(&self, what: Message) {
        self.state().warnings.push(what);
    }

    fn find_player(&self, name: &str) -> Result<u128, NoPlayer> {
        if name.eq_ignore_ascii_case("mojang") {
            return Err(NoPlayer::NoAnswer);
        }
        let known = [("anna", 1), ("ben", 2), ("kim", KIM)];
        let name = name.to_lowercase();
        let found = known.iter().find(|(own, _)| *own == name);
        found.map(|(_, id)| *id).ok_or(NoPlayer::Unknown)
    }

    fn player_name(&self, player: u128) -> Option<String> {
        let name = match player {
            1 => "Anna",
            2 => "Ben",
            KIM => "Kim",
            _ => return None,
        };
        Some(name.to_owned())
    }

    fn look_up_name(&self, player: u128) -> Option<String> {
        self.player_name(player)
    }

    fn know(&self, _: &str) {}

    fn bypass(&self, _: u128) -> bool {
        self.state().bypass
    }

    fn set_bypass(&self, _: u128, is_on: bool) {
        self.state().bypass = is_on;
    }

    fn groups(&self) -> Option<Vec<String>> {
        self.state().groups.clone()
    }
}

/// Anna in a new town.
pub fn anna() -> Somebody<SoulGuard> {
    Town::new().anna()
}

pub fn console() -> Somebody<SoulGuard> {
    Town::new().console()
}

/// The answer to a line.
pub fn lines(line: &str, who: &Somebody<SoulGuard>) -> Vec<String> {
    let english = english();
    let typed = type_line(COMMANDS, line, who, &english);
    match typed.effect {
        Some(Effect::AtSpawn { lines, .. } | Effect::Select { lines, .. }) => {
            lines.iter().map(|line| english.text(line)).collect()
        }
        Some(Effect::Teleport { line, .. }) => vec![english.text(&line)],
        _ => typed.lines,
    }
}

/// What a line wants to happen.
pub fn effect(line: &str, who: &Somebody<SoulGuard>) -> Option<Effect> {
    type_line(COMMANDS, line, who, &english()).effect
}
