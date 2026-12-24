//! What the entries of lists are, and how each kind of them is read and written.

use std::fmt;
use std::sync::Arc;

use crate::types;

/// What the entries of a list are, which decides how they are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Entries {
    /// Names, as they were given.
    Names,
    /// Types of beings: lower case, with their namespace.
    Beings,
    /// Types of beings and words for many of them: capitals, without the game's own namespace.
    Mobs,
    /// Types of blocks, written the same way, and tags of them: lower case, with `#` and their
    /// namespace.
    Blocks,
    /// Types of items, written like those of blocks.
    Items,
    /// The words of `disable-completely`: capitals.
    Disabled,
    /// The words of `disable-throw`: capitals.
    Thrown,
    /// The words of `permit-workbenches`: capitals.
    Benches,
    /// Commands to compare with: lower case, with a slash.
    Commands,
    /// Commands to run, as they were given, with a slash.
    Lines,
    /// Commands to run again and again: the seconds, a space, and the command without a slash.
    Repeats {
        /// The most seconds.
        most: u32,
    },
    /// Sounds, each a [`Sound`].
    Sounds,
    /// Status effects with their strength, each an [`Effect`].
    Effects,
    /// Names of status effects, with their namespace.
    EffectNames,
}

/// An entry that is none of its kind.
#[derive(Debug)]
pub(super) struct NoEntry;

impl Entries {
    /// The entries of a list in one line, which commas separate. In commands a comma between
    /// brackets separates nothing, nor does one in an entry that stands in double quotes.
    pub(super) fn split(self, text: &str) -> Result<Vec<&str>, NoEntry> {
        match self {
            Self::Lines | Self::Repeats { .. } => Cut { is_open: false }.lines(text),
            _ => Ok(text.split(',').collect()),
        }
    }

    /// The entry as it is kept; `None` for an empty one.
    pub(super) fn tidy(self, entry: &str) -> Result<Option<Arc<str>>, NoEntry> {
        let entry = entry.trim();
        if entry.is_empty() {
            return Ok(None);
        }
        let without_slash = |entry: &str| entry.strip_prefix('/').unwrap_or(entry).to_owned();
        Ok(Some(match self {
            Self::Names => entry.into(),
            Self::Beings if entry.contains(':') => entry.to_lowercase().into(),
            Self::Beings => format!("minecraft:{}", entry.to_lowercase()).into(),
            Self::Mobs | Self::Blocks | Self::Items => type_name(entry).ok_or(NoEntry)?.into(),
            Self::Disabled => word(entry, types::can_be_disabled)?,
            Self::Thrown => word(entry, |word| types::THROWN.contains(&word))?,
            Self::Benches => word(entry, |word| types::BENCH_WORDS.contains(&word))?,
            Self::Commands => format!("/{}", without_slash(&entry.to_lowercase())).into(),
            Self::Lines => format!("/{}", without_slash(entry)).into(),
            Self::Repeats { most } => {
                let (seconds, line) = repeat(entry).ok_or(NoEntry)?;
                if !(1..=most).contains(&seconds) {
                    return Err(NoEntry);
                }
                format!("{seconds} {line}").into()
            }
            Self::Sounds => Sound::parse(entry).ok_or(NoEntry)?.to_string().into(),
            Self::Effects => Effect::parse(entry).ok_or(NoEntry)?.to_string().into(),
            Self::EffectNames => format!("minecraft:{}", effect_name(entry).ok_or(NoEntry)?).into(),
        }))
    }
}

/// One of the words a flag takes.
fn word(entry: &str, is_known: impl Fn(&str) -> bool) -> Result<Arc<str>, NoEntry> {
    let word = type_name(entry).filter(|word| is_known(word));
    word.map(Arc::from).ok_or(NoEntry)
}

/// A type as the add-on for extra flags writes it, `STONE`, or a tag or a type of a mod with its
/// namespace; `None` for what can be neither.
fn type_name(entry: &str) -> Option<String> {
    let name = entry.to_lowercase();
    let (sign, name) = match name.strip_prefix('#') {
        Some(tag) => ("#", tag),
        None => ("", &*name),
    };
    let is_part = |c: char| c.is_alphanumeric() || "_-./:".contains(c);
    if name.is_empty() || !name.chars().all(is_part) {
        return None;
    }
    let own = name.strip_prefix("minecraft:").unwrap_or(name);
    Some(match (sign, own.contains(':')) {
        ("", false) => own.to_uppercase(),
        (_, false) => format!("{sign}minecraft:{own}"),
        (_, true) => format!("{sign}{own}"),
    })
}

