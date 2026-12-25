//! The worlds: their names, and when their regions and settings are read and written.
//!
//! Files are touched when the server starts and in the background, never while a world ticks. A
//! world whose regions are not read yet, or cannot be read, is closed: everything regions could
//! forbid is refused there.

use std::collections::BTreeMap;
use std::convert::Infallible;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use soulguard_api as api;
use soulguard_commands::seen::{Edit, Renewed};
use soulguard_commands::{Running, Worlds as Which};
use soulguard_core::blacklist::{self, Blacklist, Section};
use soulguard_core::flag::{Flag, FlagSet};
use soulguard_core::set::RegionSet;
use soulguard_core::settings::{self, Blocks, Settings};
use soulguard_core::store::{
    IDENTITY, OTHERS, REGIONS, RegionFile, Saved, Settled, TakenOver, folder_name,
    former_folder_name, has_aside, read_again, settle, take_back, take_over,
};
use soulguard_core::types;
use soulguard_core::view::{View, World, WorldKey};
use soulkit::command::Sender;
use soulkit::files::{self, Problem};
use soulkit::message::{Message, Tone};
use soulkit_protect::State;
use soulkit_protect_server::Contract;
use soulkit_server::api::Tell;
use soulkit_server::panel::Asker;
use soulkit_server::sdk::{
    self, Ctx, Result, World as ServerWorld, WorldHandle, error, raw, scheduler,
};
use soulkit_server::{Reply, Soon, Texts, Wait, trouble, worlds};

use crate::changers::{Changer, Changers};
use crate::contract::Answering;
use crate::contract::events::Events;
use crate::handler::weather;
use crate::identity::Known;
use crate::movement::Movement;
use crate::needs::Handlers;
use crate::source::Server;

/// Below the plugin's folder.
const FOLDER: &str = "worlds";
/// The worlds that are never extra ones.
const VANILLA: [&str; 3] = [
    "minecraft:overworld",
    "minecraft:the_nether",
    "minecraft:the_end",
];
/// What an import could not take over.
const REPORT: &str = "import-report.txt";

/// When regions are saved after a change.
const WAIT: Wait = Wait {
    quiet: Duration::from_secs(1),
    most: Duration::from_secs(10),
};

/// All worlds with their regions, settings and files. Copies share them.
#[derive(Clone, Debug)]
pub struct Worlds {
    shared: Arc<Shared>,
    /// Asked after each change of regions.
    saving: Soon,
}

#[derive(Debug)]
struct Shared {
    /// The plugin's.
    folder: PathBuf,
    /// The settings of the server as they were at the start.
    start: Settings,
    /// The flags that are new since the last start.
    begun: FlagSet,
    /// The blocks the settings of the server name; known as soon as there is a world.
    blocks: Mutex<Option<Arc<Blocks>>>,
    /// Locked as long as somebody reads settings and puts them into force, so never by whoever
    /// owns a world.
    reading: Mutex<()>,
    state: State<View>,
    /// Follow every change of the state.
    handlers: Handlers,
    /// Tell other plugins.
    events: Events,
    /// Tells them when regions are on the disk.
    saved: Tell<api::Saved>,
    /// Who has changed regions lately.
    changers: Changers,
    /// The id of each world, by its name, also of worlds that are gone.
    ids: Mutex<BTreeMap<Arc<str>, String>>,
    /// Which world has a name now or had it last, by the UUID in its folder.
    identities: Mutex<BTreeMap<Arc<str>, u128>>,
    /// The files of each world, by its name, also of worlds that are gone.
    files: Mutex<BTreeMap<Arc<str>, Arc<Files>>>,
    /// What the folder of an extra world was called by earlier versions, by its name.
    former: Mutex<BTreeMap<Arc<str>, String>>,
    texts: OnceLock<Arc<Texts>>,
    /// Knows which types lists name.
    known: Known,
    /// Loading and saving, for whoever wants to know.
    running: Running,
}

/// Settings and the blocks they name, and the blacklist of a world.
#[derive(Clone)]
struct Read {
    settings: Arc<Settings>,
    blocks: Arc<Blocks>,
    blacklist: Option<Arc<Blacklist>>,
}

#[derive(Debug)]
struct Files {
    /// Locked as long as somebody reads or writes, so never by whoever owns a world.
    disk: Mutex<Disk>,
    /// What a world still had to save when it was unloaded.
    left: Mutex<Option<RegionSet>>,
    /// Never locked for long, so also for whoever owns a world.
    written: Mutex<Written>,
}

/// What the file of a world has.
#[derive(Clone, Debug, Default)]
pub struct Written {
    /// The regions in it.
    pub regions: RegionSet,
    /// Why the last attempt to write it has failed.
    pub problem: Option<Arc<str>>,
}

#[derive(Clone, Debug)]
struct Disk {
    file: RegionFile,
    /// The regions as they were last written, to that file or, after a conflict, beside it.
    written: RegionSet,
    /// Whether the console knows about the conflict.
    is_told: bool,
}

impl Disk {
    /// Nothing was read or written yet.
    fn new(folder: PathBuf, name: &str) -> Self {
        Self {
            file: RegionFile::new(folder, name),
            written: RegionSet::default(),
            is_told: false,
        }
    }
}

/// How saving a world went.
enum Done {
    /// So many regions are in the file.
    Saved(usize),
    /// They are in the file with this name.
    Beside(String),
    /// There is nothing to save.
    Nothing,
}

impl Read {
    fn put(&self, world: &mut World) {
        world.settings = Arc::clone(&self.settings);
        world.blocks = Arc::clone(&self.blocks);
        world.blacklist.clone_from(&self.blacklist);
    }
}

/// Worlds whose settings want regions now, or none any more.
#[derive(Default)]
struct Switched {
    on: Vec<Arc<str>>,
    /// With what still has to be saved.
    off: Vec<(Arc<str>, RegionSet)>,
}

impl Switched {
    /// Before a world gets other settings: closes it if its regions have to be read first, and
    /// takes them out if there are to be none.
    fn note(&mut self, world: &mut World, new: &Settings) {
        let is_on = new.regions.enable;
        if world.settings.regions.enable == is_on {
            return;
        }
        let name = Arc::clone(&world.name);
        let regions = std::mem::take(&mut world.regions);
        if is_on {
            self.on.push(name);
        } else if world.is_open {
            self.off.push((name, regions));
        }
        world.is_open = !is_on;
    }
}

