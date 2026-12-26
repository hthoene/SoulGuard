//! The values of flags, read from what players and files write.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

pub use soulkit_protect::effect::{GameMode, Weather};

use super::Entries;
use crate::types::Types;

/// Entries of one list.
pub const MAX_ENTRIES: usize = 4096;

/// What values a flag has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `allow` or `deny`.
    State,
    /// `true` or `false`.
    Switch,
    /// A whole number.
    Whole,
    /// A decimal number.
    Decimal,
    /// Any text; an empty one is a value, too.
    Text,
    /// A time of day from `0` to `24000`, or `+n` and `-n` relative to the world's.
    Time,
    /// A game mode.
    GameMode,
    /// `clear` or `rain`.
    Weather,
    /// A place with the direction one looks there.
    Place,
    /// `allow`, `deny` or `force`.
    Glide,
    /// A level of experience, or what a placeholder stands for: `5 XP`, `30 %plugin_name%`.
    Level,
    /// A permission, one word.
    Permission,
    /// How many there may be, a whole number from 0 on.
    Count,
    /// Several entries.
    List(Entries),
}

/// The value of a flag.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Of [`Kind::State`].
    State(State),
    /// Of [`Kind::Switch`].
    Switch(bool),
    /// Of [`Kind::Whole`] and [`Kind::Count`].
    Whole(i32),
    /// Of [`Kind::Decimal`]; always finite.
    Decimal(f64),
    /// Of [`Kind::Text`], [`Kind::Time`] and [`Kind::Permission`].
    Text(Arc<str>),
    /// Of [`Kind::GameMode`].
    GameMode(GameMode),
    /// Of [`Kind::Weather`].
    Weather(Weather),
    /// Of [`Kind::Place`].
    Place(Arc<Place>),
    /// Of [`Kind::Glide`].
    Glide(Glide),
    /// Of [`Kind::Level`].
    Level(Arc<Level>),
    /// Of [`Kind::List`].
    List(List),
}

/// The entries of a list. Copies share them, and what they stand for on this server.
#[derive(Clone, Debug, Default)]
pub struct List(Arc<Listed>);

#[derive(Debug, Default)]
struct Listed {
    entries: Box<[Arc<str>]>,
    /// Only of lists that name types.
    types: OnceLock<Arc<Types>>,
}

/// Permitted or refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    /// Permitted.
    Allow,
    /// Refused.
    Deny,
}

/// What happens to players in the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glide {
    /// What the game does.
    Allow,
    /// They do not glide.
    Deny,
    /// They glide, with elytra or without.
    Force,
}

/// A place in a world.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The world's name.
    pub world: Arc<str>,
    /// Where in it.
    pub at: [f64; 3],
    /// The direction one looks, in degrees.
    pub yaw: f32,
    /// How far down one looks, in degrees.
    pub pitch: f32,
}

/// A number players are compared with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    /// The number.
    pub number: i64,
    /// The placeholder, with its `%`, that says which number a player has; `None`: their level of
    /// experience does.
    pub of: Option<Arc<str>>,
}

/// Why a text is no value of a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// It does not have the form of this kind.
    Form(Kind),
    /// The list has more than [`MAX_ENTRIES`].
    TooMany,
}

impl List {
    /// The types the entries name. `find` looks them up, once for all copies; `None` if it cannot.
    #[inline]
    pub fn types(&self, find: impl FnOnce(&[Arc<str>]) -> Option<Arc<Types>>) -> Option<&Types> {
        if let Some(types) = self.0.types.get() {
            return Some(types);
        }
        let found = find(&self.0.entries)?;
        Some(self.0.types.get_or_init(|| found))
    }

    /// The same entries, which name these types from now on.
    pub(crate) fn with_types(&self, types: Arc<Types>) -> Self {
        Self(Arc::new(Listed {
            entries: self.0.entries.clone(),
            types: types.into(),
        }))
    }
}

impl From<Vec<Arc<str>>> for List {
    fn from(entries: Vec<Arc<str>>) -> Self {
        Self(Arc::new(Listed {
            entries: entries.into(),
            types: OnceLock::new(),
        }))
    }
}

impl Deref for List {
    type Target = [Arc<str>];

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0.entries
    }
}

impl PartialEq for List {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl Eq for List {}

impl Hash for List {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

impl State {
    /// As it stands in files and commands.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }
}

impl Glide {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Allow, Self::Deny, Self::Force];

    /// As it stands in files and commands.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
            Self::Force => "force",
        }
    }
}

impl Place {
    /// Reads `x,y,z` or `x,y,z,yaw,pitch`.
    fn parse(text: &str, world: &str) -> Option<Self> {
        let mut numbers = [0.0; 5];
        let mut count = 0;
        for part in text.split(',') {
            *numbers.get_mut(count)? = decimal(part)?;
            count += 1;
        }
        let [x, y, z, yaw, pitch] = numbers;
        #[allow(clippy::cast_possible_truncation, reason = "a direction needs no more")]
        let (yaw, pitch) = (yaw as f32, pitch as f32);
        (matches!(count, 3 | 5) && yaw.is_finite() && pitch.is_finite()).then(|| Self {
            world: world.into(),
            at: [x, y, z],
            yaw,
            pitch,
        })
    }
}

