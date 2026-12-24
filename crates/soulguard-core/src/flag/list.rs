//! What a flag is, and the list of all of them.

use std::fmt;

use super::{
    FlagSet, Group, Kind, State, extra, foreign, mobs, movement, nature, overrides, players,
    protection,
};

/// A flag, as its place in the list. The number holds only in memory; files and players use the
/// name.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Flag(u8);

/// What holds where no region says anything.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Default {
    /// Whether the subject may build there.
    Build,
    /// A state.
    State(State),
    /// Yes or no.
    Switch(bool),
    /// A whole number.
    Whole(i32),
    /// A decimal number.
    Decimal(f64),
    /// The text of the language files.
    OurText,
    /// A text.
    Text(&'static str),
    /// Nothing: the flag does nothing then.
    Nothing,
}

/// What somebody who sets a flag should know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// Works only with the setting `high-frequency-flags`.
    HighFrequency,
    /// Does nothing until the server tells about what it concerns.
    Waits,
}

/// One entry of the list. The sections write theirs with the functions below.
#[derive(Clone, Copy, Debug)]
pub(super) struct About {
    name: &'static str,
    kind: Kind,
    default: Default,
    group: Group,
    is_nature: bool,
    note: Option<Note>,
}

impl About {
    pub(super) const fn new(name: &'static str, kind: Kind, default: Default) -> Self {
        Self {
            name,
            kind,
            default,
            group: Group::All,
            is_nature: false,
            note: None,
        }
    }

    /// A state that decides instead of the right to build.
    pub(super) const fn build(name: &'static str) -> Self {
        Self::new(name, Kind::State, Default::Build)
    }

    /// A state that allows as long as nobody says otherwise.
    pub(super) const fn allow(name: &'static str) -> Self {
        Self::new(name, Kind::State, Default::State(State::Allow))
    }

    /// Holds for these people unless told otherwise.
    pub(super) const fn group(mut self, group: Group) -> Self {
        self.group = group;
        self
    }

    /// Concerns only what has no subject.
    pub(super) const fn nature(mut self) -> Self {
        self.is_nature = true;
        self
    }

    pub(super) const fn note(mut self, note: Note) -> Self {
        self.note = Some(note);
        self
    }
}

/// Makes the constants of a section and its part of the list. The first number is the end of the
/// section before.
macro_rules! flags {
    (after $start:expr; $($(#[doc = $help:literal])* $name:ident = $about:expr;)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms, reason = "counts the entries")]
        enum Place { $($name,)* End }
        /// The number behind the last flag of this section.
        pub(super) const END: usize = $start + Place::End as usize;
        /// The entries of this section.
        pub(super) const LIST: [super::list::About; Place::End as usize] = [$($about),*];
        /// What each of them is about, in the same order.
        pub(super) const HELP: &[&str] = &[$(concat!($($help),*)),*];
        $($(#[doc = $help])* pub const $name: super::Flag =
            super::Flag::numbered($start + Place::$name as usize);)*
    };
}
pub(super) use flags;

const LIST: [About; extra::END] = {
    let mut all = [overrides::LIST[0]; extra::END];
    let sections: [&[About]; 7] = [
        &overrides::LIST,
        &protection::LIST,
        &mobs::LIST,
        &nature::LIST,
        &movement::LIST,
        &players::LIST,
        &extra::LIST,
    ];
    let (mut at, mut section) = (0, 0);
    while section < sections.len() {
        let mut i = 0;
        while i < sections[section].len() {
            all[at] = sections[section][i];
            at += 1;
            i += 1;
        }
        section += 1;
    }
    assert!(at == all.len(), "a section names the wrong one before it");
    all
};

/// What the flags are about, by section. Apart from the list, which decisions read.
const HELP: [&[&str]; 7] = [
    overrides::HELP,
    protection::HELP,
    mobs::HELP,
    nature::HELP,
    movement::HELP,
    players::HELP,
    extra::HELP,
];

/// The entries of the list, by number.
static ABOUT: [About; Flag::COUNT] = LIST;

impl Flag {
    /// How many flags of our own there are. Those of other plugins have the numbers behind them.
    pub const COUNT: usize = LIST.len();

    #[allow(
        clippy::cast_possible_truncation,
        reason = "checked to be below 256, by the compiler"
    )]
    pub(super) const fn numbered(number: usize) -> Self {
        assert!(number < FlagSet::CAPACITY, "too many flags");
        Self(number as u8)
    }

    /// All flags, in the order they are shown: our own, then those of other plugins.
    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        (0..Self::COUNT + foreign::count()).map(Self::numbered)
    }

    /// Our own flags.
    pub fn ours() -> impl ExactSizeIterator<Item = Self> {
        (0..Self::COUNT).map(Self::numbered)
    }

    /// The flag with this name; upper and lower case do not matter.
    pub fn find(name: &str) -> Option<Self> {
        Self::all().find(|flag| flag.name().eq_ignore_ascii_case(name))
    }

    /// Its place in the list, below [`FlagSet::CAPACITY`].
    #[inline]
    pub const fn number(self) -> usize {
        self.0 as usize
    }

    #[inline]
    fn about(self) -> &'static About {
        let ours = ABOUT.get(self.number());
        ours.unwrap_or_else(|| foreign::about(self))
    }

    /// As it stands in files and commands.
    pub fn name(self) -> &'static str {
        self.about().name
    }

    /// What it is about, in English.
    pub fn help(self) -> &'static str {
        let mut all = HELP.iter().copied().flatten();
        let ours = all.nth(self.number()).map(|help| help.trim());
        ours.unwrap_or_else(|| foreign::help(self))
    }

    /// What values it has.
    pub fn kind(self) -> Kind {
        self.about().kind
    }

    /// What holds where no region says anything.
    pub fn default(self) -> Default {
        self.about().default
    }

    /// For whom a value holds without a group of its own.
    pub fn group(self) -> Group {
        self.about().group
    }

    /// Whether it concerns only what has no subject, such as falling leaves. Everything of that
    /// kind counts as non-member, so the groups for members and owners make no sense.
    pub fn is_nature(self) -> bool {
        self.about().is_nature
    }

    /// What somebody who sets it should know.
    pub fn note(self) -> Option<Note> {
        self.about().note
    }
}

