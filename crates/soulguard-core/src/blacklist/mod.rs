//! Blocks and items that somebody may not use, or that are only noted: `blacklist.txt` in the
//! folder of a world.
//!
//! | File | For |
//! |---|---|
//! | `read` | the text of the file: sections, events, actions and options |
//! | `names` | what old names mean today |
//! | `table` | [`Blacklist`]: which sections a block or an item has, and what they answer |
//! | `recent` | that the same deed is noted once and then counted |
//! | `log` | the names of log files, and items in words |
//!
//! The server's numbers of blocks and items are looked up when the file is read. What a handler
//! asks is then one search in a sorted list, and a world without the file has no [`Blacklist`].

pub mod log;
mod names;
mod read;
mod recent;
mod table;

use std::path::Path;
use std::{fs, io};

use soulkit::files::Problem;
use soulkit::message::Message;

pub use read::{Fault, Section, mend, parse};
pub use recent::Recent;
pub use table::{Answer, Blacklist, Thing};

/// The name of the file.
pub const FILE: &str = "blacklist.txt";

/// The largest file that is read.
const MOST_BYTES: u64 = 1 << 20;
/// So many mistakes of a file are named.
const MOST_NAMED: usize = 100;

/// When a section is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum On {
    /// A block is broken.
    Break,
    /// A block is broken with this item in the hand.
    DestroyWith,
    /// A block is placed.
    Place,
    /// An item in the hand is used with a right click.
    Use,
    /// A block is clicked with the right button.
    Interact,
    /// An item is dropped.
    Drop,
    /// An item comes into the inventory.
    Acquire,
    /// A dispenser or dropper gives something out.
    Dispense,
    /// Armour is put on.
    Equip,
}

impl On {
    /// All of them.
    pub const ALL: [Self; 9] = [
        Self::Break,
        Self::DestroyWith,
        Self::Place,
        Self::Use,
        Self::Interact,
        Self::Drop,
        Self::Acquire,
        Self::Dispense,
        Self::Equip,
    ];

    /// The word in the file.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Break => "on-break",
            Self::DestroyWith => "on-destroy-with",
            Self::Place => "on-place",
            Self::Use => "on-use",
            Self::Interact => "on-interact",
            Self::Drop => "on-drop",
            Self::Acquire => "on-acquire",
            Self::Dispense => "on-dispense",
            Self::Equip => "on-equip",
        }
    }
}

/// What a section does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Deed {
    /// It is refused. Does nothing in a whitelist.
    Deny,
    /// It is permitted. Does something only in a whitelist.
    Allow,
    /// The staff is told.
    Notify,
    /// It is written down.
    Log,
    /// The player is told.
    Tell,
    /// The player is sent away.
    Kick,
    /// The player is banned.
    Ban,
}

impl Deed {
    const ALL: [Self; 7] = [
        Self::Deny,
        Self::Allow,
        Self::Notify,
        Self::Log,
        Self::Tell,
        Self::Kick,
        Self::Ban,
    ];

    const fn word(self) -> &'static str {
        match self {
            Self::Deny => "deny",
            Self::Allow => "allow",
            Self::Notify => "notify",
            Self::Log => "log",
            Self::Tell => "tell",
            Self::Kick => "kick",
            Self::Ban => "ban",
        }
    }
}

/// Several [`Deed`]s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Deeds(u8);

impl Deeds {
    /// Whether one of them is in it.
    #[inline]
    pub const fn has(self, deed: Deed) -> bool {
        self.0 >> deed as u8 & 1 == 1
    }

    /// Whether there is none.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    const fn with(self, deed: Deed) -> Self {
        Self(self.0 | 1 << deed as u8)
    }

    const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Reads the file of a world; `None` if there is none. What does not count is named and left out.
/// `name` is the world's folder as problems name it. Touches files.
pub fn load(folder: &Path, name: &str) -> (Option<Vec<Section>>, Vec<Problem>) {
    let name = format!("{name}/{FILE}");
    match read_text(&folder.join(FILE)) {
        Ok(None) => (None, Vec::new()),
        Ok(Some(text)) => {
            let (sections, faults) = parse(&text);
            let more = faults.len().saturating_sub(MOST_NAMED);
            let faults = faults.into_iter().take(MOST_NAMED);
            let mut problems: Vec<_> = faults.map(|fault| fault.problem(&name)).collect();
            if more > 0 {
                problems.push(Problem::of(name, Message::new("store.more").arg(more)));
            }
            (Some(sections), problems)
        }
        Err(what) => (None, vec![Problem::of(name, what)]),
    }
}

/// The text of such a file, also one from an old editor; `None` if there is none. Touches files.
pub fn read_text(path: &Path) -> Result<Option<String>, Message> {
    let unreadable =
        |error: io::Error| Message::new("common.config.unreadable").arg(error.to_string());
    match fs::metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Ok(about) if about.len() > MOST_BYTES => {
            return Err(Message::new("listed.too-large").arg(MOST_BYTES >> 20));
        }
        Ok(_) => {}
        Err(error) => return Err(unreadable(error)),
    }
    Ok(Some(decode(fs::read(path).map_err(unreadable)?)))
}

/// UTF-8, or else the letters of western Windows and Linux systems of old.
fn decode(bytes: Vec<u8>) -> String {
    let text = String::from_utf8(bytes)
        .unwrap_or_else(|error| error.as_bytes().iter().copied().map(char::from).collect());
    match text.strip_prefix('\u{feff}') {
        Some(text) => text.to_owned(),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::folder;

    use super::*;

    #[test]
    fn a_file_is_read_in_old_and_new_letters() {
        let folder = folder("blacklist-letters");
        assert_eq!(load(&folder, "worlds/world"), (None, vec![]));
        let message = |bytes: &[u8]| {
            fs::write(folder.join(FILE), bytes).unwrap();
            let (sections, problems) = load(&folder, "worlds/world");
            assert_eq!(problems, []);
            sections.unwrap()[0].message.clone().unwrap()
        };
        assert_eq!(
            message("\u{feff}[tnt]\r\nmessage=für\r\n".as_bytes()),
            "für"
        );
        assert_eq!(message(b"[tnt]\nmessage=f\xfcr"), "für");
        fs::write(folder.join(FILE), "[tnt]\non-brake=deny\n").unwrap();
        let (_, problems) = load(&folder, "worlds/world");
        assert_eq!(problems[0].file, "worlds/world/blacklist.txt");
        assert_eq!((problems[0].line, &*problems[0].key), (Some(2), "on-brake"));

        let large = vec![b'#'; usize::try_from(MOST_BYTES).unwrap() + 1];
        fs::write(folder.join(FILE), large).unwrap();
        let (sections, problems) = load(&folder, "");
        assert!(sections.is_none() && problems.len() == 1);
    }
}
