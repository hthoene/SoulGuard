//! What blacklists note: written to the console and into files and told to the staff, and players
//! who are sent away for it. All of it happens in the background; a handler only leaves a note.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike as _, Local, Timelike as _};
use soulguard_core::blacklist::log::{Time, file_name, in_words};
use soulguard_core::blacklist::{Deed, Deeds, On, Recent, Thing};
use soulguard_core::settings::Settings;
use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit::pos::BlockPos;
use soulkit_server::sdk::{Key, OfflinePlayer, Player, Uuid, raw};
use soulkit_server::{Soon, Texts, Wait};

use crate::bypass::Bypass;
use crate::messages;
use crate::movement::NOTIFY;

/// Notes come in bursts, and nobody waits for them.
const WAIT: Wait = Wait {
    quiet: Duration::from_millis(100),
    most: Duration::from_secs(2),
};
/// So many notes wait at the most.
const MOST: usize = 1024;
/// So many bytes for one file wait at the most as long as it cannot be written.
const MOST_BYTES: usize = 1 << 20;

/// Works off notes. Copies share them.
#[derive(Clone, Debug)]
pub struct Journal {
    shared: Arc<Shared>,
    soon: Soon,
}

#[derive(Debug)]
struct Shared {
    /// The plugin's, from which files are named.
    folder: PathBuf,
    texts: Arc<Texts>,
    bypass: Bypass,
    start: Instant,
    recent: Mutex<Recent>,
    waiting: Mutex<Waiting>,
    /// Locked as long as somebody writes files.
    files: Mutex<BTreeMap<PathBuf, Lines>>,
}

#[derive(Debug, Default)]
struct Waiting {
    /// With how often it happened, and when.
    notes: Vec<(Note, u32, DateTime<Local>)>,
    /// How many did not fit any more.
    missed: usize,
    away: Vec<Away>,
}

/// Lines for a file that are not in it yet.
#[derive(Debug, Default)]
struct Lines {
    text: String,
    /// How large the file can get; 0: any size.
    most: u64,
}

/// What somebody did, or tried to.
#[derive(Clone, Debug)]
pub struct Note {
    /// What.
    pub on: On,
    /// With which block or item.
    pub thing: Thing,
    /// Who, with their name; `None`: a dispenser.
    pub player: Option<(u128, String)>,
    /// In which world.
    pub world: Arc<str>,
    /// Where.
    pub place: BlockPos,
    /// Whether it was refused.
    pub is_refused: bool,
    /// Whether the staff is told, and whether it is written down.
    pub deeds: Deeds,
    /// What an admin has written about it.
    pub comment: Option<String>,
    /// The settings of the world.
    pub settings: Arc<Settings>,
}

/// Somebody who is sent away.
#[derive(Clone, Debug)]
pub struct Away {
    /// Who.
    pub player: u128,
    /// What they read.
    pub why: Message,
    /// Whether they cannot come back.
    pub is_banned: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Journal {
    /// Files are named from this folder on.
    pub fn new(folder: PathBuf, texts: Arc<Texts>, bypass: Bypass) -> Self {
        let shared = Arc::new(Shared {
            folder,
            texts,
            bypass,
            start: Instant::now(),
            recent: Mutex::default(),
            waiting: Mutex::default(),
            files: Mutex::default(),
        });
        let working = Arc::clone(&shared);
        let soon = Soon::new("The log of a blacklist", WAIT, move || working.work());
        Self { shared, soon }
    }

    /// Notes it, unless the same was noted a moment ago: then it is only counted.
    pub fn note(&self, note: Note) {
        let who = note.player.as_ref().map_or(0, |(player, _)| *player);
        let after = Duration::from_millis(note.settings.blacklist.repeat_after_ms.into());
        let now = self.shared.start.elapsed();
        let what = (who, note.on, note.thing);
        let Some(times) = lock(&self.shared.recent).note(what, now, after) else {
            return;
        };
        let mut waiting = lock(&self.shared.waiting);
        if waiting.notes.len() < MOST {
            waiting.notes.push((note, times, Local::now()));
        } else {
            waiting.missed += 1;
        }
        drop(waiting);
        self.soon.ask();
    }

    /// Sends somebody away as soon as what they did is noted.
    pub fn send_away(&self, away: Away) {
        lock(&self.shared.waiting).away.push(away);
        self.soon.ask();
    }

    /// Works off what is left. For `disable`.
    pub fn finish(&self) {
        self.soon.finish();
    }
}

impl Shared {
    fn work(&self) -> Result<(), String> {
        let Waiting {
            notes,
            missed,
            away,
        } = std::mem::take(&mut *lock(&self.waiting));
        for (note, times, at) in &notes {
            self.tell(note, *times, at);
        }
        if missed > 0 {
            let line = Message::new("listed.missed").arg(missed);
            self.texts
                .send(Sender::Console, vec![line.tone(Tone::Error)]);
        }
        for away in &away {
            self.send_away(away);
        }
        self.write()
    }