impl fmt::Debug for Flag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Display for Flag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::flag;

    #[test]
    fn names_are_unique_and_found_again() {
        let names: BTreeSet<_> = Flag::ours().map(Flag::name).collect();
        assert_eq!(names.len(), Flag::COUNT);
        for one in Flag::ours() {
            assert_eq!(Flag::find(&one.name().to_uppercase()), Some(one));
            let is_plain = |c: char| c.is_ascii_lowercase() || c == '-';
            assert!(one.name().chars().all(is_plain), "{one}");
        }
        assert_eq!(Flag::find("exp-drop"), None);
    }

    #[test]
    fn constants_name_their_own_entries() {
        let some = [
            (flag::PASSTHROUGH, "passthrough"),
            (flag::BUILD, "build"),
            (flag::CREEPER_EXPLOSION, "creeper-explosion"),
            (flag::COPPER_FADE, "copper-fade"),
            (flag::ENTRY, "entry"),
            (flag::POTION_SPLASH, "potion-splash"),
            (flag::GODMODE, "godmode"),
        ];
        for (one, name) in some {
            assert_eq!(one.name(), name);
        }
        assert_eq!(flag::COPPER_FADE.help(), "Copper weathering.");
        assert_eq!(flag::ENTRY.help(), "Coming in by any means.");
    }

    #[test]
    fn defaults_fit_the_kind_of_value() {
        for one in Flag::all() {
            let fits = match one.default() {
                Default::Build | Default::State(_) => one.kind() == Kind::State,
                Default::Switch(_) => one.kind() == Kind::Switch,
                Default::Whole(_) => one.kind() == Kind::Whole,
                Default::Decimal(_) => one.kind() == Kind::Decimal,
                Default::OurText | Default::Text(_) => one.kind() == Kind::Text,
                Default::Nothing => true,
            };
            assert!(fits, "{one}");
        }
    }

    #[test]
    fn groups_other_than_all_are_those_of_the_specification() {
        let others: Vec<_> = Flag::ours()
            .filter(|flag| flag.group() != Group::All)
            .map(|flag| (flag, flag.group()))
            .collect();
        let expected = [
            (flag::ENTRY, Group::Nonmembers),
            (flag::EXIT, Group::Nonmembers),
            (flag::SPAWN, Group::Members),
        ];
        assert_eq!(others, expected);
    }
}
