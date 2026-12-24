//! Regions as a text.

use std::fmt::{self, Display, Write as _};
use std::io;

use crate::flag::{Flags, Glide, Group, Kind, Unread, Value};
use crate::region::{People, Region, RegionId, Shape};
use crate::set::RegionSet;

/// The first line of a file SoulGuard has written.
pub(super) const FIRST: &str = "# The regions of this world, written by SoulGuard.";
/// The last line. Without it a file that begins with [`FIRST`] is not whole.
pub(super) const LAST: &str = "# This line stands at the end of a whole file.";

const ABOUT: &str = "\
# To edit them by hand, change the file and then load it with /rg load.
# If a mistake gets in, SoulGuard names its line and leaves the file as it is.";

/// Writes the regions in the format of `regions.yml`, one after the other.
pub fn write(regions: &RegionSet, out: &mut impl io::Write) -> io::Result<()> {
    writeln!(out, "{FIRST}\n{ABOUT}")?;
    if regions.is_empty() {
        writeln!(out, "regions: {{}}")?;
    } else {
        writeln!(out, "regions:")?;
    }
    let mut text = String::new();
    for (region, parent) in regions.stored() {
        text.clear();
        // Writing into a text never fails.
        let _ = write_region(&mut text, region, parent);
        out.write_all(text.as_bytes())?;
    }
    writeln!(out, "{LAST}")
}

fn write_region(out: &mut String, region: &Region, parent: Option<&RegionId>) -> fmt::Result {
    writeln!(out, "    {}:", Scalar(region.id.as_str()))?;
    match &region.shape {
        Shape::Box(area) => {
            writeln!(out, "        type: cuboid")?;
            for (name, at) in [("min", area.min()), ("max", area.max())] {
                writeln!(
                    out,
                    "        {name}: {{x: {}, y: {}, z: {}}}",
                    at.x, at.y, at.z
                )?;
            }
        }
        Shape::Prism(prism) => {
            let [min, max] = prism.heights();
            writeln!(
                out,
                "        type: poly2d\n        min-y: {min}\n        max-y: {max}\n        points:"
            )?;
            for [x, z] in prism.outline().corners() {
                writeln!(out, "        - {{x: {x}, z: {z}}}")?;
            }
        }
        Shape::Nowhere => writeln!(out, "        type: global")?,
    }
    let unread = &region.unread;
    let is_unread = |key: &str| unread.iter().any(|entry| &*entry.key == key);
    // What could not be read stands there again unless somebody has set it since.
    if region.priority != 0 || !is_unread("priority") {
        writeln!(out, "        priority: {}", region.priority)?;
    }
    if let Some(parent) = parent {
        writeln!(out, "        parent: {}", Scalar(parent.as_str()))?;
    }
    write_flags(out, &region.flags)?;
    write_people(out, "owners", &region.owners, unread)?;
    write_people(out, "members", &region.members, unread)?;
    for Unread { key, text } in unread {
        let is_set = match &**key {
            "priority" => region.priority != 0,
            "parent" => parent.is_some(),
            // Written with the people.
            key => ["owners", "members"]
                .iter()
                .any(|people| is_of(key, people)),
        };
        if !is_set {
            writeln!(out, "        {}: {text}", Scalar(key))?;
        }
    }
    Ok(())
}

/// Whether the key of something unread is a list of people or something in it, which stands
/// there as `owners.players`.
fn is_of(key: &str, people: &str) -> bool {
    key.strip_prefix(people)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

fn write_flags(out: &mut String, flags: &Flags) -> fmt::Result {
    if flags.is_empty() {
        return writeln!(out, "        flags: {{}}");
    }
    writeln!(out, "        flags:")?;
    for flag in flags.told().iter() {
        if let Some(value) = flags.get(flag) {
            // Others read this number only as a text.
            if flag.kind() == Kind::Count {
                writeln!(out, "            {flag}: '{value}'")?;
            } else {
                writeln!(out, "            {flag}: {}", Written(&value))?;
            }
        }
        if let Some(group) = flags.own_group(flag) {
            writeln!(out, "            {flag}-group: {}", group_name(group))?;
        }
    }
    for Unread { key, text } in flags.unread() {
        writeln!(out, "            {}: {text}", Scalar(key))?;
    }
    Ok(())
}

/// The group as files write it.
const fn group_name(group: Group) -> &'static str {
    match group {
        Group::All => "ALL",
        Group::Members => "MEMBERS",
        Group::Owners => "OWNERS",
        Group::Nonmembers => "NON_MEMBERS",
        Group::Nonowners => "NON_OWNERS",
    }
}

