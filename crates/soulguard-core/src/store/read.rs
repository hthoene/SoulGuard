//! Regions from a text.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::polygon::Polygon;
use soulkit::pos::{BlockBox, BlockPos};

use super::write::{FIRST, LAST, Scalar, Written};
use super::yaml::{Damage, Node, Piece, Placed, Text, Yaml, in_one_line};
use crate::flag::{Flag, FlagSet, Flags, Group, Kind, List, Place, State, Unread, Value, Wrong};
use crate::region::{People, Person, Prism, Region, RegionId, Shape};
use crate::set::{Refused, RegionNo, RegionSet};

/// Problems of one file that are named one by one.
const MAX_PROBLEMS: usize = 50;

/// What a file holds.
#[derive(Debug)]
pub struct Loaded {
    /// Its regions.
    pub regions: RegionSet,
    /// What does not count, although it stays in the file.
    pub problems: Vec<Problem>,
}

/// Reads the text of a `regions.yml`; `file` stands before each problem. If the regions cannot be
/// used, all of them are missing, and the problems say why.
pub fn read(file: &str, text: &str) -> Result<Loaded, Vec<Problem>> {
    let mut reader = Reader::new(file, text);
    let regions = match reader.file(text) {
        Ok(regions) => regions,
        Err(damage) => {
            reader.fatal.add(damage.line, "", damage.what);
            Vec::new()
        }
    };
    // Where to find a region again when its parent turns out to be wrong.
    let known: Vec<_> = regions
        .iter()
        .map(|one| (one.region.id.clone(), one.parent.clone(), one.line))
        .collect();
    let (mut set, refused) =
        RegionSet::build(regions.into_iter().map(|one| (one.region, one.parent)));
    let known: HashMap<_, _> = if refused.is_empty() {
        HashMap::new()
    } else {
        // Of two with the same name the later one is found, which was refused.
        let known = known.iter();
        known
            .map(|(id, parent, line)| (id, (parent, line)))
            .collect()
    };
    for (id, refused) in refused {
        let Some((parent, line)) = known.get(&id) else {
            continue;
        };
        let what = match refused {
            Refused::Exists => Message::new("store.twice"),
            Refused::TooMany => Message::new("store.too-many").arg(crate::set::MAX_REGIONS),
            Refused::Circle => Message::new("store.circle"),
            Refused::Global => Message::new("store.global-parent"),
            _ => Message::new("store.no-parent"),
        };
        if matches!(refused, Refused::Exists | Refused::TooMany) {
            reader.fatal.add(**line, id.as_str(), what);
            continue;
        }
        let parent = parent.as_ref().map_or("", RegionId::as_str);
        reader
            .problems
            .add(**line, id.as_str(), what.arg(parent.to_owned()));
        if let Some(number) = set.find(&id) {
            let unread = Unread {
                key: "parent".into(),
                text: Scalar(parent).to_string().into(),
            };
            // Only names and places are ever refused.
            let _ = set.change(number, |region| region.unread.push(unread));
        }
    }
    if !reader.fatal.list.is_empty() {
        return Err(reader.fatal.finish());
    }
    Ok(Loaded {
        regions: set,
        problems: reader.finish(),
    })
}

/// Reads the values of these flags that nobody knew when the regions were read, in one new state.
/// `None` if there are none. What cannot be used even now stays as it is, and the problems name
/// it. Looks at every region.
pub fn read_again(file: &str, regions: &RegionSet, new: &FlagSet) -> Option<Loaded> {
    let new: Vec<_> = new.iter().collect();
    let is_meant = |entry: &&Unread| {
        let key = &*entry.key;
        new.iter()
            .any(|flag| flag.is_key(key) || flag.is_group_key(key))
    };
    // Many regions can share their flags, and go on sharing them.
    let mut shared: Vec<(&Flags, &RegionId, Vec<RegionNo>)> = Vec::new();
    let mut known = HashMap::new();
    let mut text = String::new();
    for (number, region) in regions.iter() {
        let mut meant = region.flags.unread().iter().filter(is_meant).peekable();
        if meant.peek().is_none() {
            continue;
        }
        let place = *known.entry(region.flags.address()).or_insert_with(|| {
            for (index, Unread { key, text: value }) in meant.enumerate() {
                let before = if index == 0 { "- " } else { "  " };
                // Writing into a text never fails.
                let _ = writeln!(text, "{before}{}: {value}", Scalar(key));
            }
            shared.push((&region.flags, &region.id, Vec::new()));
            shared.len() - 1
        });
        shared[place].2.push(number);
    }
    if shared.is_empty() {
        return None;
    }

    let mut reader = Reader::new(file, &text);
    let mut next = regions.clone();
    // The texts were read before, so nothing about their form can be wrong.
    let _ = reader.yaml.begin();
    for (old, id, numbers) in shared {
        let Ok((Piece::Map, _)) = reader.yaml.next() else {
            break;
        };
        let Ok(read) = reader.flags(id) else { break };
        if read.told().is_empty() {
            continue;
        }
        let mut flags = old.clone();
        for &flag in &new {
            // The value and the group fit, as they have just been read.
            let _ = read.get(flag).is_none_or(|value| flags.set(flag, value));
            let group = read.own_group(flag);
            let _ = group.is_none() || flags.set_group(flag, group);
        }
        let others = old.unread().iter().filter(|entry| !is_meant(entry));
        flags.set_unread(others.chain(read.unread()).cloned().collect());
        for number in numbers {
            // Only names and places are ever refused.
            let _ = next.change(number, |region| region.flags = flags.clone());
        }
    }
    let mut problems = reader.finish();
    for problem in &mut problems {
        // Lines of the text above, which nobody knows.
        problem.line = None;
    }
    Some(Loaded {
        regions: next,
        problems,
    })
}

