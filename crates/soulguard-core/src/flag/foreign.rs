//! Flags of other plugins.
//!
//! They have the numbers behind our own, so regions, files, commands and placeholders treat them
//! like ours; only no rule asks for them. The list only grows: a flag stays known until the server
//! stops, whatever becomes of its plugin.

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use super::list::About;
use super::{Default, Entries, Flag, FlagSet, Group, Kind, Value};

/// Characters of a name.
pub const MAX_NAME: usize = 64;

/// Characters of the sentence that says what a flag is about.
const MAX_HELP: usize = 256;

/// Bytes of a default text.
const MAX_TEXT: usize = 1024;

/// How many flags of other plugins there can be.
const MOST: usize = FlagSet::CAPACITY - Flag::COUNT;

/// The kinds of values flags of other plugins can have, by the words for them.
pub const KINDS: [(&str, Kind); 7] = [
    ("state", Kind::State),
    ("switch", Kind::Switch),
    ("whole", Kind::Whole),
    ("decimal", Kind::Decimal),
    ("text", Kind::Text),
    ("list", Kind::List(Entries::Names)),
    ("place", Kind::Place),
];

/// A flag as another plugin describes it.
#[derive(Clone, Copy, Debug, core::default::Default)]
pub struct New<'a> {
    /// ASCII letters, digits, `-` and `_`, a letter first.
    pub name: &'a str,
    /// One of [`KINDS`].
    pub kind: &'a str,
    /// What holds where no region says anything, as a player types it. Lists and places have none.
    pub default: Option<&'a str>,
    /// For whom a value holds without a group of its own; `None` for everybody.
    pub group: Option<&'a str>,
    /// What it is about, in one sentence.
    pub help: &'a str,
    /// The id of the plugin.
    pub plugin: &'a str,
}

/// Why a flag of another plugin is not taken in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAdded {
    /// This cannot be a name.
    Name,
    /// There is no such kind of values.
    Kind,
    /// The default does not fit the kind.
    Default,
    /// There is no such group.
    Group,
    /// SoulGuard has a flag with this name.
    Ours,
    /// Another plugin has one, with another kind of values.
    Taken {
        /// The plugin that came first.
        by: &'static str,
        /// The word for its kind.
        kind: &'static str,
    },
    /// There are as many as there can be.
    Full,
}

struct Foreign {
    about: About,
    help: &'static str,
    plugin: &'static str,
}

static LIST: [OnceLock<Foreign>; MOST] = [const { OnceLock::new() }; MOST];

/// How many of them are taken, raised only after the entry is there.
static COUNT: AtomicUsize = AtomicUsize::new(0);

/// Held by whoever adds one.
static ADDING: Mutex<()> = Mutex::new(());

pub(super) fn count() -> usize {
    COUNT.load(Ordering::Acquire)
}

fn entry(flag: Flag) -> Option<&'static Foreign> {
    LIST.get(flag.number().checked_sub(Flag::COUNT)?)?.get()
}

#[cold]
pub(super) fn about(flag: Flag) -> &'static About {
    static NOTHING: About = About::new("", Kind::Text, Default::Nothing);
    // Nobody has a flag that is not in the list.
    entry(flag).map_or(&NOTHING, |entry| &entry.about)
}

pub(super) fn help(flag: Flag) -> &'static str {
    entry(flag).map_or("", |entry| entry.help)
}

/// Keeps a text for as long as the server runs. There are few, and each only once.
fn keep(text: &str) -> &'static str {
    Box::leak(text.into())
}

/// In one line and not too long.
fn line(text: &str) -> &'static str {
    let plain = |c: char| if c.is_control() { ' ' } else { c };
    let line: String = text.trim().chars().take(MAX_HELP).map(plain).collect();
    keep(&line)
}

fn is_name(name: &str) -> bool {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    let is_group = || {
        let end = name.len().checked_sub("-group".len());
        // In a file that is the group of another flag.
        end.is_some_and(|end| name[end..].eq_ignore_ascii_case("-group"))
    };
    name.len() <= MAX_NAME
        && name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(is_plain)
        && !is_group()
}

/// The word for a kind.
fn word(kind: Kind) -> &'static str {
    let mut kinds = KINDS.iter();
    let known = kinds.find(|(_, known)| *known == kind);
    known.map_or("", |(word, _)| word)
}

fn default(kind: Kind, text: &str) -> Option<Default> {
    Some(match Value::parse(kind, text, "").ok()? {
        Value::State(state) => Default::State(state),
        Value::Switch(on) => Default::Switch(on),
        Value::Whole(number) => Default::Whole(number),
        Value::Decimal(number) => Default::Decimal(number),
        Value::Text(text) if text.len() <= MAX_TEXT => Default::Text(keep(&text)),
        _ => return None,
    })
}

impl Flag {
    /// Takes in a flag of another plugin, and answers whether it is new. Two plugins share one
    /// with the same name and kind; what the first one says about it counts.
    pub fn add(new: &New<'_>) -> Result<(Self, bool), NotAdded> {
        if !is_name(new.name) {
            return Err(NotAdded::Name);
        }
        if Self::is_ours(new.name) {
            return Err(NotAdded::Ours);
        }
        let mut kinds = KINDS.iter();
        let kind = kinds.find(|(word, _)| *word == new.kind);
        let kind = kind.ok_or(NotAdded::Kind)?.1;
        let group = new
            .group
            .map(|group| Group::find(group).ok_or(NotAdded::Group));
        let group = group.transpose()?.unwrap_or(Group::All);

        let _adding = ADDING.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = Self::find(new.name) {
            if known.kind() == kind {
                return Ok((known, false));
            }
            return Err(NotAdded::Taken {
                by: known.plugin().unwrap_or_default(),
                kind: word(known.kind()),
            });
        }
        let count = count();
        let place = LIST.get(count).ok_or(NotAdded::Full)?;
        let default = new
            .default
            .map(|text| default(kind, text).ok_or(NotAdded::Default));
        let default = default.transpose()?.unwrap_or(Default::Nothing);
        place.get_or_init(|| Foreign {
            about: About::new(keep(new.name), kind, default).group(group),
            help: line(new.help),
            plugin: line(new.plugin),
        });
        COUNT.store(count + 1, Ordering::Release);
        Ok((Self::numbered(Self::COUNT + count), true))
    }