/// The seconds and the command, without a slash, of an entry of [`Entries::Repeats`].
pub fn repeat(entry: &str) -> Option<(u32, &str)> {
    let (seconds, line) = entry.split_once(char::is_whitespace)?;
    let line = line.trim_start();
    let line = line.strip_prefix('/').unwrap_or(line);
    (!line.is_empty()).then_some((seconds.parse().ok()?, line))
}

/// Cuts a line into commands.
struct Cut {
    /// A bracket was found that nobody closes. From then on they are characters like others, or
    /// each of them would be looked for to the end.
    is_open: bool,
}

impl Cut {
    fn lines(mut self, text: &str) -> Result<Vec<&str>, NoEntry> {
        let (mut lines, mut rest) = (Vec::new(), text);
        loop {
            rest = rest.trim_start();
            if let Some(quoted) = rest.strip_prefix('"') {
                let end = self.find(quoted, '"').ok_or(NoEntry)?;
                lines.push(&quoted[..end]);
                rest = quoted[end + 1..].trim_start();
            } else {
                let end = self.find(rest, ',').unwrap_or(rest.len());
                lines.push(&rest[..end]);
                rest = &rest[end..];
            }
            rest = match rest.strip_prefix(',') {
                Some(rest) => rest,
                None if rest.is_empty() => return Ok(lines),
                None => return Err(NoEntry),
            };
        }
    }

    /// The first place of an ASCII character that is not between brackets.
    fn find(&mut self, text: &str, end: char) -> Option<usize> {
        let mut at = 0;
        while let Some(c) = text[at..].chars().next() {
            if c == end {
                return Some(at);
            }
            let mut length = c.len_utf8();
            if matches!(c, '{' | '[') && !self.is_open {
                match bracketed(&text[at..]) {
                    Some(all) => length = all,
                    None => self.is_open = true,
                }
            }
            at += length;
        }
        None
    }
}

/// The length of what stands between the bracket at the beginning and its other one, both
/// included. Brackets in a text between double quotes do not count.
fn bracketed(text: &str) -> Option<usize> {
    let (mut depth, mut is_text, mut is_escaped) = (0_usize, false, false);
    for (at, c) in text.char_indices() {
        if is_text {
            is_text = is_escaped || c != '"';
            is_escaped = !is_escaped && c == '\\';
            continue;
        }
        match c {
            '"' => is_text = true,
            '{' | '[' => depth += 1,
            '}' | ']' if depth == 1 => return Some(at + 1),
            '}' | ']' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The sources of sounds as files write them, in the order of the game's numbers. The game's own
/// names are the same in lower case, some of them without the s.
const SOURCES: [&str; 11] = [
    "MASTER", "MUSIC", "RECORDS", "WEATHER", "BLOCKS", "HOSTILE", "NEUTRAL", "PLAYERS", "AMBIENT",
    "VOICE", "UI",
];

/// A sound for a player: `<sound> <ticks> [source] [volume] [pitch]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    /// Its name.
    pub name: Arc<str>,
    /// Ticks until it is played again, at least one; `None`: only once.
    pub every: Option<u32>,
    /// The game's number of its source.
    pub source: u32,
    /// The volume. By default the greatest one, so that it does not fade while the player walks.
    pub volume: f32,
    /// The pitch.
    pub pitch: f32,
}

impl Sound {
    /// Reads an entry of [`Entries::Sounds`].
    pub fn parse(entry: &str) -> Option<Self> {
        let mut words = entry.split_whitespace();
        let name = words.next().filter(|name| is_sound(name))?;
        let ticks: i32 = words.next()?.parse().ok()?;
        let source = words.next().map_or(Some(0), source)?;
        let mut number = |usual: f32| {
            let number = words.next().map_or(Ok(usual), str::parse::<f32>).ok()?;
            (number.is_finite() && number >= 0.0).then_some(number)
        };
        let sound = Self {
            name: name.into(),
            every: match ticks {
                -1 => None,
                _ => Some(u32::try_from(ticks).ok()?.max(1)),
            },
            source,
            volume: number(f32::MAX)?,
            pitch: number(1.0)?,
        };
        words.next().is_none().then_some(sound)
    }
}

/// Whether it can be the name of a sound. Resource packs have their own, so nobody knows them all.
fn is_sound(name: &str) -> bool {
    let (space, path) = name.split_once(':').unwrap_or(("minecraft", name));
    let is_word = |word: &str, others: &[u8]| {
        !word.is_empty()
            && word.bytes().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || b"_-.".contains(&c) || {
                    others.contains(&c)
                }
            })
    };
    is_word(space, b"") && is_word(path, b"/")
}

