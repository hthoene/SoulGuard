//! Which world the regions in a folder belong to. The folder has the name of the world, and a new
//! world can have the name of an old one: then it keeps the files or, if it is to begin empty, those
//! of the old one are put aside, and its own are taken back if they were put aside before.
//!
//! The files of one world never mix with those of another, whenever this stops: what is about to
//! be moved is written down first, and the next call goes on.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::time::{Duration, SystemTime};

use soulkit::{files, uuid};

use super::file::{CONFLICT, FOLDER};
use super::{REGIONS, former::names};

/// Says whose the regions are.
pub const IDENTITY: &str = "identity.txt";
/// Below the folder of a world: what belongs to others of its name.
pub const OTHERS: &str = "other-worlds";

/// What belongs to a world and not to its name. The regions come last.
const FILES: [&str; 3] = [FOLDER, CONFLICT, REGIONS];

const HEAD: &str = "# The world these regions belong to. SoulGuard keeps this file.\n";

/// What has happened to the files of a world.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settled {
    /// Where those of another world are now, below the folder.
    pub aside: Option<String>,
    /// Where those of this world have been.
    pub back: Option<String>,
    /// They were those of another world, and this one keeps them. Said once for a name, so that a
    /// map that is copied afresh again and again is not told of each time.
    pub is_kept: bool,
    /// Nobody could say whose they were, because the file about it is damaged. They count for the
    /// world that is there.
    pub was_damaged: bool,
}

/// What [`IDENTITY`] says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Belongs {
    world: u128,
    /// The files are on their way into this folder.
    aside: Option<String>,
    /// They are on their way out of this one.
    back: Option<String>,
    /// Somebody was told that another world has kept them.
    is_told: bool,
    /// They were those of this world until the present one kept them.
    before: Option<u128>,
}

/// What reading it has shown.
enum Said {
    /// There is no such file yet.
    Nothing,
    Nonsense,
    This(Belongs),
}

impl Belongs {
    fn to(world: u128) -> Self {
        Self {
            world,
            ..Self::default()
        }
    }

    fn read(folder: &Path) -> io::Result<Said> {
        let bytes = match fs::read(folder.join(IDENTITY)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Said::Nothing),
            Err(error) => return Err(error),
        };
        let known = str::from_utf8(&bytes).ok().and_then(Self::parse);
        Ok(known.map_or(Said::Nonsense, Said::This))
    }

    fn parse(text: &str) -> Option<Self> {
        let (mut world, mut aside, mut back, mut is_told) = (None, None, None, false);
        let mut before = None;
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line.split_once(':')?;
            let value = value.trim();
            match key {
                "world" => world = Some(uuid::read(value)?),
                "aside" if is_name(value) => aside = Some(value.to_owned()),
                "back" if is_name(value) => back = Some(value.to_owned()),
                "before" => before = Some(uuid::read(value)?),
                "told" if value == "yes" => is_told = true,
                _ => return None,
            }
        }
        Some(Self {
            world: world?,
            aside,
            back,
            is_told,
            before,
        })
    }

    fn write(&self, folder: &Path) -> io::Result<()> {
        let mut text = format!("{HEAD}world: {}\n", uuid::write(self.world));
        for (key, name) in [("aside", &self.aside), ("back", &self.back)] {
            if let Some(name) = name {
                // Writing into a text never fails.
                let _ = writeln!(text, "{key}: {name}");
            }
        }
        if let Some(before) = self.before {
            let _ = writeln!(text, "before: {}", uuid::write(before));
        }
        if self.is_told {
            text.push_str("told: yes\n");
        }
        fs::create_dir_all(folder)?;
        files::write(&folder.join(IDENTITY), text.as_bytes())
    }
}