/// Other regions for a world.
#[derive(Clone, Debug)]
pub struct Exchange {
    /// The world.
    pub world: WorldKey,
    /// Those it has.
    pub old: RegionSet,
    /// Those that take their place.
    pub new: RegionSet,
}

/// Why regions that were read are not taken over.
enum Kept {
    /// There are changes that are not in the file.
    Unsaved,
    /// The settings want none in this world.
    Off,
    /// The world is gone.
    Gone,
}

/// Why the regions of a world were not changed.
#[derive(Debug)]
pub enum Unchanged<E> {
    /// The world is gone.
    Gone,
    /// The settings want no regions in the world with this name.
    Off(Arc<str>),
    /// Its regions are not read yet, or cannot be.
    Closed(Arc<str>),
    /// The change itself is not possible.
    Refused(E),
}

/// The world as the core names it.
pub const fn key(world: WorldHandle) -> WorldKey {
    WorldKey {
        index: world.index,
        generation: world.generation,
    }
}

/// The world as the server names it.
pub const fn handle(world: WorldKey) -> WorldHandle {
    WorldHandle {
        index: world.index,
        generation: world.generation,
    }
}

/// Said of a world without regions.
fn off(name: &str) -> Message {
    Message::new("region.off").arg(name)
}

/// What is behind a lock is whole at any time.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Worlds {
    /// No worlds yet, with the settings of the server.
    pub fn new(
        folder: PathBuf,
        settings: Settings,
        begun: FlagSet,
        handlers: Handlers,
        (events, saved): (Events, Tell<api::Saved>),
        running: Running,
        known: Known,
    ) -> Self {
        let mut view = View::default();
        view.settings = Arc::new(settings.clone());
        let shared = Arc::new(Shared {
            folder,
            start: settings,
            begun,
            blocks: Mutex::default(),
            reading: Mutex::default(),
            state: State::new(view),
            handlers,
            events,
            saved,
            changers: Changers::default(),
            ids: Mutex::default(),
            identities: Mutex::default(),
            files: Mutex::default(),
            former: Mutex::default(),
            texts: OnceLock::new(),
            known,
            running,
        });
        let saved = Arc::clone(&shared);
        let saving = Soon::new("A regions.yml", WAIT, move || saved.save_changed());
        Self { shared, saving }
    }

    /// Who follows players through these worlds. Once, before the first world.
    pub fn follow_with(&self, movement: Movement) {
        self.shared.handlers.follow_with(movement);
    }

    /// Who answers other plugins. Once, before the first world.
    pub fn answer_with(&self, contract: Contract<Answering>) {
        self.shared.handlers.answer_with(contract);
    }

    /// Another number than before once anything about the worlds has changed. To be read before
    /// the state it belongs to.
    pub fn changes(&self) -> u64 {
        self.shared.handlers.changes()
    }

    /// Where problems are told. Once, before the first world.
    pub fn tell(&self, texts: &Arc<Texts>) {
        self.shared.texts.get_or_init(|| Arc::clone(texts));
    }

    /// What texts are made with; `None` before [`Self::tell`].
    pub fn texts(&self) -> Option<&Texts> {
        self.shared.texts.get().map(|texts| &**texts)
    }

    /// Tells somebody something.
    pub fn send(&self, to: Sender, lines: Vec<Message>) {
        if let Some(texts) = self.shared.texts.get() {
            texts.send(to, lines);
        }
    }

    /// Looks afresh what holds around a player.
    pub fn look_at(&self, player: u128) {
        self.shared.handlers.look_at(player);
    }

    /// The plugin's folder.
    pub fn folder(&self) -> &Path {
        &self.shared.folder
    }

    /// Reads the settings of the server and of all worlds again and puts them into force at once,
    /// unless a file has a mistake: then all stay as they are. Touches files.
    pub fn renew_settings(&self) -> Renewed {
        let renewed = self.shared.renew_settings();
        if renewed.problems.is_empty() {
            for world in self.view().worlds() {
                weather::settle(self, handle(world.key));
            }
        }
        self.saving.ask();
        renewed
    }

    /// Reads the regions of all worlds that want some again, and answers how it went. What is not
    /// in the files yet is saved first. Touches files.
    pub fn renew_regions(&self) -> Vec<Message> {
        let mut lines = Vec::new();
        for name in self.shared.named(&Which::All) {
            if self.shared.has_regions(&name) {
                self.shared.answer_renew(&name, &mut lines);
            }
        }
        lines
    }

    /// Reads the values of flags that are known only now, in the background. Regions that are read
    /// later know them anyway.
    pub fn learn(&self, new: FlagSet) -> Result<()> {
        if self.look(|view| view.worlds().next().is_none()) {
            return Ok(());
        }
        let shared = Arc::clone(&self.shared);
        scheduler::run_async(move || {
            for name in shared.named(&Which::All) {
                shared.learn(&name, &new);
            }
        })?;
        Ok(())
    }

    /// Stops fire in a world or lets it spread again. Answers whether that changes anything.
    pub fn stop_fire(&self, world: WorldKey, is_stopped: bool) -> bool {
        let find = |_: &View| Some(world);
        let changed = self.shared.edit_at(
            find,
            || (),
            |world| {
                let was_stopped = std::mem::replace(&mut world.is_fire_stopped, is_stopped);
                if was_stopped == is_stopped {
                    Err(())
                } else {
                    Ok(())
                }
            },
        );
        changed.is_ok()
    }

    /// Stops everything `/stoplag` is about, or lets it go on.
    pub fn halt(&self, is_halted: bool) {
        // Without a change nobody has to wake or rest.
        let _ = self.shared.state.change(&self.shared.handlers, |view| {
            if view.is_halted == is_halted {
                return Err(());
            }
            let mut next = view.clone();
            next.is_halted = is_halted;
            Ok((next, ()))
        });
    }

    /// Belongs behind each change of who hears our events: follows players only while somebody
    /// hears who comes into regions and leaves them.
    pub fn count_listeners(&self) {
        // Without a change nobody has to wake or rest.
        let _ = self.shared.state.change(&self.shared.handlers, |view| {
            let has_listeners = self.shared.events.has_listeners();
            if view.has_listeners == has_listeners {
                return Err(());
            }
            let mut next = view.clone();
            next.has_listeners = has_listeners;
            Ok((next, ()))
        });
    }

    /// Belongs behind each change of who has god mode: `has_gods` looks whether anybody has it.
    pub fn count_gods(&self, has_gods: impl Fn() -> bool) {
        // Without a change nobody has to wake or rest.
        let _ = self.shared.state.change(&self.shared.handlers, |view| {
            let has_gods = has_gods();
            if view.has_gods == has_gods {
                return Err(());
            }
            let mut next = view.clone();
            next.has_gods = has_gods;
            Ok((next, ()))
        });
    }

    /// Writes lines for an admin into a file, in place of earlier ones, and answers its name.
    /// Touches files.
    pub fn write_report(&self, lines: &[Message]) -> std::result::Result<String, Message> {
        let mut text = String::new();
        if let Some(texts) = self.shared.texts.get() {
            for line in lines {
                text.push_str(&texts.plain(line));
                text.push('\n');
            }
        }
        let written = files::write(&self.shared.folder.join(REPORT), text.as_bytes());
        written.map_err(|error| Problem::failed(REPORT, &error).message())?;
        Ok(REPORT.to_owned())
    }

    /// The settings of the whole server.
    pub fn settings(&self) -> Arc<Settings> {
        Arc::clone(&self.shared.state.read().settings)
    }

    /// The present state of all worlds.
    pub fn view(&self) -> Arc<View> {
        self.shared.state.get()
    }

    /// Runs `ask` on the present state of a world, without a lock. For one question; `None`: the
    /// world is not known.
    #[inline]
    pub fn with<R>(&self, key: WorldKey, ask: impl FnOnce(&World) -> R) -> Option<R> {
        self.shared.state.read().world(key).map(ask)
    }

    /// The same for a question about several worlds.
    #[inline]
    pub fn look<R>(&self, ask: impl FnOnce(&View) -> R) -> R {
        ask(&self.shared.state.read())
    }

    /// Reads all worlds of the server. Touches files: for the start, when nothing ticks yet.
    pub fn enable(&self) -> Result<()> {
        for world in ServerWorld::all()? {
            if let Some(name) = self.shared.come(world.0) {
                self.shared.open(&name);
                weather::settle(self, world.0);
            }
        }
        Ok(())
    }

    /// A world was loaded: it stays closed until its files are read in the background.
    pub fn loaded(&self, world: WorldHandle) -> Result<()> {
        if let Some(name) = self.shared.come(world) {
            let worlds = self.clone();
            scheduler::run_async(move || {
                worlds.shared.open(&name);
                weather::settle(&worlds, world);
            })?;
        }
        Ok(())
    }

    /// A world is unloaded. What it still has to save is kept and saved in the background.
    pub fn unloaded(&self, world: WorldHandle) {
        if self.shared.leave(key(world)) {
            self.saving.ask();
        }
    }

    /// Saves everything and lets go of all worlds. When the server only sleeps, the next start
    /// reads them again.
    pub fn disable(&self, ctx: &Ctx<'_>) {
        for world in self.view().worlds() {
            self.shared.leave(world.key);
        }
        self.saving.finish();
        if let Err(failed) = self.shared.save_changed() {
            trouble::note("saving regions", &"not written");
            error!("regions are not saved: {failed}");
        }
        self.shared.saved.finish(ctx);
    }

    /// Changes the regions of a world in one step, which counts at once and is saved soon. An
    /// error changes nothing.
    pub fn change(
        &self,
        sender: Sender,
        world: WorldKey,
        edit: Edit<'_>,
    ) -> std::result::Result<(), Message> {
        let changed = self.change_by(Changer::Sender(sender), world, edit);
        changed.map_err(|why| match why {
            Unchanged::Gone => Message::new("region.no-world").tone(Tone::Error),
            Unchanged::Off(name) => off(&name),
            Unchanged::Closed(name) => Message::new("region.closed").arg(&*name).tone(Tone::Error),
            Unchanged::Refused(what) => what,
        })
    }

    /// The same for anybody.
    pub fn change_by<E>(
        &self,
        who: Changer<'_>,
        world: WorldKey,
        edit: impl FnOnce(&mut RegionSet) -> std::result::Result<(), E>,
    ) -> std::result::Result<(), Unchanged<E>> {
        let (old, new) = self.shared.edit_at(
            |_| Some(world),
            || Unchanged::Gone,
            |world| {
                if !world.settings.regions.enable {
                    Err(Unchanged::Off(Arc::clone(&world.name)))
                } else if world.is_open {
                    let old = world.regions.clone();
                    edit(&mut world.regions).map_err(Unchanged::Refused)?;
                    Ok((old, world.regions.clone()))
                } else {
                    Err(Unchanged::Closed(Arc::clone(&world.name)))
                }
            },
        )?;
        self.saving.ask();
        self.shared.changers.changed(world, &old, &new, who);
        self.shared.events.changed(world, &old, &new, who.plugin());
        Ok(())
    }

    /// Exchanges the regions of several worlds, all or none. `false`, and nothing changes, if one of
    /// them has others by now or none any more: then whoever wants it looks again.
    pub fn exchange(&self, who: &Asker, all: &[Exchange]) -> bool {
        let done = self.shared.state.change(&self.shared.handlers, |view| {
            let mut next = view.clone();
            for one in all {
                let world = next.world_mut(one.world).ok_or(())?;
                let is_there = world.is_open && world.settings.regions.enable;
                if !is_there || !world.regions.is_same(&one.old) {
                    return Err(());
                }
                world.regions = one.new.clone();
            }
            Ok((next, ()))
        });
        if done.is_err() {
            return false;
        }
        self.saving.ask();
        for one in all {
            let (world, old, new) = (one.world, &one.old, &one.new);
            let changers = &self.shared.changers;
            changers.changed(world, old, new, Changer::Page(who));
            let events = &self.shared.events;
            events.changed(world, old, new, Some(&who.plugin));
        }
        true
    }

    /// What writes regions.
    pub const fn saving(&self) -> &Soon {
        &self.saving
    }

    /// The id of the world with this name.
    pub fn id(&self, name: &str) -> Option<String> {
        lock(&self.shared.ids).get(name).cloned()
    }

    /// Who has changed regions lately.
    pub fn changers(&self) -> &Changers {
        &self.shared.changers
    }

    /// What the file of the world with this name has. Does not touch it.
    pub fn written(&self, name: &Arc<str>) -> Written {
        lock(&self.shared.files(name).written).clone()
    }

    /// Writes the regions of a world and keeps a copy of the file. Touches files.
    pub fn back_up(&self, world: WorldKey) -> std::result::Result<(), Message> {
        let name = self.with(world, |world| Arc::clone(&world.name));
        let name = name.ok_or_else(|| Message::new("region.no-world"))?;
        self.shared.back_up(&name)
    }

    /// Tells the console that something is wrong with the settings.
    pub fn warn(&self, what: Message) {
        self.shared.log(&[Problem::of(settings::FILE, what)]);
    }

    /// Names something wrong with the regions of a world on the console.
    pub fn warn_of_regions(&self, name: &Arc<str>, what: Message) {
        self.shared.warn_of_regions(name, what);
    }

    /// Reads regions again, in the background, and answers from there.
    pub fn load(&self, which: Which, force: bool, reply: Reply) -> Result<()> {
        self.of_each(which, reply, move |shared, name, lines| {
            shared.answer_load(name, force, lines);
        })
    }

    /// Writes regions, in the background, and answers from there.
    pub fn save(&self, which: Which, reply: Reply) -> Result<()> {
        self.of_each(which, reply, Shared::answer_save)
    }

    /// Exchanges the regions of a world for some that were put aside, in the background, and
    /// answers from there.
    pub fn take_back(&self, name: Arc<str>, which: Option<String>, reply: Reply) -> Result<()> {
        let shared = Arc::clone(&self.shared);
        scheduler::run_async(move || {
            let mut lines = Vec::new();
            shared.answer_take_back(&name, which.as_deref(), &mut lines);
            reply.send(lines);
        })?;
        Ok(())
    }

    fn of_each(
        &self,
        which: Which,
        reply: Reply,
        answer: impl Fn(&Shared, &Arc<str>, &mut Vec<Message>) + Send + 'static,
    ) -> Result<()> {
        let shared = Arc::clone(&self.shared);
        scheduler::run_async(move || {
            let mut lines = Vec::new();
            for name in shared.named(&which) {
                answer(&shared, &name, &mut lines);
            }
            if lines.is_empty() {
                lines.push(Message::new("region.no-world").tone(Tone::Error));
            }
            reply.send(lines);
        })?;
        Ok(())
    }
}

