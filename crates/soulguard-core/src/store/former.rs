//! Folders of worlds that had another name before.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use super::REGIONS;

/// How it went with folders of a world that have another name.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TakenOver {
    /// The folders something was taken from.
    pub from: Vec<String>,
    /// Files that stay in them, such as `old/regions.yml`, because the world has its own.
    pub left: Vec<String>,
}

/// Moves what the folder `former` holds into the folder `name`, both in `worlds`, so that nothing
/// of an earlier version is lost, and also what a folder holds whose name only differs in upper
/// and lower case. Nothing is written over; if both have regions, everything stays where it is.
/// Touches files.
///
/// Regions come last: whenever this stops, the next time goes on.
pub fn take_over(worlds: &Path, name: &str, former: &str) -> io::Result<TakenOver> {
    let mut taken = TakenOver::default();
    let folders = names(worlds)?;
    let own = worlds.join(name);
    let has_own = folders.iter().any(|folder| folder == name);
    for folder in &folders {
        let is_other_case = folder.eq_ignore_ascii_case(name);
        if folder == name || !is_other_case && !folder.eq_ignore_ascii_case(former) {
            continue;
        }
        // Where case does not matter, that is the folder itself.
        if is_other_case && !has_own && own.try_exists()? {
            continue;
        }
        let old = worlds.join(folder);
        if !old.is_dir() {
            continue;
        }
        if own.join(REGIONS).try_exists()? && old.join(REGIONS).try_exists()? {
            taken.left.push(format!("{folder}/{REGIONS}"));
            continue;
        }
        let mut files = names(&old)?;
        files.sort_unstable_by_key(|file| file == REGIONS);
        let mut has_moved = false;
        for file in files {
            let to = own.join(&file);
            if to.try_exists()? {
                taken.left.push(format!("{folder}/{file}"));
                continue;
            }
            fs::create_dir_all(&own)?;
            fs::rename(old.join(&file), to)?;
            has_moved = true;
        }
        if has_moved {
            taken.from.push(folder.clone());
        }
        // Only an empty one goes, and one that stays does no harm.
        let _ = fs::remove_dir(&old);
    }
    Ok(taken)
}

/// What is in a folder, in the order of the names; nothing without the folder. No version has
/// written names that are not Unicode.
pub(super) fn names(folder: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut names = Vec::new();
    for entry in entries {
        names.extend(entry?.file_name().into_string());
    }
    names.sort_unstable();
    Ok(names)
}