fn write_people(out: &mut String, name: &str, people: &People, unread: &[Unread]) -> fmt::Result {
    let below = |entry: &Unread, list: &str| {
        let key = entry.key.strip_prefix(name)?.strip_prefix('.')?;
        (key == list).then(|| entry.text.clone())
    };
    let is_list = |key: &str| matches!(key, "players" | "unique-ids" | "groups");
    let is_below = |entry: &&Unread| is_of(&entry.key, name) && entry.key.len() > name.len();
    if people.is_empty() && !unread.iter().any(|entry| is_below(&entry)) {
        let whole = unread.iter().find(|entry| &*entry.key == name);
        return writeln!(
            out,
            "        {name}: {}",
            whole.map_or("{}", |entry| &entry.text)
        );
    }
    writeln!(out, "        {name}:")?;
    let players = people.players().map(uuid);
    let names = people.names().iter().map(|name| Scalar(name).to_string());
    let groups = people
        .groups()
        .iter()
        .map(|group| Scalar(group).to_string());
    write_list(out, "players", names, unread, below)?;
    write_list(out, "unique-ids", players, unread, below)?;
    write_list(out, "groups", groups, unread, below)?;
    for entry in unread.iter().filter(is_below) {
        let key = &entry.key[name.len() + 1..];
        if !is_list(key) {
            writeln!(out, "            {}: {}", Scalar(key), entry.text)?;
        }
    }
    Ok(())
}

/// A list with its own entries and those that could not be read.
fn write_list(
    out: &mut String,
    name: &str,
    entries: impl Iterator<Item = String>,
    unread: &[Unread],
    below: impl Fn(&Unread, &str) -> Option<std::sync::Arc<str>>,
) -> fmt::Result {
    let mut is_empty = true;
    let mut add = |out: &mut String, entry: &str| {
        let before = if is_empty { ": [" } else { ", " };
        if is_empty {
            write!(out, "            {name}")?;
        }
        is_empty = false;
        write!(out, "{before}{entry}")
    };
    for entry in entries {
        add(out, &entry)?;
    }
    for entry in unread.iter().filter_map(|entry| below(entry, name)) {
        add(out, &entry)?;
    }
    if is_empty { Ok(()) } else { writeln!(out, "]") }
}

/// The UUID of a player as Minecraft writes it.
pub fn uuid(player: u128) -> String {
    let hex = format!("{player:032x}");
    let parts = [
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..],
    ];
    parts.join("-")
}

/// The value of a flag.
pub(super) struct Written<'a>(pub(super) &'a Value);

impl Display for Written<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            // As the add-on has it, which knows no other form.
            Value::Glide(Glide::Force) => f.write_str("FORCE"),
            Value::Text(text) => write!(f, "{}", Scalar(text)),
            Value::Level(level) => write!(f, "{}", Scalar(&level.to_string())),
            // With a point, so that it stays a decimal number for others.
            Value::Decimal(number) => write!(f, "{number:?}"),
            Value::Place(place) => {
                let [x, y, z] = place.at;
                write!(
                    f,
                    "{{world: {}, x: {x:?}, y: {y:?}, z: {z:?}, pitch: {:?}, yaw: {:?}}}",
                    Scalar(&place.world),
                    place.pitch,
                    place.yaw
                )
            }
            Value::List(list) => {
                f.write_char('[')?;
                for (index, entry) in list.iter().enumerate() {
                    let comma = if index > 0 { ", " } else { "" };
                    write!(f, "{comma}{}", Scalar(entry))?;
                }
                f.write_char(']')
            }
            // Words and numbers that need no quotes.
            other => write!(f, "{other}"),
        }
    }
}

/// A text, in quotes wherever it could be taken for something else.
pub(super) struct Scalar<'a>(pub(super) &'a str);

impl Scalar<'_> {
    fn is_plain(&self) -> bool {
        const OTHERS: [&str; 9] = ["true", "false", "yes", "no", "on", "off", "null", "y", "n"];
        self.0
            .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && self
                .0
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-./+".contains(c))
            && !OTHERS
                .iter()
                .any(|other| self.0.eq_ignore_ascii_case(other))
    }
}

/// Whether a file must not hold the character itself.
const fn needs_escape(c: char) -> bool {
    matches!(c, '\0'..='\x1f' | '\x7f'..='\u{9f}' | '\u{2028}' | '\u{2029}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}')
}

impl Display for Scalar<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_plain() {
            return f.write_str(self.0);
        }
        if !self.0.contains(needs_escape) {
            return write!(f, "'{}'", self.0.replace('\'', "''"));
        }
        f.write_char('"')?;
        for c in self.0.chars() {
            match c {
                '"' | '\\' => write!(f, "\\{c}")?,
                '\n' => f.write_str("\\n")?,
                c if needs_escape(c) => write!(f, "\\u{:04x}", u32::from(c))?,
                c => f.write_char(c)?,
            }
        }
        f.write_char('"')
    }
}