impl Shared {
    fn log(&self, problems: &[Problem]) {
        if let Some(texts) = self.texts.get() {
            texts.log(problems);
        }
    }

    /// The files of a world, with the folder as problems name it.
    fn files(&self, name: &Arc<str>) -> Arc<Files> {
        let mut files = lock(&self.files);
        let files = files.entry(Arc::clone(name)).or_insert_with(|| {
            let (folder, name) = self.folder_of(name);
            Arc::new(Files {
                disk: Mutex::new(Disk::new(folder, &name)),
                left: Mutex::default(),
                written: Mutex::default(),
            })
        });
        Arc::clone(files)
    }

    /// The folder of a world, and as problems name it.
    fn folder_of(&self, name: &str) -> (PathBuf, String) {
        let folder = folder_name(name);
        let shown = format!("{FOLDER}/{folder}");
        (self.folder.join(FOLDER).join(folder), shown)
    }

    /// Moves what an extra world has in a folder with a former name into its own.
    fn take_over(&self, name: &Arc<str>) -> io::Result<TakenOver> {
        let former = lock(&self.former).get(name).cloned();
        former.map_or_else(
            || Ok(TakenOver::default()),
            |former| take_over(&self.folder.join(FOLDER), &folder_name(name), &former),
        )
    }

    /// Takes a world in, closed, and answers its name; `None` if it is known or gone.
    fn come(&self, world: WorldHandle) -> Option<Arc<str>> {
        let about = worlds::name(ServerWorld(world))?;
        let all = worlds::all();
        let name = about.usual(&all);
        let default = all.into_iter().find(|world| world.id == VANILLA[0]);
        let default = default.map_or_else(String::new, |world| world.folder);
        let key = key(world);
        let identity = worlds::identity(ServerWorld(world));
        let blocks = self.blocks();
        let taken = self.state.change(&self.handlers, |view| {
            if view.world(key).is_some() {
                return Err(());
            }
            // Two worlds must not share a file.
            let is_taken = |name: &str| {
                let folder = folder_name(name);
                let mut worlds = view.worlds();
                worlds.any(|world| folder_name(&world.name).eq_ignore_ascii_case(&folder))
            };
            let other = is_taken(&name).then(|| about.id.replace([':', '/'], "_"));
            let is_other = other.is_some();
            let name: Arc<str> = other.unwrap_or_else(|| name.clone()).into();
            let mut next = view.clone();
            next.insert(World {
                settings: Arc::clone(&view.settings),
                blocks: Arc::clone(&blocks),
                ..World::closed(key, Arc::clone(&name))
            });
            Ok((next, (name, is_other)))
        });
        let (name, is_other) = taken.ok()?;
        lock(&self.ids).insert(Arc::clone(&name), about.id.clone());
        if let Some(identity) = identity {
            lock(&self.identities).insert(Arc::clone(&name), identity);
        }
        if !VANILLA.contains(&&*about.id) {
            let former = former_folder_name(&about.id, &default);
            lock(&self.former).insert(Arc::clone(&name), former);
        }
        if is_other {
            let what = Message::new("store.same-name").arg(&*name);
            self.log(&[Problem::of(about.id, what)]);
        }
        Some(name)
    }

