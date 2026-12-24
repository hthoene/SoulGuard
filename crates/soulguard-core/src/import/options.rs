//! An old `config.yml`. Its keys are the same as ours in nearly all cases, so each setting finds
//! its value by itself, also one that comes with a later version.

use std::collections::BTreeMap;

use soulkit::config::{Rule as _, Section as _, Text as Quoted};
use soulkit::files::Problem;
use soulkit::message::Message;

use crate::settings::{ONLY_SERVER, Settings};
use crate::store::yaml::{Damage, Piece, Placed, Yaml};

/// Settings with another name here.
const RENAMED: &[(&str, &str)] = &[(
    "regions.use-paper-entity-origin",
    "regions.use-entity-origin",
)];

/// Settings that do not exist here: the name, the value nobody has to know about, and the reason.
const OTHERS: &[(&str, &str, &str)] = &[
    ("summary-on-start", "true", "import.why.statistics"),
    ("custom-metrics-charts", "true", "import.why.statistics"),
    (
        "disable-permission-cache",
        "false",
        "import.why.permissions",
    ),
    (
        "protection.remove-infinite-stacks",
        "false",
        "import.why.infinite-stacks",
    ),
    (
        "event-handling.block-entity-spawns-with-untraceable-cause",
        "false",
        "import.why.causes",
    ),
    (
        "event-handling.emit-block-use-at-feet",
        "[]",
        "import.why.pretended-players",
    ),
    (
        "regions.fake-player-build-override",
        "true",
        "import.why.pretended-players",
    ),
    (
        "regions.use-creature-spawn-event",
        "true",
        "import.why.inner",
    ),
    (
        "regions.use-pre-creature-spawn-event",
        "false",
        "import.why.inner",
    ),
    (
        "security.host-keys-allow-forge-clients",
        "false",
        "import.why.addresses",
    ),
    (
        "blacklist.logging.database.enable",
        "false",
        "import.why.database",
    ),
    (
        "blacklist.logging.file.open-files",
        "10",
        "import.why.inner",
    ),
    (
        "physics.vine-like-rope-ladders",
        "false",
        "import.why.later",
    ),
    ("physics.allow-portal-anywhere", "false", "import.why.later"),
    ("simulation.sponge.enable", "false", "import.why.removed"),
    ("chest-protection.enable", "false", "import.why.removed"),
];

/// Settings whose default is another one there. It stands for ours.
const DEFAULTS: &[(&str, &str)] = &[(
    "blacklist.logging.file.path",
    "worldguard/logs/%Y-%m-%d.log",
)];

/// Settings that say nothing without one of [`OTHERS`].
const DEPENDENT: &[&str] = &[
    "blacklist.logging.database",
    "chest-protection",
    "regions.sql",
    "simulation.sponge",
];

/// The entries of a `config.yml`.
#[derive(Debug, Default)]
pub(super) struct Options {
    file: String,
    entries: Vec<Entry>,
}

#[derive(Debug)]
struct Entry {
    key: String,
    line: usize,
    value: Value,
}

#[derive(Debug)]
enum Value {
    Nothing,
    Text { content: String, is_plain: bool },
    List(Vec<Value>),
    Map(Vec<Entry>),
}

/// Whose file it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Of {
    Server,
    World,
}

/// Every setting with its value as it stands in our file.
pub(super) fn values(settings: &Settings) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    for part in settings.parts("") {
        for entry in part.entries {
            let key = if part.path.is_empty() {
                entry.name
            } else {
                format!("{}.{}", part.path, entry.name)
            };
            values.insert(key, entry.value);
        }
    }
    values
}

/// The settings with another value, written as in our file; `None` if it is wrong.
pub(super) fn with(settings: &Settings, key: &str, value: &str) -> Option<Settings> {
    let (settings, problems) = Settings::read_over(settings, "", &format!("{key} = {value}"));
    problems.is_empty().then_some(settings)
}