impl Level {
    /// Reads `<number> XP` or `<number> %placeholder%`. A number alone means `XP`.
    fn parse(text: &str) -> Option<Self> {
        let (number, of) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        let (number, of) = (number.parse().ok()?, of.trim());
        let name = of.strip_prefix('%').and_then(|of| of.strip_suffix('%'));
        let is_name = |name: &str| !name.is_empty() && !name.contains(['%', '\n']);
        match name {
            Some(name) if is_name(name) => Some(Self {
                number,
                of: Some(of.into()),
            }),
            None if of.is_empty() || of.eq_ignore_ascii_case("xp") => {
                Some(Self { number, of: None })
            }
            _ => None,
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.number, self.of.as_deref().unwrap_or("XP"))
    }
}

impl Value {
    /// Reads what a player types or a file has as one text. A list separates its entries by
    /// commas; one of commands takes quotes and brackets into account. A place gets `world`,
    /// which nothing else needs.
    pub fn parse(kind: Kind, text: &str, world: &str) -> Result<Self, Wrong> {
        let word = text.trim();
        let is = |name: &str| word.eq_ignore_ascii_case(name);
        let value = match kind {
            Kind::State => [State::Allow, State::Deny]
                .into_iter()
                .find(|state| is(state.name()))
                .map(Self::State),
            Kind::Switch => [true, false]
                .into_iter()
                .find(|&on| is(if on { "true" } else { "false" }))
                .map(Self::Switch),
            Kind::Whole => word.parse().ok().map(Self::Whole),
            Kind::Decimal => decimal(word).map(Self::Decimal),
            Kind::Text => Some(Self::Text(text.into())),
            Kind::Time => is_time(word).then(|| Self::Text(word.into())),
            Kind::GameMode => GameMode::ALL
                .into_iter()
                .find(|mode| is(mode.name()))
                .map(Self::GameMode),
            Kind::Weather => match () {
                () if is("clear") => Some(Self::Weather(Weather::Clear)),
                () if is("rain") || is("downfall") => Some(Self::Weather(Weather::Rain)),
                () => None,
            },
            Kind::Place => Place::parse(word, world).map(|place| Self::Place(Arc::new(place))),
            Kind::Glide => Glide::ALL
                .into_iter()
                .find(|glide| is(glide.name()))
                .map(Self::Glide),
            Kind::Level => Level::parse(word).map(|level| Self::Level(Arc::new(level))),
            Kind::Permission => is_permission(word).then(|| Self::Text(word.into())),
            Kind::Count => {
                let count = word.parse().ok().filter(|count| *count >= 0);
                count.map(Self::Whole)
            }
            Kind::List(entries) => {
                let texts = entries.split(text).map_err(|_| Wrong::Form(kind))?;
                return Self::list(entries, texts);
            }
        };
        value.ok_or(Wrong::Form(kind))
    }

    /// A list of these entries. Empty ones are left out, repeated ones stand once.
    pub fn list<'a>(
        entries: Entries,
        texts: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, Wrong> {
        let mut seen = std::collections::HashSet::new();
        let mut list: Vec<Arc<str>> = Vec::new();
        for text in texts {
            let entry = entries.tidy(text);
            let Some(entry) = entry.map_err(|_| Wrong::Form(Kind::List(entries)))? else {
                continue;
            };
            if seen.insert(Arc::clone(&entry)) {
                if list.len() == MAX_ENTRIES {
                    return Err(Wrong::TooMany);
                }
                list.push(entry);
            }
        }
        Ok(Self::List(list.into()))
    }

    /// Whether a flag of this kind can have it.
    pub fn is(&self, kind: Kind) -> bool {
        match self {
            Self::State(_) => kind == Kind::State,
            Self::Switch(_) => kind == Kind::Switch,
            Self::Whole(count) => kind == Kind::Whole || kind == Kind::Count && *count >= 0,
            Self::Decimal(number) => kind == Kind::Decimal && number.is_finite(),
            Self::Text(text) => match kind {
                Kind::Text => true,
                Kind::Time => is_time(text),
                Kind::Permission => is_permission(text),
                _ => false,
            },
            Self::GameMode(_) => kind == Kind::GameMode,
            Self::Weather(_) => kind == Kind::Weather,
            Self::Place(_) => kind == Kind::Place,
            Self::Glide(_) => kind == Kind::Glide,
            Self::Level(_) => kind == Kind::Level,
            Self::List(_) => matches!(kind, Kind::List(_)),
        }
    }
}