    /// The blocks these settings name. Adds which of them, and of the effects, the server does not
    /// have, and which settings do nothing yet.
    fn find_blocks(settings: &Settings, file: &str, notes: &mut Vec<Problem>) -> Arc<Blocks> {
        let states = (0..).map_while(|state| raw::blocks::state_text(state).ok());
        let (blocks, unknown) = Blocks::find(settings, states);
        let effects = &settings.gameplay.block_potions;
        let known = if effects.is_empty() {
            Vec::new()
        } else {
            sdk::registry_entries("minecraft:mob_effect").unwrap_or_default()
        };
        let effects = effects.iter().filter(|name| !known.contains(name));
        let problem = |key, name| Problem::of(file, Message::new(key).arg(name));
        let blocks_missing = unknown
            .into_iter()
            .map(|name| problem("store.unknown-block", name));
        let effects_missing = effects.map(|name| problem("store.unknown-effect", name.clone()));
        let waiting =
            settings::waiting(settings).map(|name| problem("store.waits", name.to_owned()));
        notes.extend(blocks_missing.chain(effects_missing).chain(waiting));
        Arc::new(blocks)
    }

    /// Lets go of a world. Answers whether something is left to save.
    fn leave(&self, key: WorldKey) -> bool {
        let world = self.state.change(&self.handlers, |view| {
            let world = view.world(key).ok_or(())?;
            let left = (
                Arc::clone(&world.name),
                world.is_open && world.settings.regions.enable,
                world.regions.clone(),
            );
            let mut next = view.clone();
            next.remove(key);
            Ok::<_, ()>((next, left))
        });
        let Ok((name, true, regions)) = world else {
            return false;
        };
        *lock(&self.files(&name).left) = Some(regions);
        true
    }

