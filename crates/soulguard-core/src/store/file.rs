//! The file with the regions of a world.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read as _, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use soulkit::files::{NewFile, Problem};

use super::{Loaded, read, write};
use crate::set::RegionSet;

/// The name of the file.
pub const REGIONS: &str = "regions.yml";

const CONFLICT: &str = "regions.conflict.yml";
const FOLDER: &str = "backups";

/// Backups of one world.
pub const BACKUPS: usize = 5;

/// The least time between two of them.
const HOUR: Duration = Duration::from_hours(1);

/// The `regions.yml` of one world with its backups. It replaces the file only as long as that is
/// the one it has read or written last. So neither an edit by hand nor a file that could not be
/// read is ever lost.
///
/// Whoever does not take over what [`load`](Self::load) gives has to go on with the copy from
/// before it.
#[derive(Clone, Debug)]
pub struct RegionFile {
    folder: PathBuf,
    /// As problems name it.
    name: String,
    /// The file as it was last read or written; `None` if there was none or it was unusable.
    known: Option<Stamp>,
}

/// How saving went.
#[derive(Debug)]
#[must_use]
pub enum Saved {
    /// The regions are in the file. The problem is one with the backup of the old one.
    Done(Option<Problem>),
    /// Somebody else has changed the file, so it stays, and the regions are in the file with this
    /// name.
    Conflict(String),
}

/// What a file is recognised by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    length: u64,
    /// Without it the content decides.
    changed: Option<SystemTime>,
    sum: Sum,
}

/// A checksum (FNV-1a), only to recognise a file, not against somebody who wants to deceive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sum(u64);

impl Sum {
    const EMPTY: Self = Self(0xcbf2_9ce4_8422_2325);