impl Options {
    /// Reads the text of a file; `file` stands before each problem.
    pub(super) fn read(file: &str, text: &str) -> Result<Self, Box<Problem>> {
        let mut yaml = Yaml::new(text);
        let mut read = || match yaml.begin()? {
            Some((Piece::Map, _)) => {
                let entries = map(&mut yaml)?;
                yaml.finish()?;
                Ok(entries)
            }
            Some((Piece::Text(text), _)) if text.is_nothing() => Ok(Vec::new()),
            Some((_, line)) => Err(Damage::new(line, "store.not-key")),
            None => Ok(Vec::new()),
        };
        let entries = read().map_err(|damage: Damage| {
            let line = (damage.line > 0).then_some(damage.line);
            Box::new(Problem {
                line,
                ..Problem::of(file, damage.what)
            })
        })?;
        Ok(Self {
            file: file.to_owned(),
            entries,
        })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// All single values: the key, the line, and what stands there, with `true` and `false` for the
    /// words that mean them.
    pub(super) fn values(&self) -> Vec<(String, usize, String)> {
        let mut values = Vec::new();
        // From behind, so that the first entry is the next one.
        let entries = self.entries.iter().rev();
        let mut open: Vec<_> = entries.map(|entry| (entry.key.clone(), entry)).collect();
        while let Some((key, entry)) = open.pop() {
            if let Value::Map(below) = &entry.value {
                let below = below.iter().rev();
                open.extend(below.map(|entry| (format!("{key}.{}", entry.key), entry)));
            } else {
                let text = shown(&entry.value);
                let text = switch(&text).map_or(text, str::to_owned);
                values.push((key, entry.line, text));
            }
        }
        values
    }

    /// The place of the switch for regions in a database, if it is on.
    pub(super) fn database(&self) -> Option<Problem> {
        const KEY: [&str; 3] = ["regions", "sql", "use"];
        let mut entries = &self.entries;
        for (depth, name) in (1..).zip(KEY) {
            let entry = entries.iter().find(|entry| entry.key == name)?;
            match &entry.value {
                Value::Map(below) => entries = below,
                Value::Text { content, .. } if depth == KEY.len() => {
                    let is_on = switch(content) == Some("true");
                    let what = Message::new("import.why.sql");
                    return is_on.then(|| self.problem(&KEY.join("."), entry.line, what));
                }
                _ => return None,
            }
        }
        None
    }

    /// Our settings as this file has them, on top of `base`. What cannot be taken over goes to
    /// `lost`.
    pub(super) fn over(&self, base: &Settings, of: Of, lost: &mut Vec<Problem>) -> Settings {
        let mut settings = base.clone();
        let known = values(&Settings::default());
        // From behind, so that the first entry is the next one.
        let mut open: Vec<_> = self
            .entries
            .iter()
            .rev()
            .map(|entry| (entry.key.clone(), entry))
            .collect();
        while let Some((key, entry)) = open.pop() {
            let renamed = RENAMED.iter().find(|(old, _)| *old == key);
            let ours = renamed
                .filter(|_| !known.contains_key(&key))
                .map_or(&*key, |(_, new)| new);
            if DEFAULTS.contains(&(ours, &shown(&entry.value))) {
                continue;
            }
            if let Some(default) = known.get(ours) {
                let mut problem = |what| lost.push(self.problem(&key, entry.line, what));
                let next = taken(&settings, ours, default, &entry.value, &mut problem);
                let Some(next) = next else { continue };
                if of == Of::World && ONLY_SERVER.contains(&ours) {
                    if next != settings {
                        problem(Message::new("common.config.only-main"));
                    }
                } else {
                    settings = next;
                }
            } else if let Value::Map(below) = &entry.value {
                let below = below.iter().rev();
                open.extend(below.map(|entry| (format!("{key}.{}", entry.key), entry)));
            } else if let Some(why) = missing(&key, &entry.value) {
                lost.push(self.problem(&key, entry.line, Message::new(why)));
            }
        }
        settings
    }

    pub(super) fn problem(&self, key: &str, line: usize, what: Message) -> Problem {
        Problem {
            file: self.file.clone(),
            line: Some(line),
            key: key.to_owned(),
            what,
        }
    }
}

/// The entries of a map, behind its beginning.
fn map(yaml: &mut Yaml<'_>) -> Result<Vec<Entry>, Damage> {
    let mut entries = Vec::new();
    while let Some((key, line)) = yaml.key()? {
        let first = yaml.next()?;
        entries.push(Entry {
            key: key.content.into_owned(),
            line,
            value: value(yaml, first)?,
        });
    }
    Ok(entries)
}

/// The value that begins with this piece. How deep it can be is limited by the reader.
fn value<'a>(yaml: &mut Yaml<'a>, first: Placed<'a>) -> Result<Value, Damage> {
    Ok(match first.0 {
        Piece::Text(text) if text.is_nothing() => Value::Nothing,
        Piece::Text(text) => Value::Text {
            is_plain: text.is_plain(),
            content: text.content.into_owned(),
        },
        Piece::Map => Value::Map(map(yaml)?),
        Piece::List | Piece::End => {
            let mut list = Vec::new();
            loop {
                let next = yaml.next()?;
                if matches!(next.0, Piece::End) {
                    break Value::List(list);
                }
                list.push(value(yaml, next)?);
            }
        }
    })
}