    /// The blocks the settings of the server name.
    fn blocks(&self) -> Arc<Blocks> {
        if let Some(blocks) = &*lock(&self.blocks) {
            return Arc::clone(blocks);
        }
        // Asks the server, so without the lock.
        let mut notes = Vec::new();
        let settings = Arc::clone(&self.state.read().settings);
        let blocks = Self::find_blocks(&settings, settings::FILE, &mut notes);
        self.log(&notes);
        Arc::clone(lock(&self.blocks).get_or_insert(blocks))
    }

    /// Settings with their blocks, which are those of the server if nothing differs from it.
    fn find(server: &Read, settings: Settings, shown: &str, notes: &mut Vec<Problem>) -> Read {
        if settings == *server.settings {
            return server.clone();
        }
        let file = format!("{shown}/{}", settings::FILE);
        let blocks = Self::find_blocks(&settings, &file, notes);
        Read {
            settings: Arc::new(settings),
            blocks,
            blacklist: None,
        }
    }

    /// The blacklist of a world with these settings, from the sections of its file.
    fn find_blacklist(
        settings: &Settings,
        sections: Option<Vec<Section>>,
        shown: &str,
        notes: &mut Vec<Problem>,
    ) -> Option<Arc<Blacklist>> {
        let is_whitelist = settings.blacklist.use_as_whitelist;
        let sections = sections.unwrap_or_default();
        if sections.is_empty() {
            if is_whitelist {
                // Otherwise nobody could do anything, not even an admin.
                let what = Message::new("listed.empty-whitelist");
                notes.push(Problem::of(format!("{shown}/{}", blacklist::FILE), what));
            }
            return None;
        }
        let (list, unknown) = Blacklist::new(sections, is_whitelist, &Server, shown);
        notes.extend(unknown);
        Some(Arc::new(list))
    }

    fn renew_settings(&self) -> Renewed {
        let _reading = lock(&self.reading);
        let mut renewed = Renewed::default();
        let (mut server, mut problems) = settings::load_again(&self.folder);
        renewed.at_start = server.keep_from_start(&self.start);
        let mut worlds = Vec::new();
        for name in self.named(&Which::All) {
            let (folder, shown) = self.folder_of(&name);
            let (settings, wrong) = settings::load_world(&server, &folder, &shown);
            problems.extend(wrong);
            let (blacklist, wrong) = blacklist::load(&folder, &shown);
            problems.extend(wrong);
            worlds.push((name, settings, blacklist, shown));
        }
        if !problems.iter().all(Problem::is_notice) {
            renewed.problems = problems;
            return renewed;
        }
        renewed.notes = problems;
        let notes = &mut renewed.notes;
        let blocks = Self::find_blocks(&server, settings::FILE, notes);
        let server = Read {
            settings: Arc::new(server),
            blocks,
            blacklist: None,
        };
        let worlds: Vec<_> = worlds
            .into_iter()
            .map(|(name, settings, blacklist, shown)| {
                let mut read = Self::find(&server, settings, &shown, notes);
                read.blacklist = Self::find_blacklist(&read.settings, blacklist, &shown, notes);
                (name, read)
            })
            .collect();
        *lock(&self.blocks) = Some(Arc::clone(&server.blocks));
        let Ok(switched) = self.state.change(&self.handlers, |view| {
            let mut next = view.clone();
            next.settings = Arc::clone(&server.settings);
            let mut switched = Switched::default();
            for (name, read) in &worlds {
                let key = next.find(name).map(|world| world.key);
                if let Some(world) = key.and_then(|key| next.world_mut(key)) {
                    switched.note(world, &read.settings);
                    read.put(world);
                }
            }
            Ok::<_, Infallible>((next, switched))
        });
        for (name, regions) in switched.off {
            if let Some(world) = self.state.read().find(&name) {
                self.events.read(world.key);
            }
            *lock(&self.files(&name).left) = Some(regions);
        }
        for name in &switched.on {
            self.read_regions(name);
        }
        if let Some(texts) = self.texts.get() {
            texts.use_palette(server.settings.colors.palette());
            texts.use_name(&server.settings.messages.prefix);
        }
        renewed
    }

    /// Reads the settings of a world that has come and puts them into force. Says what is wrong.
    fn set_up(&self, name: &Arc<str>) {
        let _reading = lock(&self.reading);
        let (folder, shown) = self.folder_of(name);
        let server = Read {
            settings: Arc::clone(&self.state.read().settings),
            blocks: self.blocks(),
            blacklist: None,
        };
        let (settings, mut problems) = settings::load_world(&server.settings, &folder, &shown);
        let (blacklist, wrong) = blacklist::load(&folder, &shown);
        problems.extend(wrong);
        let mut read = Self::find(&server, settings, &shown, &mut problems);
        read.blacklist = Self::find_blacklist(&read.settings, blacklist, &shown, &mut problems);
        self.log(&problems);
        // Without the world there is nothing to set.
        let _ = self.edit(name, |world| {
            read.put(world);
            Ok(())
        });
    }

    /// Before a world that has come reads anything: gets its files from a former folder. What goes
    /// wrong is told, and keeps the world closed, when its regions are read.
    fn begin(&self, name: &Arc<str>) {
        let files = self.files(name);
        let mut disk = lock(&files.disk);
        let from = self.take_over(name).map(|taken| taken.from);
        let (_, shown) = self.folder_of(name);
        let problems: Vec<_> = from
            .into_iter()
            .flatten()
            .map(|from| {
                let what = Message::new("store.taken-over").arg(format!("{FOLDER}/{from}"));
                Problem::of(shown.as_str(), what)
            })
            .collect();
        self.log(&problems);
        let _ = self.settle(name, &files, &mut disk);
    }

