//! What an import will do.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use soulkit::config::{self, Section as _};
use soulkit::files::{self, Problem};
use soulkit::message::Message;

use super::extra;
use super::folder::{Old, OldBlacklist, OldWorld, has_entries};
use super::options::{Of, values, with};
use super::regions::{Merged, merge};
use crate::blacklist;
use crate::set::RegionSet;
use crate::settings::{self, AT_START, Settings};
use crate::store::folder_name;
use crate::view::{View, World, WorldKey};

/// Which old world is which one here, as an admin says it; `None` leaves it out.
pub type Named = Vec<(String, Option<Arc<str>>)>;

/// Everything an import will do. Nothing has changed yet.
#[derive(Debug)]
pub struct Plan {
    /// The worlds that get regions or settings.
    pub worlds: Vec<PlannedWorld>,
    /// Old worlds with something in them that no world here is.
    pub without_world: Vec<String>,
    /// The files with settings that change.
    pub settings: Vec<NewSettings>,
    /// The blacklists that come over.
    pub blacklists: Vec<NewBlacklist>,
    /// What of the settings and blacklists is not taken over.
    pub lost: Vec<Problem>,
}

/// A world of the plan.
#[derive(Debug)]
pub struct PlannedWorld {
    /// The world here.
    pub key: WorldKey,
    /// Its name.
    pub name: Arc<str>,
    /// Its regions so far.
    pub before: RegionSet,
    /// Its regions afterwards.
    pub after: Merged,
    old: RegionSet,
    /// What old worlds are called here.
    worlds: Arc<BTreeMap<String, Arc<str>>>,
}

/// New values for one of our files.
#[derive(Debug)]
pub struct NewSettings {
    /// The file as problems name it.
    pub file: String,
    /// Which settings, with their values as they will stand there.
    pub values: Vec<(String, String)>,
    path: PathBuf,
    from: Settings,
    to: Settings,
}

/// A blacklist for a world that has none.
#[derive(Debug)]
pub struct NewBlacklist {
    /// The name of the world.
    pub world: Arc<str>,
    /// Our file as problems name it.
    pub file: String,
    /// How many sections it has.
    pub sections: usize,
    path: PathBuf,
    text: String,
}

/// Why nothing can be taken over.
#[derive(Debug)]
pub enum Stop {
    /// These files or entries have to be put right first.
    Files(Vec<Problem>),
    /// The regions of this world are not known, so none may be added.
    Closed(Arc<str>),
    /// Two old worlds would become this one.
    Twice(Arc<str>),
}

impl Plan {
    /// Reads the old regions and compares everything with what is here. `own` is SoulGuard's
    /// folder. Touches files.
    pub fn new(old: &Old, own: &Path, view: &View, named: &Named) -> Result<Self, Stop> {
        let mut problems: Vec<_> = old.config.database().into_iter().collect();
        let mut pairs: Vec<(&OldWorld, &World)> = Vec::new();
        let mut without_world = Vec::new();
        for world in &old.worlds {
            let by_admin = named.iter().find(|(name, _)| *name == world.name);
            let here = match by_admin {
                Some((_, None)) => continue,
                Some((_, Some(name))) => view.find(name),
                None => find(view, &world.name),
            };
            match here {
                Some(here) if pairs.iter().any(|(_, other)| other.key == here.key) => {
                    return Err(Stop::Twice(Arc::clone(&here.name)));
                }
                Some(here) if !here.is_open => return Err(Stop::Closed(Arc::clone(&here.name))),
                Some(here) => {
                    problems.extend(world.config.database());
                    pairs.push((world, here));
                }
                None if world.has_something() => without_world.push(world.name.clone()),
                None => {}
            }
        }
        let names = pairs.iter();
        let names = names.map(|(old, here)| (old.name.clone(), Arc::clone(&here.name)));
        let names: Arc<BTreeMap<_, _>> = Arc::new(names.collect());

        let mut lost = Vec::new();
        let new = new_settings(old, &pairs, own, &mut lost);
        let settings = new.unwrap_or_else(|problem| {
            problems.push(*problem);
            Vec::new()
        });
        let mut worlds = Vec::new();
        let mut blacklists = Vec::new();
        for (world, here) in &pairs {
            if let Some(list) = &world.blacklist {
                match new_blacklist(list, here, own, &mut lost) {
                    Ok(list) => blacklists.extend(list),
                    Err(problem) => problems.push(*problem),
                }
            }
            match world.load() {
                Ok(Some(loaded)) => {
                    let world_of = |name: &str| world_of(&names, view, name);
                    worlds.push(PlannedWorld {
                        key: here.key,
                        name: Arc::clone(&here.name),
                        before: here.regions.clone(),
                        after: merge(&here.regions, &loaded.regions, &world_of),
                        old: loaded.regions,
                        worlds: Arc::clone(&names),
                    });
                }
                Ok(None) => {}
                Err(wrong) => problems.extend(wrong),
            }
        }
        if problems.is_empty() {
            Ok(Self {
                worlds,
                without_world,
                settings,
                blacklists,
                lost,
            })
        } else {
            Err(Stop::Files(problems))
        }
    }
}

impl PlannedWorld {
    /// The regions afterwards, if somebody has changed those of this world since the plan was
    /// made.
    pub fn again(&self, here: &RegionSet, view: &View) -> Merged {
        merge(here, &self.old, &|name| world_of(&self.worlds, view, name))
    }
}