/// As a player types it; an entry of a list with a comma in it stands in quotes. The world of a
/// place is left out.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::State(state) => f.write_str(state.name()),
            Self::Switch(on) => write!(f, "{on}"),
            Self::Whole(number) => write!(f, "{number}"),
            Self::Decimal(number) => write!(f, "{number}"),
            Self::Text(text) => f.write_str(text),
            Self::GameMode(mode) => f.write_str(mode.name()),
            Self::Weather(weather) => f.write_str(weather.name()),
            Self::Level(level) => write!(f, "{level}"),
            Self::Place(place) => {
                let [x, y, z] = place.at;
                write!(f, "{x},{y},{z},{},{}", place.yaw, place.pitch)
            }
            Self::Glide(glide) => f.write_str(glide.name()),
            Self::List(list) => {
                for (index, entry) in list.iter().enumerate() {
                    f.write_str(if index == 0 { "" } else { "," })?;
                    if entry.contains(',') {
                        write!(f, "\"{entry}\"")?;
                    } else {
                        f.write_str(entry)?;
                    }
                }
                Ok(())
            }
        }
    }
}

/// A finite decimal number.
fn decimal(text: &str) -> Option<f64> {
    let number: f64 = text.trim().parse().ok()?;
    number.is_finite().then_some(number)
}

fn is_permission(text: &str) -> bool {
    !text.is_empty() && !text.contains(|c: char| c.is_whitespace() || c.is_control())
}

fn is_time(text: &str) -> bool {
    match text.strip_prefix(['+', '-']) {
        Some(ticks) => ticks.bytes().all(|c| c.is_ascii_digit()) && ticks.parse::<i32>().is_ok(),
        None => text.parse::<u32>().is_ok_and(|ticks| ticks <= 24_000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(kind: Kind, text: &str) -> Option<String> {
        let value = Value::parse(kind, text, "world").ok()?;
        assert!(value.is(kind), "{kind:?} {text}");
        Some(value.to_string())
    }

    #[test]
    fn values_are_read_and_written() {
        for (kind, text, expected) in [
            (Kind::State, " ALLOW", Some("allow")),
            (Kind::State, "yes", None),
            (Kind::Switch, "True", Some("true")),
            (Kind::Whole, "-3", Some("-3")),
            (Kind::Whole, "3.5", None),
            (Kind::Decimal, "3.50", Some("3.5")),
            (Kind::Decimal, "NaN", None),
            (Kind::Text, " &aHi, you ", Some(" &aHi, you ")),
            (Kind::Text, "", Some("")),
            (Kind::Time, "24000", Some("24000")),
            (Kind::Time, "24001", None),
            (Kind::Time, "-500", Some("-500")),
            (Kind::Time, "+-5", None),
            (Kind::Time, "+", None),
            (Kind::GameMode, "CREATIVE", Some("creative")),
            (Kind::Weather, "downfall", Some("rain")),
            (Kind::Glide, "FORCE", Some("force")),
            (Kind::Glide, "yes", None),
            (Kind::Level, "5", Some("5 XP")),
            (Kind::Level, " 5  xp ", Some("5 XP")),
            (Kind::Level, "30 %player_level%", Some("30 %player_level%")),
            (Kind::Level, "5 %", None),
            (Kind::Level, "5 %%", None),
            (Kind::Level, "5 levels", None),
            (Kind::Level, "XP", None),
            (Kind::Permission, " vip.Area ", Some("vip.Area")),
            (Kind::Permission, "vip area", None),
            (Kind::Permission, " ", None),
            (Kind::Count, "20", Some("20")),
            (Kind::Count, "-1", None),
            (Kind::Place, "1,64.5,-3", Some("1,64.5,-3,0,0")),
            (Kind::Place, "1, 64, 3, 90, 10", Some("1,64,3,90,10")),
            (Kind::Place, "1,64,3,90", None),
            (Kind::Place, "1,64,inf", None),
            (Kind::Place, "1,64,3,1e300,0", None),
            (Kind::List(Entries::Names), "a, B,,a", Some("a,B")),
            (
                Kind::List(Entries::Beings),
                "Cow,minecraft:cow,x:y",
                Some("minecraft:cow,x:y"),
            ),
            (
                Kind::List(Entries::Blocks),
                "stone, minecraft:TNT,Stone,#logs,#Mod:x,mod:Lamp",
                Some("STONE,TNT,#minecraft:logs,#mod:x,mod:lamp"),
            ),
            (Kind::List(Entries::Blocks), "a b", None),
            (
                Kind::List(Entries::Mobs),
                "all_hostile",
                Some("ALL_HOSTILE"),
            ),
            (
                Kind::List(Entries::Commands),
                "Msg,/region flag",
                Some("/msg,/region flag"),
            ),
        ] {
            assert_eq!(read(kind, text).as_deref(), expected, "{kind:?} {text}");
        }
    }

    #[test]
    fn a_list_has_a_limit() {
        let names: Vec<_> = (0..=MAX_ENTRIES).map(|n| n.to_string()).collect();
        let list = |count| Value::list(Entries::Names, names[..count].iter().map(String::as_str));
        assert!(list(MAX_ENTRIES).is_ok());
        assert_eq!(list(MAX_ENTRIES + 1), Err(Wrong::TooMany));
    }
}