    /// Sees to it that the files are those of the world that has the name now, and tells what was
    /// exchanged. What the one before still had to save has to be in them.
    fn settle(&self, name: &Arc<str>, files: &Files, disk: &mut Disk) -> io::Result<()> {
        self.save_left(name, files, disk)?;
        let Some(identity) = lock(&self.identities).get(name).copied() else {
            return Ok(());
        };
        let (folder, shown) = self.folder_of(name);
        let settled = settle(&folder, identity, SystemTime::now())?;
        if settled.aside.is_some() || settled.back.is_some() {
            Self::forget(files, disk, folder, &shown);
        }
        let other = settled.aside.map(|aside| {
            let what = Message::new("store.other-world").arg(format!("{shown}/{OTHERS}/{aside}"));
            Problem::of(shown.as_str(), what.arg(&**name))
        });
        let same = settled.back.map(|back| {
            let what = Message::new("store.same-world").arg(format!("{shown}/{OTHERS}/{back}"));
            Problem::of(shown.as_str(), what.tone(Tone::Quiet))
        });
        let whose = settled
            .was_damaged
            .then(|| Problem::of(format!("{shown}/{IDENTITY}"), Message::new("store.whose")));
        let told: Vec<_> = other.into_iter().chain(same).chain(whose).collect();
        self.log(&told);
        Ok(())
    }

    /// The files are others now.
    fn forget(files: &Files, disk: &mut Disk, folder: PathBuf, shown: &str) {
        *disk = Disk::new(folder, shown);
        *lock(&files.written) = Written::default();
    }

    /// Reads the settings and regions of a world that has come, and says what is wrong.
    fn open(&self, name: &Arc<str>) {
        let is_first = !lock(&self.files).contains_key(name);
        self.begin(name);
        self.set_up(name);
        self.read_regions(name);
        if is_first {
            self.tell_begun(name);
        }
    }

    /// Names the flags of a world that did nothing before this version.
    fn tell_begun(&self, name: &Arc<str>) {
        let used = self.state.read().find(name).map(World::used);
        let begun = used.into_iter().flat_map(|used| used.iter());
        let begun = begun.filter(|flag| self.begun.has(*flag));
        let names: Vec<_> = begun.map(Flag::name).collect();
        if !names.is_empty() {
            let what = Message::new("store.begins").arg(names.join(", "));
            self.warn_of_regions(name, what.tone(Tone::Quiet));
        }
    }

    fn warn_of_regions(&self, name: &Arc<str>, what: Message) {
        let file = format!("{}/{REGIONS}", self.folder_of(name).1);
        self.log(&[Problem::of(file, what)]);
    }

    /// Reads the regions of a closed world, and says on the console how it went.
    fn read_regions(&self, name: &Arc<str>) {
        let shown = self.folder_of(name).1;
        match self.load(name, true) {
            Ok((count, problems)) => {
                self.log(&problems);
                if count > 0
                    && let Some(texts) = self.texts.get()
                {
                    let line = Message::new("region.load.done").arg(&**name).arg(count);
                    texts.send(Sender::Console, vec![line]);
                }
            }
            Err(Failed::File(mut problems)) => {
                let what = Message::new("store.closed");
                problems.push(Problem::of(format!("{shown}/{REGIONS}"), what));
                self.log(&problems);
            }
            Err(Failed::Kept(_)) => {}
        }
    }

    /// Whether the settings of a world want regions there.
    fn has_regions(&self, name: &str) -> bool {
        let state = self.state.read();
        let world = state.find(name);
        world.is_none_or(|world| world.settings.regions.enable)
    }

    fn edit<R>(
        &self,
        name: &str,
        edit: impl FnOnce(&mut World) -> std::result::Result<R, Kept>,
    ) -> std::result::Result<R, Kept> {
        let find = |view: &View| view.find(name).map(|world| world.key);
        self.edit_at(find, || Kept::Gone, edit)
    }

    /// Changes the world `find` names; `gone` is the error if there is none.
    fn edit_at<R, E>(
        &self,
        find: impl FnOnce(&View) -> Option<WorldKey>,
        gone: impl Fn() -> E,
        edit: impl FnOnce(&mut World) -> std::result::Result<R, E>,
    ) -> std::result::Result<R, E> {
        self.state.change(&self.handlers, |view| {
            let key = find(view).ok_or_else(&gone)?;
            let mut next = view.clone();
            let result = edit(next.world_mut(key).ok_or_else(&gone)?)?;
            Ok((next, result))
        })
    }

    /// Reads the regions of a world and puts them into force. Answers how many there are and what
    /// does not count. Without `force` changes that are not in the file stay.
    fn load(
        &self,
        name: &Arc<str>,
        force: bool,
    ) -> std::result::Result<(usize, Vec<Problem>), Failed> {
        if !self.has_regions(name) {
            // Nothing to protect, but the settings count.
            let _ = self.edit(name, |world| {
                world.is_open = true;
                Ok(())
            });
            return Err(Failed::Kept(Kept::Off));
        }
        let what = Message::new("admin.running.load").arg(&**name);
        let _running = self.running.begin(what);
        let files = self.files(name);
        let mut disk = lock(&files.disk);
        // From a world of this name that was unloaded a moment ago.
        if let Err(error) = self.save_left(name, &files, &mut disk) {
            return Err(Failed::File(vec![self.failed(name, &error)]));
        }
        let in_file = lock(&files.written).regions.clone();
        let is_unsaved =
            |world: &World| !force && world.is_open && !world.regions.is_same(&in_file);
        if self.state.read().find(name).is_some_and(is_unsaved) {
            return Err(Failed::Kept(Kept::Unsaved));
        }
        let left = match self.take_over(name) {
            Ok(taken) => taken.left.into_iter(),
            Err(error) => return Err(Failed::File(vec![self.failed(name, &error)])),
        };
        if let Err(error) = self.settle(name, &files, &mut disk) {
            return Err(Failed::File(vec![self.failed(name, &error)]));
        }
        let mut file = disk.file.clone();
        let mut loaded = file.load().map_err(Failed::File)?;
        let shown = self.folder_of(name).1;
        loaded.problems.extend(left.map(|left| {
            let what = Message::new("store.left").arg(shown.as_str());
            Problem::of(format!("{FOLDER}/{left}"), what)
        }));
        let regions = loaded.regions;
        // Before anybody asks, and not on a thread that ticks.
        let unknown: Vec<_> = types::prepare(&regions, &self.known).into_iter().collect();
        if !unknown.is_empty() {
            let what = Message::new("store.unknown-types").arg(unknown.join(", "));
            loaded.problems.push(Problem::of(file.name(), what));
        }
        let taken = self.edit(name, |world| {
            if is_unsaved(world) {
                return Err(Kept::Unsaved);
            }
            let old = std::mem::replace(&mut world.regions, regions.clone());
            let was_open = std::mem::replace(&mut world.is_open, true);
            Ok((world.key, was_open.then_some(old)))
        });
        let (key, old) = taken.map_err(Failed::Kept)?;
        if let Some(old) = old {
            self.changers.read(key, &old, &regions);
        }
        self.events.read(key);
        let count = regions.len();
        *disk = Disk {
            file,
            written: regions.clone(),
            is_told: false,
        };
        *lock(&files.written) = Written {
            regions,
            problem: None,
        };
        Ok((count, loaded.problems))
    }