struct Reader<'a> {
    yaml: Yaml<'a>,
    /// What does not count.
    problems: Problems,
    /// What makes the file unusable.
    fatal: Problems,
    /// Flags nobody knows, with the first line and how often they are there.
    unknown: HashMap<String, (usize, usize)>,
    flags: HashMap<&'static str, Flag>,
}

struct Problems {
    file: Arc<str>,
    list: Vec<Problem>,
    more: usize,
}

struct Read {
    region: Region,
    parent: Option<RegionId>,
    line: usize,
}

/// What a file says about the place of a region.
#[derive(Default)]
struct Draft {
    kind: Option<String>,
    corners: [[Option<i32>; 3]; 2],
    heights: [Option<i32>; 2],
    points: Vec<[i32; 2]>,
}

impl Problems {
    fn new(file: &str) -> Self {
        Self {
            file: file.into(),
            list: Vec::new(),
            more: 0,
        }
    }

    fn add(&mut self, line: usize, key: &str, what: Message) {
        if self.list.len() == MAX_PROBLEMS {
            self.more += 1;
            return;
        }
        self.list.push(Problem {
            file: (*self.file).to_owned(),
            line: (line > 0).then_some(line),
            key: key.to_owned(),
            what,
        });
    }

    fn finish(mut self) -> Vec<Problem> {
        self.list
            .sort_by(|a, b| (a.line, &a.key).cmp(&(b.line, &b.key)));
        if self.more > 0 {
            let more = Message::new("store.more").arg(self.more);
            self.list.push(Problem::of(&*self.file, more));
        }
        self.list
    }
}

impl<'a> Reader<'a> {
    fn new(file: &str, text: &'a str) -> Self {
        Self {
            yaml: Yaml::new(text),
            problems: Problems::new(file),
            fatal: Problems::new(file),
            unknown: HashMap::new(),
            flags: Flag::all().map(|flag| (flag.name(), flag)).collect(),
        }
    }

    fn finish(mut self) -> Vec<Problem> {
        for (flag, (line, count)) in self.unknown {
            let what = Message::new("store.unknown-flag").arg(count);
            self.problems.add(line, &flag, what);
        }
        self.problems.finish()
    }

    /// The whole file.
    fn file(&mut self, text: &str) -> Result<Vec<Read>, Damage> {
        if text.starts_with(FIRST) && !text.contains(LAST) {
            let end = text.lines().count();
            return Err(Damage::new(end, "store.cut-off"));
        }
        let mut regions = None;
        match self.yaml.begin()? {
            Some((Piece::Map, _)) => {
                while let Some((key, line)) = self.yaml.key()? {
                    if key.content != "regions" {
                        // The writer would have no place for it.
                        return Err(Damage::new(line, "store.unknown-part"));
                    }
                    if regions.is_some() {
                        return Err(Damage::new(line, "store.twice"));
                    }
                    regions = Some(self.regions()?);
                }
                self.yaml.finish()?;
            }
            Some((_, line)) => return Err(Damage::new(line, "store.no-regions")),
            None => {}
        }
        regions.ok_or_else(|| Damage::new(1, "store.no-regions"))
    }