/// Sees to it that the files in the folder of a world are those of the world with this identity.
/// Files of which nothing says whose they are count for it. Those of another world become its own
/// unless it `starts_empty`. If there are none, those come back that were put aside for it. Touches
/// files.
pub fn settle(
    folder: &Path,
    world: u128,
    starts_empty: bool,
    now: SystemTime,
) -> io::Result<Settled> {
    let mut settled = Settled::default();
    let mut known = match Belongs::read(folder)? {
        Said::This(known) => known,
        unknown => {
            settled.was_damaged = matches!(unknown, Said::Nonsense);
            Belongs::to(world).write(folder)?;
            come_back(folder, world, &mut settled)?;
            return Ok(settled);
        }
    };
    // An exchange nobody wants any more goes back.
    let comes_back = known.world == world || !starts_empty;
    finish(folder, &mut known, comes_back, &mut settled)?;
    let has_files = has_files(folder)?;
    if known.world != world {
        if starts_empty && has_files {
            known.aside = Some(free_name(folder, known.world, now)?);
            known.write(folder)?;
            finish(folder, &mut known, false, &mut settled)?;
        } else if has_files {
            settled.is_kept = !known.is_told;
            known.is_told = true;
            known.before = Some(known.world);
            known.world = world;
            known.write(folder)?;
        }
    }
    come_back(folder, world, &mut settled)?;
    Ok(settled)
}

/// The folder is that of this world now. If it has no files, its own come back that were put aside.
fn come_back(folder: &Path, world: u128, settled: &mut Settled) -> io::Result<()> {
    if has_files(folder)? {
        return Ok(());
    }
    let back = newest(folder, world)?;
    let is_known = matches!(Belongs::read(folder)?, Said::This(known) if known.world == world);
    if back.is_none() && is_known {
        return Ok(());
    }
    let mut known = Belongs {
        back,
        ..Belongs::to(world)
    };
    known.write(folder)?;
    finish(folder, &mut known, true, settled)
}

/// The world `gone` has been deleted on purpose, or `next` has taken its place: what is still its own
/// here goes aside, whoever keeps the files by the name meanwhile, and `next` gets what was put aside
/// for it. Nothing happens if that is so already. Touches files.
pub fn part(folder: &Path, gone: u128, next: Option<u128>, now: SystemTime) -> io::Result<Settled> {
    let mut settled = Settled::default();
    let mut known = match Belongs::read(folder)? {
        Said::This(known) => known,
        Said::Nothing | Said::Nonsense => Belongs::to(gone),
    };
    finish(folder, &mut known, true, &mut settled)?;
    if known.world == gone || known.before == Some(gone) {
        if has_files(folder)? {
            let holds = std::mem::replace(&mut known.world, gone);
            known.aside = Some(free_name(folder, gone, now)?);
            known.write(folder)?;
            finish(folder, &mut known, false, &mut settled)?;
            known = Belongs::to(holds);
            known.write(folder)?;
        }
        if let Some(next) = next {
            come_back(folder, next, &mut settled)?;
        }
    }
    Ok(settled)
}

/// Brings what was put aside for a world last from its former folder into the one of its name now.
/// Answers whether there was anything. Touches files.
pub fn bring(from: &Path, to: &Path, world: u128) -> io::Result<bool> {
    let Some(name) = newest(from, world)?.filter(|_| from != to) else {
        return Ok(false);
    };
    let others = to.join(OTHERS);
    fs::create_dir_all(&others)?;
    let to = others.join(&name);
    if to.try_exists()? {
        return Ok(false);
    }
    fs::rename(from.join(OTHERS).join(name), to)?;
    Ok(true)
}