    /// Reads the values of these flags in the regions of a world, which were texts until now, and
    /// names those that make no sense.
    fn learn(&self, name: &Arc<str>, new: &FlagSet) {
        let files = self.files(name);
        // Nobody reads or writes the file meanwhile.
        let mut disk = lock(&files.disk);
        loop {
            let regions = |world: &World| world.is_open.then(|| world.regions.clone());
            let Some(old) = self.state.read().find(name).and_then(regions) else {
                return;
            };
            let Some(read) = read_again(disk.file.name(), &old, new) else {
                return;
            };
            let next = read.regions;
            if !next.is_same(&old) {
                let taken = self.edit(name, |world| {
                    if !world.is_open || !world.regions.is_same(&old) {
                        return Err(Kept::Unsaved);
                    }
                    world.regions = next.clone();
                    Ok(world.key)
                });
                match taken {
                    Ok(world) => {
                        self.changers.changed(world, &old, &next, Changer::File);
                        self.events.changed(world, &old, &next, None);
                    }
                    // Somebody was faster.
                    Err(Kept::Unsaved) => continue,
                    Err(Kept::Off | Kept::Gone) => return,
                }
                // The file says the same as before, so there is nothing to save.
                let mut in_file = lock(&files.written);
                for kept in [&mut in_file.regions, &mut disk.written] {
                    if kept.is_same(&old) {
                        *kept = next.clone();
                    }
                }
            }
            self.log(&read.problems);
            return;
        }
    }

    /// Saves what a world had when it was unloaded.
    fn save_left(&self, name: &Arc<str>, files: &Files, disk: &mut Disk) -> io::Result<()> {
        let left = lock(&files.left).clone();
        let Some(regions) = left else {
            return Ok(());
        };
        if !regions.is_same(&disk.written) {
            self.write(name, files, disk, &regions)?;
        }
        *lock(&files.left) = None;
        Ok(())
    }

    /// Saves a world. Without `always` only if something has changed.
    fn save(&self, name: &Arc<str>, always: bool) -> io::Result<Done> {
        let files = self.files(name);
        let mut disk = lock(&files.disk);
        self.save_left(name, &files, &mut disk)?;
        if !self.has_regions(name) {
            return Ok(Done::Nothing);
        }
        let world = self.state.get();
        let world = world.find(name).filter(|world| world.is_open);
        let Some(regions) = world.map(|world| &world.regions) else {
            return Ok(Done::Nothing);
        };
        if !always && regions.is_same(&disk.written) {
            return Ok(Done::Nothing);
        }
        self.write(name, &files, &mut disk, regions)
    }

    /// Writes the regions of a world, and tells other plugins how it went.
    fn write(
        &self,
        name: &Arc<str>,
        files: &Files,
        disk: &mut Disk,
        regions: &RegionSet,
    ) -> io::Result<Done> {
        let done = self.write_file(disk, regions);
        let problem = match &done {
            Ok(Done::Beside(beside)) => {
                let what = Message::new("store.conflict").arg(beside.as_str());
                Some(Problem::of(disk.file.name(), what))
            }
            Ok(_) => None,
            Err(error) => Some(self.failed(name, error)),
        };
        let problem = problem.map(|problem| Arc::<str>::from(self.plain(&problem)));
        let mut written = lock(&files.written);
        let is_known = problem.is_some() && written.problem == problem;
        written.problem.clone_from(&problem);
        if problem.is_none() {
            written.regions = regions.clone();
        }
        drop(written);
        let id = lock(&self.ids).get(name).cloned();
        if let Some(id) = id.filter(|_| !is_known) {
            let text = problem.map(|problem| problem.to_string());
            self.saved.add(api::Saved::new(id, text));
        }
        done
    }

    fn write_file(&self, disk: &mut Disk, regions: &RegionSet) -> io::Result<Done> {
        let what = Message::new("admin.running.save").arg(disk.file.name());
        let _running = self.running.begin(what);
        let saved = disk.file.save(regions, SystemTime::now())?;
        disk.written = regions.clone();
        match saved {
            Saved::Done(problem) => {
                self.log(problem.as_slice());
                disk.is_told = false;
                Ok(Done::Saved(regions.len()))
            }
            Saved::Conflict(beside) => {
                if !disk.is_told {
                    let what = Message::new("store.conflict").arg(beside.as_str());
                    self.log(&[Problem::of(disk.file.name(), what)]);
                    disk.is_told = true;
                }
                Ok(Done::Beside(beside))
            }
        }
    }

    /// Saves every world that has changed. What fails does not keep the others from it.
    fn save_changed(&self) -> std::result::Result<(), String> {
        let names: Vec<_> = lock(&self.files).keys().cloned().collect();
        let mut failed = Vec::new();
        for name in &names {
            if let Err(error) = self.save(name, false) {
                failed.push(self.plain(&self.failed(name, &error)));
            }
        }
        if failed.is_empty() {
            Ok(())
        } else {
            Err(failed.join("; "))
        }
    }

    fn failed(&self, name: &str, error: &io::Error) -> Problem {
        Problem::failed(format!("{}/{REGIONS}", self.folder_of(name).1), error)
    }

    fn plain(&self, problem: &Problem) -> String {
        let texts = self.texts.get();
        texts.map_or_else(
            || problem.file.clone(),
            |texts| texts.plain(&problem.message()),
        )
    }