fn source(name: &str) -> Option<u32> {
    let is_it = |known: &str| {
        known.eq_ignore_ascii_case(name)
            || known
                .strip_suffix('S')
                .is_some_and(|one| one.eq_ignore_ascii_case(name))
    };
    let at = SOURCES.iter().position(|known| is_it(known))?;
    u32::try_from(at).ok()
}

impl fmt::Display for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let source = SOURCES.get(self.source as usize).unwrap_or(&SOURCES[0]);
        write!(f, "{} ", self.name)?;
        match self.every {
            Some(ticks) => write!(f, "{ticks}")?,
            None => f.write_str("-1")?,
        }
        write!(f, " {source}")?;
        for number in [self.volume, self.pitch] {
            if number < 1e7 {
                write!(f, " {number:?}")?;
            } else {
                write!(f, " {number:E}")?;
            }
        }
        Ok(())
    }
}

/// The status effects of the game.
const EFFECTS: [&str; 41] = [
    "absorption",
    "bad_omen",
    "blindness",
    "breath_of_the_nautilus",
    "conduit_power",
    "darkness",
    "dolphins_grace",
    "fire_resistance",
    "freezing",
    "glowing",
    "haste",
    "health_boost",
    "hero_of_the_village",
    "hunger",
    "infested",
    "instant_damage",
    "instant_health",
    "invisibility",
    "jump_boost",
    "levitation",
    "luck",
    "mining_fatigue",
    "nausea",
    "night_vision",
    "oozing",
    "poison",
    "raid_omen",
    "regeneration",
    "resistance",
    "saturation",
    "slow_falling",
    "slowness",
    "speed",
    "strength",
    "trial_omen",
    "unluck",
    "water_breathing",
    "weakness",
    "weaving",
    "wind_charged",
    "wither",
];

/// The names servers used before the game had its own.
const OLD_EFFECTS: [(&str, &str); 9] = [
    ("confusion", "nausea"),
    ("damage_resistance", "resistance"),
    ("fast_digging", "haste"),
    ("harm", "instant_damage"),
    ("heal", "instant_health"),
    ("increase_damage", "strength"),
    ("jump", "jump_boost"),
    ("slow", "slowness"),
    ("slow_digging", "mining_fatigue"),
];

/// The name of a status effect without its namespace, in any case and with spaces for underscores.
fn effect_name(text: &str) -> Option<&'static str> {
    let name = text.trim().to_lowercase();
    let name = name.strip_prefix("minecraft:").unwrap_or(&name);
    let name = name.split_whitespace().collect::<Vec<_>>().join("_");
    let old = OLD_EFFECTS.iter().find(|(old, _)| *old == name);
    let name = old.map_or(&*name, |(_, new)| *new);
    EFFECTS.into_iter().find(|known| *known == name)
}

/// A status effect for a player: `<effect> [strength] [particles]`, also with colons between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    /// Its name without the namespace.
    pub name: &'static str,
    /// Its strength; 0 is level I.
    pub level: u8,
    /// Whether its particles show.
    pub has_particles: bool,
}

impl Effect {
    /// Reads an entry of [`Entries::Effects`].
    pub fn parse(entry: &str) -> Option<Self> {
        let entry = entry.trim().to_lowercase();
        let entry = entry.strip_prefix("minecraft:").unwrap_or(&entry);
        let mut words: Vec<_> = entry
            .split(|c: char| c == ':' || c.is_whitespace())
            .filter(|word| !word.is_empty())
            .collect();
        let has_particles = words.pop_if(|word| matches!(*word, "true" | "false"));
        let is_number = |word: &mut &str| word.starts_with(|c: char| c.is_ascii_digit());
        let level = match words.pop_if(is_number) {
            Some(level) => level.parse().ok()?,
            // The particles come behind the strength.
            None if has_particles.is_some() => return None,
            None => 0,
        };
        Some(Self {
            name: effect_name(&words.join(" "))?,
            level,
            has_particles: has_particles == Some("true"),
        })
    }
}