impl NewSettings {
    /// Writes them into the file. Answers which of them it has no place for. Touches files.
    pub fn write(&self) -> io::Result<Vec<String>> {
        config::change(&self.path, &self.from, &self.to)
    }

    /// Those that count from the next start on.
    pub fn at_start(&self) -> impl Iterator<Item = &str> {
        let keys = self.values.iter().map(|(key, _)| key.as_str());
        keys.filter(|key| AT_START.contains(key))
    }
}

impl NewBlacklist {
    /// Writes the file. Touches files.
    pub fn write(&self) -> io::Result<()> {
        files::write(&self.path, self.text.as_bytes())
    }
}

/// A blacklist for a world; `None` if that has one of its own. Lines that are wrong are commented
/// out, because a file with mistakes would not be read.
fn new_blacklist(
    old: &OldBlacklist,
    here: &World,
    own: &Path,
    lost: &mut Vec<Problem>,
) -> Result<Option<NewBlacklist>, Box<Problem>> {
    let file = format!("worlds/{}/{}", folder_name(&here.name), blacklist::FILE);
    let path = own.join(&file);
    let (sections, faults) = blacklist::parse(&old.text);
    let text = blacklist::mend(&old.text, &faults);
    let present = match blacklist::read_text(&path) {
        Ok(present) => present.filter(|text| has_entries(text)),
        Err(what) => return Err(Box::new(Problem::of(file, what))),
    };
    if let Some(present) = present {
        if present != text {
            let what = Message::new("import.why.blacklist");
            lost.push(Problem::of(&*old.shown, what));
        }
        return Ok(None);
    }
    lost.extend(faults.into_iter().map(|fault| fault.problem(&old.shown)));
    Ok(Some(NewBlacklist {
        world: Arc::clone(&here.name),
        file,
        sections: sections.len(),
        path,
        text,
    }))
}

/// The world here with this name, or whose folder has it.
fn find<'v>(view: &'v View, name: &str) -> Option<&'v World> {
    let by_folder = |world: &&World| folder_name(&world.name).eq_ignore_ascii_case(name);
    view.find(name).or_else(|| view.worlds().find(by_folder))
}

fn world_of(names: &BTreeMap<String, Arc<str>>, view: &View, name: &str) -> Option<Arc<str>> {
    let here = || view.find(name).map(|world| Arc::clone(&world.name));
    names.get(name).cloned().or_else(here)
}

/// The settings that will change. What somebody has set here already stays.
fn new_settings(
    old: &Old,
    worlds: &[(&OldWorld, &World)],
    own: &Path,
    lost: &mut Vec<Problem>,
) -> Result<Vec<NewSettings>, Box<Problem>> {
    let mut new = Vec::new();
    let default = Settings::default();
    let was = old.config.over(&default, Of::Server, lost);
    let was = extra::over(&old.extra, was, lost);
    lost.extend(old.extra_messages.iter().map(|file| {
        let what = Message::new("import.why.extra-messages");
        Problem::of(&**file, what)
    }));
    let path = own.join(settings::FILE);
    let here = read(&default, &path, settings::FILE)?;
    let wanted = differing(&default, &was);
    let server = change(
        path,
        settings::FILE.to_owned(),
        &default,
        here,
        wanted,
        lost,
    );
    // On top of that, what differs in single worlds.
    let base = server.to.clone();
    new.push(server);
    for (world, here) in worlds {
        let folder = folder_name(&here.name);
        let file = format!("worlds/{folder}/{}", settings::FILE);
        let path = own.join(&file);
        let now = read(&base, &path, &file)?;
        let wanted = differing(&was, &world.config.over(&was, Of::World, lost));
        new.push(change(path, file, &base, now, wanted, lost));
    }
    new.retain(|new| !new.values.is_empty());
    Ok(new)
}

/// One of our files as it is now. One that is no TOML cannot be changed.
fn read(base: &Settings, path: &Path, name: &str) -> Result<Settings, Box<Problem>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(Box::new(Problem::failed(name, &error))),
    };
    let (settings, problems) = Settings::read_over(base, name, &text);
    match problems.iter().find(|problem| problem.key.is_empty()) {
        Some(problem) => Err(Box::new(problem.clone())),
        None => Ok(settings),
    }
}

/// The settings of `to` that `from` has otherwise.
fn differing(from: &Settings, to: &Settings) -> Vec<(String, String)> {
    let before = values(from);
    let after = values(to).into_iter();
    let is_new = |(key, value): &(String, String)| before.get(key) != Some(value);
    after.filter(is_new).collect()
}

/// `untouched` is what a file without entries means, `from` what it means now.
fn change(
    path: PathBuf,
    file: String,
    untouched: &Settings,
    from: Settings,
    wanted: Vec<(String, String)>,
    lost: &mut Vec<Problem>,
) -> NewSettings {
    let (usual, now) = (values(untouched), values(&from));
    let mut to = from.clone();
    let mut new = Vec::new();
    for (key, value) in wanted {
        let present = now.get(&key);
        if present == Some(&value) {
            continue;
        }
        if present != usual.get(&key) {
            let present = present.map_or("", String::as_str);
            let what = Message::new("import.why.set").arg(present).arg(value);
            lost.push(Problem {
                key,
                ..Problem::of(&*file, what)
            });
            continue;
        }
        if let Some(next) = with(&to, &key, &value) {
            to = next;
            new.push((key, value));
        }
    }
    NewSettings {
        file,
        values: new,
        path,
        from,
        to,
    }
}