    /// The names of the worlds somebody means.
    fn named(&self, which: &Which) -> Vec<Arc<str>> {
        let view = self.state.get();
        match which {
            Which::All => view.worlds().map(|world| Arc::clone(&world.name)).collect(),
            Which::Named(name) => vec![Arc::clone(name)],
            Which::Here(id) => {
                let world = worlds::find(id).and_then(|world| view.world(key(world.0)));
                world
                    .map(|world| Arc::clone(&world.name))
                    .into_iter()
                    .collect()
            }
        }
    }

    /// Reads the regions of a world again. If they cannot be saved before, they stay.
    fn answer_renew(&self, name: &Arc<str>, lines: &mut Vec<Message>) {
        if let Err(error) = self.save(name, false) {
            let line = Message::new("region.save.failed").arg(&**name);
            lines.push(line.arg(error.to_string()).tone(Tone::Error));
        } else {
            self.answer_load(name, false, lines);
        }
    }

    fn answer_load(&self, name: &Arc<str>, force: bool, lines: &mut Vec<Message>) {
        let line = |key: &'static str| Message::new(key).arg(&**name);
        match self.load(name, force) {
            Ok((count, problems)) => {
                lines.push(line("region.load.done").arg(count));
                lines.extend(problems.iter().map(Problem::message));
            }
            Err(Failed::File(problems)) => {
                let view = self.state.get();
                let is_open = view.find(name).is_some_and(|world| world.is_open);
                let first = if is_open {
                    "region.load.kept"
                } else {
                    "region.load.closed"
                };
                lines.push(line(first).tone(Tone::Error));
                lines.extend(problems.iter().map(Problem::message));
            }
            Err(Failed::Kept(Kept::Unsaved)) => {
                lines.push(line("region.load.unsaved").tone(Tone::Error));
            }
            Err(Failed::Kept(Kept::Off)) => lines.push(off(name).tone(Tone::Error)),
            Err(Failed::Kept(Kept::Gone)) => {
                lines.push(Message::new("region.no-world").tone(Tone::Error));
            }
        }
    }

    fn answer_take_back(&self, name: &Arc<str>, which: Option<&str>, lines: &mut Vec<Message>) {
        let line = |key: &'static str| Message::new(key).arg(&**name);
        let (_, shown) = self.folder_of(name);
        match self.take_back(name, which) {
            Ok(Some(Settled { aside, back, .. })) => {
                let path = |folder: String| format!("{shown}/{OTHERS}/{folder}");
                let done = Message::new("region.takeback.done");
                lines.push(done.arg(back.map(path).unwrap_or_default()).arg(&**name));
                if let Some(aside) = aside {
                    lines.push(Message::new("region.takeback.aside").arg(path(aside)));
                }
            }
            Ok(None) => return lines.push(line("region.takeback.none").tone(Tone::Error)),
            Err(what) => {
                lines.push(what.tone(Tone::Error));
                let world = self.state.get();
                if world.find(name).is_none_or(|world| world.is_open) {
                    return;
                }
            }
        }
        self.answer_load(name, true, lines);
    }

    /// Exchanges the files of a world, which is closed afterwards. `None`: there are no others,
    /// and nothing has changed.
    fn take_back(
        &self,
        name: &Arc<str>,
        which: Option<&str>,
    ) -> std::result::Result<Option<Settled>, Message> {
        let failed = |error: io::Error| {
            let line = Message::new("region.takeback.failed").arg(&**name);
            line.arg(error.to_string())
        };
        let identity = lock(&self.identities).get(name).copied();
        let identity =
            identity.ok_or_else(|| Message::new("region.takeback.unknown").arg(&**name))?;
        let files = self.files(name);
        let mut disk = lock(&files.disk);
        self.settle(name, &files, &mut disk).map_err(failed)?;
        let (folder, shown) = self.folder_of(name);
        if !has_aside(&folder, which).map_err(failed)? {
            return Ok(None);
        }
        // Nobody can change regions between the last time they are written and the exchange.
        loop {
            let closed = self.edit(name, |world| {
                if world.is_open
                    && world.settings.regions.enable
                    && !world.regions.is_same(&disk.written)
                {
                    return Err(Kept::Unsaved);
                }
                world.is_open = false;
                Ok(())
            });
            match closed {
                Ok(()) => break,
                Err(Kept::Unsaved) => {
                    let world = self.state.get();
                    let Some(world) = world.find(name) else {
                        continue;
                    };
                    let done = self.write(name, &files, &mut disk, &world.regions);
                    if let Done::Beside(beside) = done.map_err(failed)? {
                        let line = Message::new("region.save.conflict").arg(&**name);
                        return Err(line.arg(beside));
                    }
                }
                Err(Kept::Off | Kept::Gone) => return Err(Message::new("region.no-world")),
            }
        }
        let taken = take_back(&folder, identity, which, SystemTime::now()).map_err(failed)?;
        Self::forget(&files, &mut disk, folder, &shown);
        Ok(taken)
    }

    fn back_up(&self, name: &Arc<str>) -> std::result::Result<(), Message> {
        let line = |key: &'static str| Message::new(key).arg(&**name);
        let failed = |error: io::Error| line("region.save.failed").arg(error.to_string());
        match self.save(name, false).map_err(failed)? {
            Done::Beside(beside) => return Err(line("region.save.conflict").arg(beside)),
            Done::Saved(_) | Done::Nothing => {}
        }
        let files = self.files(name);
        let disk = lock(&files.disk);
        disk.file.keep(SystemTime::now()).map_err(failed)
    }

    fn answer_save(&self, name: &Arc<str>, lines: &mut Vec<Message>) {
        let line = |key: &'static str| Message::new(key).arg(&**name);
        lines.push(match self.save(name, true) {
            Ok(Done::Nothing) if !self.has_regions(name) => off(name).tone(Tone::Error),
            Ok(Done::Saved(count)) => line("region.save.done").arg(count),
            Ok(Done::Beside(beside)) => line("region.save.conflict").arg(beside).tone(Tone::Error),
            Ok(Done::Nothing) => line("region.save.closed").tone(Tone::Error),
            Err(error) => line("region.save.failed")
                .arg(error.to_string())
                .tone(Tone::Error),
        });
    }
}

/// Why regions were not read.
enum Failed {
    /// The file cannot be used.
    File(Vec<Problem>),
    Kept(Kept),
}