impl fmt::Display for Effect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "minecraft:{} {} {}",
            self.name, self.level, self.has_particles
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Kind, Value};
    use super::*;

    /// The entries one after the other, and that they are read again as they are shown.
    fn read(entries: Entries, text: &str) -> Option<Vec<String>> {
        let kind = Kind::List(entries);
        let value = Value::parse(kind, text, "").ok()?;
        let shown = value.to_string();
        assert_eq!(
            Value::parse(kind, &shown, "").as_ref(),
            Ok(&value),
            "{shown}"
        );
        let Value::List(list) = value else {
            return None;
        };
        Some(list.iter().map(ToString::to_string).collect())
    }

    #[test]
    fn commands_are_cut_at_commas_outside_of_quotes_and_brackets() {
        let json = r#"tellraw @a[tag=a,x=1] {"text":"a \"b], c","color":"red"}"#;
        let slashed = format!("/{json}");
        let quoted = format!("\"{json}\", say b");
        let bare = format!("{json},say b");
        for (text, expected) in [
            (
                "Say Hi, /give %player% dirt,",
                &["/Say Hi", "/give %player% dirt"][..],
            ),
            (r#""say a, b" , say c"#, &["/say a, b", "/say c"]),
            (&quoted, &[&slashed, "/say b"]),
            (&bare, &[&slashed, "/say b"]),
            // Nobody closes this one.
            ("say :[, say {b", &["/say :[", "/say {b"]),
            (r#"say "a""#, &[r#"/say "a""#]),
        ] {
            let read = read(Entries::Lines, text).unwrap();
            assert_eq!(read, expected, "{text}");
        }
        for wrong in [r#""say a"#, r#""say a" b"#, r#"say b, "a" b, c"#] {
            assert_eq!(read(Entries::Lines, wrong), None, "{wrong}");
        }
        let long = "[,".repeat(20_000);
        assert!(
            Entries::Lines
                .split(&long)
                .is_ok_and(|all| all.len() == 20_001)
        );
    }

    #[test]
    fn repeated_commands_need_their_seconds() {
        let most = Entries::Repeats { most: 60 };
        let both = read(most, "5 /say a, 60  say b").unwrap();
        assert_eq!(both, ["5 say a", "60 say b"]);
        for wrong in ["say a", "0 say a", "61 say a", "5", "5 /", "-1 say a"] {
            assert_eq!(read(most, wrong), None, "{wrong}");
        }
    }

    #[test]
    fn status_effects_are_read_in_all_their_forms() {
        for (text, expected) in [
            ("speed", Some("minecraft:speed 0 false")),
            (
                "minecraft:Strength 1 TRUE",
                Some("minecraft:strength 1 true"),
            ),
            ("strength:1:false", Some("minecraft:strength 1 false")),
            ("minecraft:jump:3", Some("minecraft:jump_boost 3 false")),
            ("fast digging 255", Some("minecraft:haste 255 false")),
            ("speed 256", None),
            ("speed -1", None),
            ("speed true", None),
            ("speed 1 yes", None),
            ("speeed", None),
            ("mod:speed", None),
            ("1 true", None),
        ] {
            let read = read(Entries::Effects, text);
            assert_eq!(read.as_ref().map(|list| &*list[0]), expected, "{text}");
        }
        let names = read(Entries::EffectNames, "SLOW, minecraft:poison,night vision").unwrap();
        let expected = ["slowness", "poison", "night_vision"];
        assert_eq!(names, expected.map(|name| format!("minecraft:{name}")));
        assert_eq!(read(Entries::EffectNames, "speed 1"), None);
    }

    #[test]
    fn sounds_are_read_and_written_in_full() {
        for (text, expected) in [
            ("music.game 0", Some("music.game 1 MASTER 3.4028235E38 1.0")),
            ("a:b/c -1 record 0.5 2", Some("a:b/c -1 RECORDS 0.5 2.0")),
            ("x 20 Blocks 1", Some("x 20 BLOCKS 1.0 1.0")),
            ("BLOCK_NOTE_BLOCK_PLING 20", None),
            ("x", None),
            ("x -2", None),
            ("x 20 nobody", None),
            ("x 20 ui inf", None),
            ("x 20 ui 1 1 1", None),
        ] {
            let read = read(Entries::Sounds, text);
            let read = read.as_ref().map(|list| &*list[0]);
            assert_eq!(read, expected, "{text}");
        }
    }
}