    /// The plugin a flag comes from; `None` for our own.
    pub fn plugin(self) -> Option<&'static str> {
        entry(self).map(|entry| entry.plugin)
    }
}

impl fmt::Display for NotAdded {
    /// For a log.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Name => write!(
                f,
                "a name has at most {MAX_NAME} letters, digits, - and _, begins with a letter and \
                 does not end in -group"
            ),
            Self::Kind => {
                let kinds = KINDS.map(|(word, _)| word).join(", ");
                write!(f, "the kinds are {kinds}")
            }
            Self::Default => f.write_str("the default does not fit the kind"),
            Self::Group => {
                let groups = Group::ALL.map(Group::name).join(", ");
                write!(f, "the groups are {groups}")
            }
            Self::Ours => f.write_str("SoulGuard has a flag with this name"),
            Self::Taken { by, kind } => {
                write!(
                    f,
                    "{by} has a flag with this name already, of the kind {kind}"
                )
            }
            Self::Full => write!(f, "there are {MOST} flags of other plugins already"),
        }
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use core::default::Default as _;

    use super::*;

    /// A hundred flags of all kinds, always the same ones.
    pub(crate) fn hundred() -> Vec<Flag> {
        let flags = (0..100).map(|number| {
            let new = New {
                name: &format!("test-{number}"),
                kind: KINDS[number % KINDS.len()].0,
                group: (number % 3 == 0).then_some("members"),
                plugin: "tests",
                ..New::default()
            };
            Flag::add(&new).unwrap().0
        });
        flags.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::hundred;
    use super::*;

    const PAY: New<'_> = New {
        name: "pay",
        kind: "state",
        default: None,
        group: None,
        help: "",
        plugin: "jobs",
    };

    #[test]
    fn what_a_plugin_says_of_its_flag_is_known() {
        let text = |kind, default| {
            let name = format!("Known-{kind}");
            let new = New {
                name: &name,
                kind,
                default: Some(default),
                group: Some("NON_MEMBERS"),
                help: " What it\nis. ",
                ..PAY
            };
            Flag::add(&new).unwrap().0
        };
        let flag = text("decimal", "0.5");
        assert_eq!(Flag::find("known-DECIMAL"), Some(flag));
        assert_eq!((flag.name(), flag.kind()), ("Known-decimal", Kind::Decimal));
        assert_eq!(
            (flag.default(), flag.group()),
            (Default::Decimal(0.5), Group::Nonmembers)
        );
        assert_eq!((flag.help(), flag.plugin()), ("What it is.", Some("jobs")));
        assert!(!flag.is_extra() && !flag.is_nature() && flag.note().is_none());
        assert_eq!(text("text", "a b").default(), Default::Text("a b"));
        assert!(Flag::all().any(|one| one == flag) && !Flag::ours().any(|one| one == flag));
        assert_eq!(FlagSet::of(&[flag]).iter().collect::<Vec<_>>(), [flag]);
        assert_eq!(super::super::BUILD.plugin(), None);
        for (number, flag) in hundred().into_iter().enumerate() {
            assert_eq!(flag.kind(), KINDS[number % KINDS.len()].1);
        }
    }

    #[test]
    fn a_name_belongs_to_whoever_comes_first() {
        let other = New {
            plugin: "shops",
            default: Some("deny"),
            ..PAY
        };
        let (flag, is_new) = Flag::add(&PAY).unwrap();
        assert!(is_new && Flag::add(&other) == Ok((flag, false)));
        assert_eq!(
            (flag.plugin(), flag.default()),
            (Some("jobs"), Default::Nothing)
        );
        let text = New {
            name: "PAY",
            kind: "text",
            ..other
        };
        let taken = NotAdded::Taken {
            by: "jobs",
            kind: "state",
        };
        assert_eq!(Flag::add(&text), Err(taken));
        for ours in [
            "Build",
            "creeper_explosion",
            "keep-inventory",
            "permit-completely",
        ] {
            let new = New { name: ours, ..PAY };
            assert_eq!(Flag::add(&new), Err(NotAdded::Ours), "{ours}");
        }
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        let long = "a".repeat(MAX_NAME + 1);
        for name in ["", "-e", "1st", "a b", "a.b", "ä", "pay-Group", &long] {
            assert_eq!(
                Flag::add(&New { name, ..PAY }),
                Err(NotAdded::Name),
                "{name}"
            );
        }
        let other = New {
            name: "nonsense",
            ..PAY
        };
        let default = Some("maybe");
        for (new, why) in [
            (
                New {
                    kind: "time",
                    ..other
                },
                NotAdded::Kind,
            ),
            (New { default, ..other }, NotAdded::Default),
            (
                New {
                    kind: "list",
                    default,
                    ..other
                },
                NotAdded::Default,
            ),
            (
                New {
                    group: Some("friends"),
                    ..other
                },
                NotAdded::Group,
            ),
        ] {
            assert_eq!(Flag::add(&new), Err(why));
            assert_ne!(why.to_string(), "");
        }
        assert_eq!(Flag::find("nonsense"), None);
    }
}