/// The settings with a value of the old file. What of it is wrong is told to `problem`; `None` if
/// nothing of it can be used.
fn taken(
    settings: &Settings,
    key: &str,
    default: &str,
    value: &Value,
    problem: &mut impl FnMut(Message),
) -> Option<Settings> {
    let wrong = |value: &str| Message::new("import.why.wrong").arg(value);
    // Single entries of a list or table can be wrong; the others still count.
    let mut entries = |entries: Vec<(String, &Value)>, [open, close]: [char; 2]| {
        let mut right = Vec::new();
        for (name, value) in entries {
            let written = written(value)
                .into_iter()
                .map(|value| name.clone() + &value);
            let fits = |entry: &String| with(settings, key, &format!("{open}{entry}{close}"));
            match { written }.find(|entry| fits(entry).is_some()) {
                Some(entry) => right.push(entry),
                None => problem(wrong(&(name + &shown(value)))),
            }
        }
        let all = with(settings, key, &format!("{open}{}{close}", right.join(", ")));
        if all.is_none() {
            problem(Message::new("import.why.too-many"));
        }
        all
    };
    match value {
        Value::Nothing => None,
        Value::List(list) if default.starts_with('[') => {
            let list = list.iter().map(|value| (String::new(), value));
            entries(list.collect(), ['[', ']'])
        }
        Value::Map(map) if default.starts_with('{') => {
            let map = map.iter();
            let map = map.map(|entry| (format!("{} = ", quoted(&entry.key)), &entry.value));
            entries(map.collect(), ['{', '}'])
        }
        value => {
            let mut written = written(value).into_iter();
            let next = written.find_map(|value| with(settings, key, &value));
            if next.is_none() {
                problem(wrong(&shown(value)));
            }
            next
        }
    }
}

/// What a value can be in our file, the likeliest first.
fn written(value: &Value) -> Vec<String> {
    let Value::Text { content, is_plain } = value else {
        return Vec::new();
    };
    let mut all = Vec::new();
    if *is_plain {
        all.extend(switch(content).map(str::to_owned));
        all.extend(content.parse::<i64>().ok().map(|number| number.to_string()));
        all.extend(
            content
                .parse::<f64>()
                .ok()
                .map(|number| format!("{number:?}")),
        );
    }
    // Names of blocks and items may stand there in capitals.
    all.extend([quoted(content), quoted(&content.to_lowercase())]);
    all
}

/// The words that mean yes and no in YAML files.
fn switch(text: &str) -> Option<&'static str> {
    match &*text.to_ascii_lowercase() {
        "true" | "yes" | "on" => Some("true"),
        "false" | "no" | "off" => Some("false"),
        _ => None,
    }
}

fn quoted(text: &str) -> String {
    Quoted.write(&text.to_owned())
}

/// A value for a message.
fn shown(value: &Value) -> String {
    match value {
        Value::Text { content, .. } => content.clone(),
        Value::Nothing => String::new(),
        Value::List(list) if list.is_empty() => "[]".to_owned(),
        Value::List(_) => "[…]".to_owned(),
        Value::Map(_) => "{…}".to_owned(),
    }
}

/// Why a setting is missing here, if somebody has to know.
fn missing(key: &str, value: &Value) -> Option<&'static str> {
    let text = shown(value);
    let value = switch(&text).unwrap_or(&text);
    if let Some((_, usual, why)) = OTHERS.iter().find(|(other, ..)| *other == key) {
        return (value != *usual).then_some(why);
    }
    let is_below = |table: &&str| {
        let rest = key.strip_prefix(*table);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    };
    // What is off or empty changes nothing.
    let is_off = matches!(value, "" | "false" | "[]" | "{}");
    (!is_off && !DEPENDENT.iter().any(is_below)).then_some("import.why.unknown")
}