    fn regions(&mut self) -> Result<Vec<Read>, Damage> {
        let mut regions = Vec::new();
        match self.yaml.next()? {
            (Piece::Map, _) => {}
            (Piece::Text(text), _) if text.is_nothing() => return Ok(regions),
            (_, line) => return Err(Damage::new(line, "store.no-regions")),
        }
        while let Some((name, line)) = self.yaml.key()? {
            let first = self.yaml.next()?;
            let id = RegionId::parse(&name.content).map_err(|_| "store.wrong-name");
            let id = match (id, &first.0) {
                (Ok(id), Piece::Map) => id,
                (id, _) => {
                    let what = id.err().unwrap_or("store.not-region");
                    self.fatal.add(line, &name.content, Message::new(what));
                    self.yaml.node(first)?;
                    continue;
                }
            };
            regions.push(self.region(id, line)?);
        }
        Ok(regions)
    }

    /// A region, behind the beginning of its map.
    fn region(&mut self, id: RegionId, line: usize) -> Result<Read, Damage> {
        let mut region = Region::new(id, Shape::Nowhere);
        let mut parent = None;
        let mut draft = Draft::default();
        while let Some((key, at)) = self.yaml.key()? {
            let first = self.yaml.next()?;
            let name = |region: &Region| format!("{}.{}", region.id, key.content);
            match (&*key.content, &first.0) {
                ("type", Piece::Text(text)) => draft.kind = Some(text.content.to_lowercase()),
                ("min" | "max", Piece::Map) => {
                    let corner = self.numbers(["x", "y", "z"])?;
                    draft.corners[usize::from(key.content == "max")] = corner;
                }
                ("min-y" | "max-y", Piece::Text(text)) => {
                    draft.heights[usize::from(key.content == "max-y")] = whole(&text.content);
                }
                ("points", Piece::List) => self.points(&mut draft)?,
                ("priority", Piece::Text(text)) if whole(&text.content).is_some() => {
                    region.priority = whole(&text.content).unwrap_or_default();
                }
                ("parent", Piece::Text(text)) if RegionId::parse(&text.content).is_ok() => {
                    parent = RegionId::parse(&text.content).ok();
                }
                ("flags", Piece::Map) => region.flags = self.flags(&region.id)?,
                ("owners" | "members", Piece::Map) => {
                    let people = self.people(&key.content, &mut region)?;
                    if key.content == "owners" {
                        region.owners = people;
                    } else {
                        region.members = people;
                    }
                }
                (_, Piece::Text(text)) if text.is_nothing() => {}
                (known, _) => {
                    match known {
                        "priority" | "parent" | "flags" | "owners" | "members" => {
                            let what = Message::new("store.wrong-value");
                            self.problems.add(at, &name(&region), what);
                        }
                        "type" | "min" | "max" | "min-y" | "max-y" | "points" => {
                            let what = Message::new("store.no-place");
                            self.fatal.add(at, &name(&region), what);
                        }
                        _ => {}
                    }
                    let entry = self.unread(&key, first)?;
                    region.unread.push(entry);
                }
            }
        }
        match draft.shape() {
            Some(Shape::Nowhere) => {}
            Some(_) if region.id.is_global() => {
                let what = Message::new("store.global-place");
                self.fatal.add(line, region.id.as_str(), what);
            }
            Some(shape) => region.shape = shape,
            None => {
                let what = Message::new("store.no-place");
                self.fatal.add(line, region.id.as_str(), what);
            }
        }
        Ok(Read {
            region,
            parent,
            line,
        })
    }

    /// Something to be kept as it is.
    fn unread(&mut self, key: &Text<'a>, first: Placed<'a>) -> Result<Unread, Damage> {
        let text = in_one_line(&self.yaml.node(first)?)?;
        Ok(Unread {
            key: (*key.content).into(),
            text: text.into(),
        })
    }

    /// The numbers with these names, behind the beginning of their map.
    fn numbers<const N: usize>(&mut self, names: [&str; N]) -> Result<[Option<i32>; N], Damage> {
        let mut numbers = [None; N];
        while let Some((key, _)) = self.yaml.key()? {
            let first = self.yaml.next()?;
            let place = names.iter().position(|name| *name == key.content);
            match (place, &first.0) {
                (Some(place), Piece::Text(text)) => numbers[place] = whole(&text.content),
                _ => drop(self.yaml.node(first)?),
            }
        }
        Ok(numbers)
    }