/// Gives a copy of a `world` the same regions, if it has no files yet: those in the folder `from`, or
/// those that were put aside there if another world has it now. Answers whether it is so. Touches
/// files.
pub fn copy(from: &Path, to: &Path, world: Option<u128>) -> io::Result<bool> {
    let mut place = from.to_owned();
    if let (Said::This(known), Some(world)) = (Belongs::read(from)?, world)
        && known.world != world
    {
        let Some(aside) = newest(from, world)? else {
            return Ok(false);
        };
        place.extend([OTHERS, &aside]);
    }
    let bytes = match fs::read(place.join(REGIONS)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    if has_files(to)? {
        return Ok(false);
    }
    fs::create_dir_all(to)?;
    files::write(&to.join(REGIONS), &bytes)?;
    Ok(true)
}

/// Gives a world the files that were put aside last, or those in the folder `which`, whoever they
/// belonged to, and puts its own aside. `None`: there are none. Touches files.
pub fn take_back(
    folder: &Path,
    world: u128,
    which: Option<&str>,
    now: SystemTime,
) -> io::Result<Option<Settled>> {
    let mut settled = settle(folder, world, false, now)?;
    let all = aside(folder)?;
    let chosen = match which {
        Some(which) => all.into_iter().find(|name| name == which),
        None => all.into_iter().next_back(),
    };
    let Some(chosen) = chosen else {
        return Ok(None);
    };
    let mut known = Belongs::to(world);
    if has_files(folder)? {
        known.aside = Some(free_name(folder, world, now)?);
        known.write(folder)?;
        let to = known.aside.take();
        move_all(folder, to.as_deref(), None)?;
        settled.aside = to;
    }
    known.back = Some(chosen);
    known.write(folder)?;
    finish(folder, &mut known, true, &mut settled)?;
    Ok(Some(settled))
}

/// Whether [`take_back`] would find anything. Touches files.
pub fn has_aside(folder: &Path, which: Option<&str>) -> io::Result<bool> {
    let all = aside(folder)?;
    Ok(which.map_or(!all.is_empty(), |which| {
        all.iter().any(|name| name == which)
    }))
}

/// What was put aside in the folder of a world, the oldest first. Touches files.
fn aside(folder: &Path) -> io::Result<Vec<String>> {
    let mut all = names(&folder.join(OTHERS))?;
    all.retain(|name| owner(name).is_some());
    Ok(all)
}

/// Ends what was begun. Files that were on their way out come back instead if `comes_back`.
fn finish(
    folder: &Path,
    known: &mut Belongs,
    comes_back: bool,
    settled: &mut Settled,
) -> io::Result<()> {
    if let Some(name) = known.aside.take() {
        if comes_back {
            known.back = Some(name);
        } else {
            move_all(folder, Some(&name), None)?;
            settled.aside = Some(name);
        }
        known.write(folder)?;
    }
    if let Some(name) = known.back.take() {
        move_all(folder, None, Some(&name))?;
        known.write(folder)?;
        settled.back = Some(name);
    }
    Ok(())
}

/// Moves what belongs to a world into a folder of [`OTHERS`], or out of one. What is there already
/// stays.
fn move_all(folder: &Path, to: Option<&str>, from: Option<&str>) -> io::Result<()> {
    let place = |name: Option<&str>| match name {
        Some(name) => folder.join(OTHERS).join(name),
        None => folder.to_owned(),
    };
    let (from, to) = (place(from), place(to));
    fs::create_dir_all(&to)?;
    for file in FILES {
        let (from, to) = (from.join(file), to.join(file));
        if from.try_exists()? && !to.try_exists()? {
            fs::rename(from, to)?;
        }
    }
    if from != folder {
        // Only an empty one goes, and one that stays does no harm.
        let _ = fs::remove_dir(&from);
    }
    Ok(())
}

fn has_files(folder: &Path) -> io::Result<bool> {
    for file in FILES {
        if folder.join(file).try_exists()? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A folder for the files of a world. Names sort by time.
fn free_name(folder: &Path, world: u128, mut now: SystemTime) -> io::Result<String> {
    let last = aside(folder)?.pop();
    loop {
        let name = format!("{}-{}", files::time_name(now), uuid::write(world));
        // Two within a second would have no order.
        if !folder.join(OTHERS).join(&name).try_exists()?
            && last
                .as_ref()
                .is_none_or(|last| last[..TIME] != name[..TIME])
        {
            return Ok(name);
        }
        now += Duration::from_secs(1);
    }
}

/// The length of a time in such a name.
const TIME: usize = "20260101-000000".len();

/// Where the files of this world were put last.
fn newest(folder: &Path, world: u128) -> io::Result<Option<String>> {
    let mut all = aside(folder)?.into_iter().rev();
    Ok(all.find(|name| owner(name) == Some(world)))
}

/// The world in the name of a folder; `None` if SoulGuard has not made it.
fn owner(name: &str) -> Option<u128> {
    let (time, world) = name.split_at_checked(TIME)?;
    let is_time = time.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    uuid::read(world.strip_prefix('-')?).filter(|_| is_time)
}

fn is_name(name: &str) -> bool {
    owner(name).is_some()
}