    fn tell(&self, note: &Note, times: u32, at: &DateTime<Local>) {
        let line = about(note, times);
        if note.deeds.has(Deed::Notify) {
            let line = messages::notice(line.clone());
            for staff in self.bypass.known.kept().players.all() {
                if self.bypass.may(staff, NOTIFY) {
                    self.texts.send(Sender::Player(staff), vec![line.clone()]);
                }
            }
        }
        if !note.deeds.has(Deed::Log) {
            return;
        }
        let logging = &note.settings.blacklist.logging;
        if logging.file.enable {
            let time = time(at);
            let player = note.player.as_ref().map_or("", |(_, name)| name);
            let path = self
                .folder
                .join(file_name(&logging.file.path, &time, player));
            let mut files = lock(&self.files);
            let lines = files.entry(path).or_default();
            lines.most = u64::from(logging.file.max_size_mb) << 20;
            if lines.text.len() < MOST_BYTES {
                let line = self.texts.plain(&line).replace(['\n', '\r'], " ");
                lines.text.extend(["[", &time.stamp(), "] ", &line, "\n"]);
            }
        }
        if logging.console.enable {
            self.texts.send(Sender::Console, vec![line]);
        }
    }

    fn send_away(&self, away: &Away) {
        let uuid = Uuid::from_u128(away.player);
        // Without the grant for it nothing happens, which the console says when the list is read.
        // First, because the ban sends them away, too, but with the server's own words.
        let _ = Player::new(uuid).kick(self.texts.text(&away.why, Some(uuid)));
        if away.is_banned {
            let _ = OfflinePlayer::of(uuid).ban(&self.texts.plain(&away.why));
        }
    }

    /// Writes what is not in the files yet. What cannot be written waits for the next time.
    fn write(&self) -> Result<(), String> {
        let mut files = lock(&self.files);
        let mut failed = Vec::new();
        files.retain(|path, lines| match append(path, lines) {
            Ok(()) => false,
            Err(error) => {
                failed.push(format!("{}: {error}", path.display()));
                true
            }
        });
        if failed.is_empty() {
            Ok(())
        } else {
            Err(failed.join("; "))
        }
    }
}

/// Puts the lines at the end of a file, which makes room first if it is full.
fn append(path: &Path, lines: &Lines) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let size = fs::metadata(path).map_or(0, |about| about.len());
    if lines.most > 0 && size > 0 && size + lines.text.len() as u64 > lines.most {
        let mut old = path.as_os_str().to_owned();
        old.push(".old");
        fs::rename(path, old)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(lines.text.as_bytes())
}

fn time(at: &DateTime<Local>) -> Time {
    Time {
        year: at.year(),
        month: at.month(),
        day: at.day(),
        week: (at.ordinal0() + 7 - at.weekday().num_days_from_monday()) / 7,
        hour: at.hour(),
        minute: at.minute(),
        second: at.second(),
    }
}

/// The name of a block or item in words.
pub fn name(thing: Thing) -> String {
    let name = match thing {
        Thing::Block(state) => raw::blocks::state_text(state),
        Thing::Item(item) => Key::from_raw(item).name(),
    };
    in_words(&name.unwrap_or_default())
}

/// The line about a note.
fn about(note: &Note, times: u32) -> Message {
    let (did, tried) = match note.on {
        On::Break => ("listed.did.break", "listed.tried.break"),
        On::DestroyWith => ("listed.did.destroy-with", "listed.tried.destroy-with"),
        On::Place => ("listed.did.place", "listed.tried.place"),
        On::Use => ("listed.did.use", "listed.tried.use"),
        On::Interact => ("listed.did.interact", "listed.tried.interact"),
        On::Drop => ("listed.did.drop", "listed.tried.drop"),
        On::Acquire => ("listed.did.acquire", "listed.tried.acquire"),
        On::Dispense => ("listed.did.dispense", "listed.tried.dispense"),
        On::Equip => ("listed.did.equip", "listed.tried.equip"),
    };
    let mut deed = Message::new(if note.is_refused { tried } else { did });
    if let Some((_, name)) = &note.player {
        deed = deed.arg(name.as_str());
    }
    let deed = deed.arg(name(note.thing));
    let BlockPos { x, y, z } = note.place;
    let key = if times > 1 {
        "listed.noted-often"
    } else {
        "listed.noted"
    };
    let mut line = Message::new(key)
        .arg(deed)
        .arg(&*note.world)
        .arg(format!("{x}, {y}, {z}"));
    if times > 1 {
        line = line.arg(times);
    }
    match &note.comment {
        Some(comment) => Message::new("listed.with-comment")
            .arg(line)
            .arg(comment.as_str()),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::folder;

    use super::*;

    #[test]
    fn a_full_file_makes_room_and_only_one_old_one_stays() {
        let folder = folder("journal");
        let path = folder.join("logs/a.log");
        let lines = |text: &str| Lines {
            text: text.to_owned(),
            most: 10,
        };
        for text in [
            "one\n",
            "two\n",
            "three\n",
            "four\n",
            "a line that is too long\n",
        ] {
            append(&path, &lines(text)).unwrap();
        }
        let read = |name: &str| fs::read_to_string(folder.join("logs").join(name)).unwrap();
        assert_eq!(read("a.log"), "a line that is too long\n");
        assert_eq!(read("a.log.old"), "four\n");
        assert_eq!(fs::read_dir(folder.join("logs")).unwrap().count(), 2);
    }
}