    fn points(&mut self, draft: &mut Draft) -> Result<(), Damage> {
        loop {
            match self.yaml.next()? {
                (Piece::End, _) => return Ok(()),
                (Piece::Map, line) => match self.numbers(["x", "z"])? {
                    [Some(x), Some(z)] => draft.points.push([x, z]),
                    _ => self
                        .fatal
                        .add(line, "points", Message::new("store.no-place")),
                },
                first => {
                    let line = first.1;
                    self.yaml.node(first)?;
                    self.fatal
                        .add(line, "points", Message::new("store.no-place"));
                }
            }
        }
    }

    fn flags(&mut self, id: &RegionId) -> Result<Flags, Damage> {
        let mut flags = Flags::default();
        let mut unread = Vec::new();
        let mut without_group = Vec::new();
        while let Some((key, line)) = self.yaml.key()? {
            let first = self.yaml.next()?;
            if matches!(&first.0, Piece::Text(text) if text.is_nothing()) {
                continue;
            }
            let node = self.yaml.node(first)?;
            let is_set = match self.find(&key.content) {
                Some((flag, IsGroup::No)) => {
                    let value = value(flag.kind(), &node);
                    // The add-on for extra flags leaves empty lists behind when it takes one away.
                    if flag.is_extra() && value == Some(Value::List(List::default())) {
                        continue;
                    }
                    value.is_some_and(|value| flags.set(flag, value))
                }
                Some((flag, IsGroup::Yes)) => {
                    let group = as_text(&node).and_then(Group::find);
                    group.is_some_and(|group| flags.set_group(flag, Some(group)))
                }
                None => {
                    if let Some((_, count)) = self.unknown.get_mut(&*key.content) {
                        *count += 1;
                    } else if self.unknown.len() < MAX_PROBLEMS {
                        self.unknown.insert(key.content.to_string(), (line, 1));
                    }
                    unread.push((key, node));
                    continue;
                }
            };
            if !is_set {
                if let Some((flag, IsGroup::Yes)) = self.find(&key.content) {
                    without_group.push(flag);
                }
                let name = format!("{id}.flags.{}", key.content);
                self.problems
                    .add(line, &name, Message::new("store.wrong-value"));
                unread.push((key, node));
            }
        }
        if !unread.is_empty() {
            let unread = unread.iter().map(|(key, node)| {
                Ok(Unread {
                    key: (*key.content).into(),
                    text: in_one_line(node)?.into(),
                })
            });
            let mut unread = unread.collect::<Result<Vec<_>, Damage>>()?;
            for flag in without_group {
                // Nobody knows for whom it was meant. Forbidding for all is safe, permitting is not.
                let value = flags.get(flag);
                let value = value.filter(|value| *value != Value::State(State::Deny));
                if let Some(value) = value {
                    flags.remove(flag);
                    unread.push(Unread {
                        key: flag.name().into(),
                        text: Written(&value).to_string().into(),
                    });
                }
            }
            flags.set_unread(unread);
        }
        Ok(flags)
    }

    /// The flag a key names, or whose group it names.
    fn find(&self, key: &str) -> Option<(Flag, IsGroup)> {
        // As files write it, before the slower way for any case.
        let find = |name: &str| {
            let known = self.flags.get(name).copied();
            let known = known.or_else(|| Flag::find(name));
            known.or_else(|| Flag::renamed(name))
        };
        let group = || find(key.strip_suffix("-group")?);
        find(key)
            .map(|flag| (flag, IsGroup::No))
            .or_else(|| group().map(|flag| (flag, IsGroup::Yes)))
    }

    /// Owners or members, behind the beginning of their map. What cannot be read goes to the
    /// region.
    fn people(&mut self, whose: &str, region: &mut Region) -> Result<People, Damage> {
        let mut people = People::default();
        while let Some((key, line)) = self.yaml.key()? {
            let first = self.yaml.next()?;
            if matches!(&first.0, Piece::Text(text) if text.is_nothing()) {
                continue;
            }
            let name = format!("{whose}.{}", key.content);
            let person: fn(&str) -> Option<Person> = match &*key.content {
                "unique-ids" => |text| uuid(text).map(Person::Player),
                "players" => |text| (!text.is_empty()).then(|| Person::Name(text.into())),
                "groups" => |text| (!text.is_empty()).then(|| Person::Group(text.into())),
                _ => {
                    let mut entry = self.unread(&key, first)?;
                    entry.key = name.into();
                    region.unread.push(entry);
                    continue;
                }
            };
            // One entry may stand there without a list.
            let is_list = matches!(first.0, Piece::List);
            let mut next = if is_list { self.yaml.next()? } else { first };
            while !matches!(next.0, Piece::End) {
                let node = self.yaml.node(next)?;
                let is_nothing = matches!(&node[..], [(Piece::Text(text), _)] if text.is_nothing());
                let person = as_text(&node).and_then(person);
                if !is_nothing && person.is_none_or(|person| people.add(person).is_err()) {
                    let place = format!("{}.{name}", region.id);
                    let line = node.first().map_or(line, |&(_, line)| line);
                    self.problems
                        .add(line, &place, Message::new("store.wrong-value"));
                    region.unread.push(Unread {
                        key: name.as_str().into(),
                        text: in_one_line(&node)?.into(),
                    });
                }
                if !is_list {
                    break;
                }
                next = self.yaml.next()?;
            }
        }
        Ok(people)
    }
}

