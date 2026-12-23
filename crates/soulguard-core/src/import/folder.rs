//! The old folder.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use soulkit::files::Problem;

use super::options::Options;
use crate::store::{self, Loaded, REGIONS};

const CONFIG: &str = "config.yml";
const BLACKLIST: &str = "blacklist.txt";
const WORLDS: &str = "worlds";

/// An old folder with its settings. Its regions are read later, world by world.
#[derive(Debug)]
pub struct Old {
    pub(super) config: Options,
    pub(super) worlds: Vec<OldWorld>,
}

/// The folder of one world.
#[derive(Debug)]
pub(super) struct OldWorld {
    pub(super) name: String,
    pub(super) config: Options,
    /// The blacklist as problems name it, if something is in it.
    pub(super) blacklist: Option<String>,
    regions: PathBuf,
    /// The file with the regions as problems name it.
    shown: String,
}

/// The first of these places where an old folder is. Touches files.
pub fn find(places: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    let is_there = |path: &PathBuf| path.join(WORLDS).is_dir() || path.join(CONFIG).is_file();
    places.into_iter().find(is_there)
}

impl Old {
    /// Reads the settings of a folder and which worlds it has. Touches files.
    pub fn open(folder: &Path) -> Result<Self, Vec<Problem>> {
        let shown = folder.file_name().unwrap_or_default().to_string_lossy();
        let mut problems = Vec::new();
        let config = options(folder, &shown, &mut problems);
        let mut worlds = Vec::new();
        let folders = match folders(&folder.join(WORLDS)) {
            Ok(folders) => folders,
            Err(error) => {
                problems.push(Problem::failed(format!("{shown}/{WORLDS}"), &error));
                Vec::new()
            }
        };
        for name in folders {
            let folder = folder.join(WORLDS).join(&name);
            let shown = format!("{shown}/{WORLDS}/{name}");
            let blacklist = format!("{shown}/{BLACKLIST}");
            let is_used = match text(&folder.join(BLACKLIST)) {
                Ok(text) => text.is_some_and(|text| has_entries(&text)),
                Err(error) => {
                    problems.push(Problem::failed(&*blacklist, &error));
                    false
                }
            };
            worlds.push(OldWorld {
                name,
                config: options(&folder, &shown, &mut problems),
                blacklist: is_used.then_some(blacklist),
                regions: folder.join(REGIONS),
                shown: format!("{shown}/{REGIONS}"),
            });
        }
        if problems.is_empty() {
            Ok(Self { config, worlds })
        } else {
            Err(problems)
        }
    }
}

impl OldWorld {
    /// Its regions; `None` if it never had any. Touches files.
    pub(super) fn load(&self) -> Result<Option<Loaded>, Vec<Problem>> {
        let text =
            text(&self.regions).map_err(|error| vec![Problem::failed(&*self.shown, &error)])?;
        text.map(|text| store::read(&self.shown, &text)).transpose()
    }

    /// Whether something of it would be missing if it were left out. Touches files.
    pub(super) fn has_something(&self) -> bool {
        self.blacklist.is_some() || !self.config.is_empty() || self.regions.exists()
    }
}

/// The settings of a file. Without one there are none.
fn options(folder: &Path, shown: &str, problems: &mut Vec<Problem>) -> Options {
    let file = format!("{shown}/{CONFIG}");
    let read = match text(&folder.join(CONFIG)) {
        Ok(text) => Options::read(&file, text.as_deref().unwrap_or_default()),
        Err(error) => Err(Box::new(Problem::failed(file, &error))),
    };
    read.unwrap_or_else(|problem| {
        problems.push(*problem);
        Options::default()
    })
}

/// The text of a file, if it exists.
fn text(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The names of the folders in a folder, in their order.
fn folders(path: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.path().is_dir() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    names.sort_unstable();
    Ok(names)
}

/// Whether a blacklist has anything but comments.
fn has_entries(text: &str) -> bool {
    let mut lines = text.lines().map(str::trim);
    lines.any(|line| !line.is_empty() && !line.starts_with('#'))
}