    fn add(&mut self, content: &[u8]) {
        for &byte in content {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// Counts and sums up what goes through it.
struct Summing<W> {
    to: W,
    length: u64,
    sum: Sum,
}

impl<W: Write> Write for Summing<W> {
    fn write(&mut self, content: &[u8]) -> io::Result<usize> {
        let count = self.to.write(content)?;
        self.sum.add(content.get(..count).unwrap_or(content));
        self.length += count as u64;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.flush()
    }
}

impl RegionFile {
    /// The file in the folder of a world. `name` is that folder as problems name it.
    pub fn new(folder: PathBuf, name: &str) -> Self {
        Self {
            folder,
            name: format!("{name}/{REGIONS}"),
            known: None,
        }
    }

    /// As problems name it.
    pub fn name(&self) -> &str {
        &self.name
    }

    fn path(&self) -> PathBuf {
        self.folder.join(REGIONS)
    }

    /// Reads the regions; without a file there are none. If it cannot be used, the problems say
    /// why, and [`save`](Self::save) will leave it as it is. Touches files.
    pub fn load(&mut self) -> Result<Loaded, Vec<Problem>> {
        let failed = |error: io::Error| vec![Problem::failed(&*self.name, &error)];
        // The time from before reading: whoever writes meanwhile leaves a later one.
        let changed = match fs::metadata(self.path()) {
            Ok(about) => about.modified().ok(),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                self.known = None;
                return Ok(Loaded {
                    regions: RegionSet::default(),
                    problems: Vec::new(),
                });
            }
            Err(error) => return Err(failed(error)),
        };
        let text = fs::read_to_string(self.path()).map_err(failed)?;
        let loaded = read(&self.name, &text)?;
        let mut sum = Sum::EMPTY;
        sum.add(text.as_bytes());
        self.known = Some(Stamp {
            length: text.len() as u64,
            changed,
            sum,
        });
        Ok(loaded)
    }

    /// Writes the regions. Whenever the server or the machine stops meanwhile, the old file is
    /// there or the whole new one. Touches files.
    pub fn save(&mut self, regions: &RegionSet, now: SystemTime) -> io::Result<Saved> {
        let path = self.path();
        let mut new = Summing {
            to: NewFile::beside(&path)?,
            length: 0,
            sum: Sum::EMPTY,
        };
        write(regions, &mut new)?;
        let Summing { to, length, sum } = new;
        let new = to.finish()?;
        if !self.is_known(&path)? {
            new.put(&self.folder.join(CONFLICT))?;
            return Ok(Saved::Conflict(CONFLICT.to_owned()));
        }
        // Without a backup it is still better to save than not to.
        let backup = self.back_up(&path, now, HOUR).err();
        new.put(&path)?;
        let about = fs::metadata(&path).ok();
        self.known = Some(Stamp {
            length,
            changed: about
                .filter(|about| about.len() == length)
                .and_then(|about| about.modified().ok()),
            sum,
        });
        let problem = |error| Problem::failed(self.name.replace(REGIONS, FOLDER), &error);
        Ok(Saved::Done(backup.map(problem)))
    }

    /// Whether the file is the one last read or written, or gone.
    fn is_known(&self, path: &Path) -> io::Result<bool> {
        let about = match fs::metadata(path) {
            Ok(about) => about,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(true),
            Err(error) => return Err(error),
        };
        let Some(known) = self.known else {
            return Ok(false);
        };
        if about.len() != known.length {
            return Ok(false);
        }
        if known.changed.is_some() && about.modified().ok() == known.changed {
            return Ok(true);
        }
        let mut sum = Sum::EMPTY;
        let mut file = File::open(path)?;
        let mut buffer = vec![0; 64 * 1024];
        loop {
            match file.read(&mut buffer)? {
                0 => return Ok(sum == known.sum),
                count => sum.add(buffer.get(..count).unwrap_or_default()),
            }
        }
    }

    /// Keeps the file as it is now as a backup, before a change of many regions. Touches files.
    pub fn keep(&self, now: SystemTime) -> io::Result<()> {
        self.back_up(&self.path(), now, Duration::ZERO)
    }

    /// Keeps the file as a backup if there is none of the last `pause`.
    fn back_up(&self, path: &Path, now: SystemTime, pause: Duration) -> io::Result<()> {
        if self.known.is_none() || !path.try_exists()? {
            return Ok(());
        }
        let folder = self.folder.join(FOLDER);
        fs::create_dir_all(&folder)?;
        let mut names = Vec::new();
        for entry in fs::read_dir(&folder)? {
            let name = entry?.file_name().to_string_lossy().into_owned();
            if is_backup(&name) {
                names.push(name);
            }
        }
        // Names sort by time. Those from the future are from a clock that was wrong.
        let last = backup_name(now.checked_sub(pause).unwrap_or(UNIX_EPOCH));
        let name = backup_name(now);
        if names.iter().any(|other| *other > last && *other <= name) {
            return Ok(());
        }
        let to = folder.join(&name);
        // A second name for the same content costs nothing: the next file takes only the first.
        if fs::hard_link(path, &to).is_err() {
            let mut copy = NewFile::beside(&to)?;
            io::copy(&mut File::open(path)?, &mut copy)?;
            copy.finish()?.put(&to)?;
        }
        names.push(name);
        names.sort_unstable();
        names.dedup();
        let surplus = names.len().saturating_sub(BACKUPS);
        for name in names.iter().take(surplus) {
            fs::remove_file(folder.join(name))?;
        }
        Ok(())
    }
}

/// Whether SoulGuard has named the file. Others in the folder are an admin's.
fn is_backup(name: &str) -> bool {
    let time = name.strip_prefix("regions-");
    let time = time.and_then(|name| name.strip_suffix(".yml"));
    time.is_some_and(|time| {
        let is_right = |(at, c): (usize, char)| {
            if at == 8 {
                c == '-'
            } else {
                c.is_ascii_digit()
            }
        };
        time.len() == 15 && time.chars().enumerate().all(is_right)
    })
}

/// The name of a backup made at this time.
fn backup_name(time: SystemTime) -> String {
    format!("regions-{}.yml", time_name(time))
}

/// A time (UTC) as part of the name of a file, such as `20260131-235959`. Names sort by time.
pub fn time_name(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    let (mut days, second) = (seconds / 86_400, seconds % 86_400);
    let is_leap =
        |year: u64| year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
    let mut year = 1970;
    // A clock beyond that is wrong anyway.
    while year < 9999 && days >= 365 + u64::from(is_leap(year)) {
        days -= 365 + u64::from(is_leap(year));
        year += 1;
    }
    let february = 28 + u64::from(is_leap(year));
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    let day = days.min(30) + 1;
    let (hour, minute, second) = (second / 3600, second / 60 % 60, second % 60);
    format!("{year}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}