/// Whether a key names a flag's group instead of its value.
enum IsGroup {
    No,
    Yes,
}

impl Draft {
    /// The shape; `None` if something is missing or wrong.
    fn shape(&self) -> Option<Shape> {
        match self.kind.as_deref()? {
            "cuboid" => {
                let corner = |at: usize| {
                    let [x, y, z] = self.corners[at];
                    Some(BlockPos::new(x?, y?, z?))
                };
                Some(Shape::Box(BlockBox::new(corner(0)?, corner(1)?)))
            }
            "poly2d" => {
                let outline = Polygon::new(&self.points)?;
                let [min, max] = self.heights;
                Some(Shape::Prism(Arc::new(Prism::new(outline, min?, max?))))
            }
            "global" => Some(Shape::Nowhere),
            _ => None,
        }
    }
}

/// A whole number, also if it is written as a decimal one.
#[allow(clippy::cast_possible_truncation, reason = "checked to be in range")]
fn whole(text: &str) -> Option<i32> {
    let text = text.trim();
    text.parse().ok().or_else(|| {
        let number = text.parse::<f64>().ok()?.floor();
        (f64::from(i32::MIN)..=f64::from(i32::MAX))
            .contains(&number)
            .then_some(number as i32)
    })
}

fn uuid(text: &str) -> Option<u128> {
    let hex = text.trim().replace('-', "");
    let is_hex = hex.len() == 32 && hex.bytes().all(|c| c.is_ascii_hexdigit());
    is_hex.then(|| u128::from_str_radix(&hex, 16).ok())?
}

fn as_text<'n>(node: &'n Node<'_>) -> Option<&'n str> {
    match node.as_slice() {
        [(Piece::Text(text), _)] => Some(&text.content),
        _ => None,
    }
}

/// The value of a flag.
fn value(kind: Kind, node: &Node<'_>) -> Option<Value> {
    if let Some(text) = as_text(node) {
        // A place needs its world, which stands only in a map.
        return (kind != Kind::Place)
            .then(|| Value::parse(kind, text, "").ok())
            .flatten();
    }
    match (kind, node.as_slice()) {
        (Kind::List(entries), [(Piece::List, _), texts @ .., _]) => {
            let texts = texts.iter().map(|(piece, _)| match piece {
                Piece::Text(text) => Some(&*text.content),
                _ => None,
            });
            let texts: Vec<_> = texts.collect::<Option<_>>()?;
            let list: Result<_, Wrong> = Value::list(entries, texts);
            list.ok()
        }
        (Kind::Place, [(Piece::Map, _), pairs @ .., _]) => place(pairs),
        _ => None,
    }
}

fn place(pairs: &[Placed<'_>]) -> Option<Value> {
    let mut world = None;
    let mut numbers = [None, None, None, Some(0.0), Some(0.0)];
    let (pairs, _) = pairs.as_chunks::<2>();
    for [(key, _), (value, _)] in pairs {
        let (Piece::Text(key), Piece::Text(value)) = (key, value) else {
            return None;
        };
        let names = ["x", "y", "z", "yaw", "pitch"];
        if key.content == "world" {
            world = Some(&*value.content);
        } else {
            // Anything else would be lost.
            let at = names.iter().position(|name| *name == key.content)?;
            let number = value.content.trim().parse::<f64>().ok();
            numbers[at] = number.filter(|number| number.is_finite());
        }
    }
    let [x, y, z, yaw, pitch] = numbers;
    #[allow(clippy::cast_possible_truncation, reason = "a direction needs no more")]
    let [yaw, pitch] = [yaw? as f32, pitch? as f32];
    (yaw.is_finite() && pitch.is_finite()).then_some(())?;
    Some(Value::Place(Arc::new(Place {
        world: world?.into(),
        at: [x?, y?, z?],
        yaw,
        pitch,
    })))
}
