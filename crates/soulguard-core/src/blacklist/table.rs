//! Which sections a block or an item has, by the server's numbers, and what they answer.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit_protect::BlockState;
use soulkit_protect::catalog::Source;

use super::{Deed, Deeds, FILE, On, Section};
use crate::types::old;

const BLOCKS: &str = "minecraft:block";
const ITEMS: &str = "minecraft:item";
const NAMESPACE: &str = "minecraft:";

/// What something is done with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Thing {
    /// A block, by the number of its state.
    Block(u32),
    /// An item, by the number of its type.
    Item(u32),
}

impl From<BlockState> for Thing {
    fn from(BlockState(state): BlockState) -> Self {
        Self::Block(state)
    }
}

/// The blacklist of a world, or its whitelist.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blacklist {
    is_whitelist: bool,
    sections: Box<[Section]>,
    /// In the order of their things, which do not overlap.
    rows: Box<[Row]>,
    /// The numbers of sections of all rows, one after the other.
    of_rows: Box<[u32]>,
    /// The events any section with a known thing does something for, one bit each.
    used: u16,
    /// What sections name although this server does not know it.
    unknown: Box<[String]>,
}

/// A block with all its states, or an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Row {
    first: Thing,
    last: Thing,
    /// Where its sections begin and end in `of_rows`.
    from: u32,
    to: u32,
}

/// What the sections of a thing say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer<'a> {
    /// Whether it may not happen.
    pub is_refused: bool,
    /// What else is done; nothing if no section names it.
    pub deeds: Deeds,
    /// What `tell` says; `None`: our own text.
    pub message: Option<&'a str>,
    /// What `log` and `notify` say; `None`: our own text.
    pub comment: Option<&'a str>,
    /// The same for all states of a block.
    pub thing: Thing,
}

impl Blacklist {
    /// Looks up what the sections name. Answers as well which names this server does not know.
    /// `file` is the folder of the world as problems name it.
    pub fn new(
        sections: Vec<Section>,
        is_whitelist: bool,
        source: &impl Source,
        folder: &str,
    ) -> (Self, Vec<Problem>) {
        let mut finder = Finder::new(&sections, source);
        let (mut notes, mut unknown) = (Vec::new(), Vec::new());
        let mut rows: BTreeMap<(Thing, Thing), Vec<u32>> = BTreeMap::new();
        let mut used = 0;
        for (section, number) in sections.iter().zip(0..) {
            let mut things = BTreeSet::new();
            for name in &section.things {
                if !finder.find(name, &mut things) {
                    unknown.push(name.clone());
                    let what = Message::new("listed.unknown-thing").arg(name.as_str());
                    notes.push(Problem {
                        line: Some(section.line),
                        ..Problem::of(format!("{folder}/{FILE}"), what)
                    });
                }
            }
            if !things.is_empty() {
                let events = On::ALL.into_iter().filter(|&on| section.does(on));
                used |= events.fold(0, |all, on| all | 1 << on as u16);
            }
            for thing in things {
                rows.entry(thing).or_default().push(number);
            }
        }
        if is_whitelist {
            // What nobody names is refused, too.
            used = u16::MAX;
        }
        let mut of_rows = Vec::new();
        let rows = rows.into_iter().map(|((first, last), sections)| {
            let from = of_rows.len();
            of_rows.extend(sections);
            let place = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
            Row {
                first,
                last,
                from: place(from),
                to: place(of_rows.len()),
            }
        });
        let list = Self {
            is_whitelist,
            rows: rows.collect(),
            of_rows: of_rows.into(),
            sections: sections.into(),
            used,
            unknown: unknown.into(),
        };
        (list, notes)
    }

    /// The same list with what its tags stand for now; `None` if that is the same as before. The
    /// problems are only those that are new.
    pub fn renewed(&self, source: &impl Source, folder: &str) -> Option<(Self, Vec<Problem>)> {
        let mut names = self.sections.iter().flat_map(|section| &section.things);
        if !names.any(|name| name.starts_with('#')) {
            return None;
        }
        let sections = self.sections.to_vec();
        let (new, notes) = Self::new(sections, self.is_whitelist, source, folder);
        let named = notes.into_iter().zip(&new.unknown);
        let notes = named.filter(|(_, name)| !self.unknown.contains(name));
        let notes = notes.map(|(note, _)| note).collect();
        (new != *self).then_some((new, notes))
    }

    /// Whether anything can come of an event. If not, whoever hears of it need not listen.
    #[inline]
    pub const fn asks(&self, on: On) -> bool {
        self.used >> on as u16 & 1 == 1
    }

    /// Whether some section does this.
    pub fn does(&self, deed: Deed) -> bool {
        let mut sections = self.sections.iter();
        sections.any(|section| {
            let mut all = On::ALL.into_iter();
            all.any(|on| section.on(on).is_some_and(|deeds| deeds.has(deed)))
        })
    }

    /// The sections that name a thing, with the thing all its states share.
    fn sections(&self, thing: Thing) -> Option<(Thing, &[u32])> {
        let after = self.rows.partition_point(|row| row.first <= thing);
        let row = self.rows.get(after.checked_sub(1)?)?;
        let sections = self.of_rows.get(row.from as usize..row.to as usize)?;
        (thing <= row.last).then_some((row.first, sections))
    }

    /// What the list says; `None`: it has nothing to do with it. `is_ignored` says whether a
    /// section with groups or permissions to ignore is not about whoever does it.
    #[inline]
    pub fn ask(
        &self,
        on: On,
        thing: Thing,
        mut is_ignored: impl FnMut(&Section) -> bool,
    ) -> Option<Answer<'_>> {
        if !self.asks(on) {
            return None;
        }
        let (thing, sections) = self.sections(thing).unwrap_or((thing, &[]));
        let mut answer = Answer {
            is_refused: self.is_whitelist,
            deeds: Deeds::default(),
            message: None,
            comment: None,
            thing,
        };
        for &number in sections {
            let section = self.sections.get(number as usize)?;
            let Some(deeds) = section.on(on) else {
                continue;
            };
            let has_exceptions =
                !section.ignored_groups.is_empty() || !section.ignored_permissions.is_empty();
            if has_exceptions && is_ignored(section) {
                if self.is_whitelist {
                    answer.is_refused = false;
                }
                continue;
            }
            answer.deeds = answer.deeds.and(deeds);
            answer.message = answer.message.or(section.message.as_deref());
            answer.comment = answer.comment.or(section.comment.as_deref());
        }
        if self.is_whitelist {
            answer.is_refused &= !answer.deeds.has(Deed::Allow);
        } else {
            answer.is_refused = answer.deeds.has(Deed::Deny);
        }
        (answer.is_refused || !answer.deeds.is_empty()).then_some(answer)
    }
}

impl Section {
    /// Whether anything comes of an event.
    fn does(&self, on: On) -> bool {
        self.on(on).is_some_and(|deeds| !deeds.is_empty())
    }
}

/// Finds the numbers of names.
struct Finder<'a, S> {
    source: &'a S,
    /// The states of each block: the first and the last. Wall torches and the like also go by the
    /// name of the item they are placed with.
    blocks: BTreeMap<String, Vec<(Thing, Thing)>>,
    items: HashSet<String>,
}

impl<'a, S: Source> Finder<'a, S> {
    fn new(sections: &[Section], source: &'a S) -> Self {
        let mut blocks = BTreeMap::<String, Vec<_>>::new();
        let is_needed = sections.iter().any(|section| !section.things.is_empty());
        let states = is_needed.then(|| source.states()).into_iter().flatten();
        let mut last: Option<(String, u32, u32)> = None;
        let mut put = |block: Option<(String, u32, u32)>| {
            if let Some((name, first, last)) = block {
                let span = (Thing::Block(first), Thing::Block(last));
                if name.contains("wall_") {
                    let standing = name.replace("wall_", "");
                    blocks.entry(standing).or_default().push(span);
                }
                blocks.entry(name).or_default().push(span);
            }
        };
        // The states of a block follow each other.
        for (state, number) in states.zip(0..) {
            let name = state.split_once('[').map_or(&*state, |(name, _)| name);
            match &mut last {
                Some((block, _, end)) if block == name => *end = number,
                _ => put(last.replace((name.to_owned(), number, number))),
            }
        }
        put(last);
        let items = if is_needed {
            source.names(ITEMS)
        } else {
            Vec::new()
        };
        Self {
            source,
            blocks,
            items: items.into_iter().collect(),
        }
    }

    /// Adds what a name stands for. Answers whether that is anything.
    fn find(&mut self, name: &str, things: &mut BTreeSet<(Thing, Thing)>) -> bool {
        if let Some(tag) = name.strip_prefix('#') {
            let tag = full(tag);
            let registries = [BLOCKS, ITEMS].into_iter();
            let all = registries.filter_map(|registry| self.source.tag(registry, &tag));
            let mut is_known = false;
            for name in all.flatten() {
                is_known |= self.find_one(&name, things);
            }
            return is_known;
        }
        if self.find_one(&full(name), things) {
            return true;
        }
        let mut is_known = false;
        for name in old::today(name) {
            is_known |= self.find_one(&full(&name), things);
        }
        is_known
    }

    fn find_one(&self, name: &str, things: &mut BTreeSet<(Thing, Thing)>) -> bool {
        let blocks = self.blocks.get(name);
        things.extend(blocks.into_iter().flatten());
        let item = self
            .items
            .contains(name)
            .then(|| self.source.key(name))
            .flatten()
            .map(Thing::Item);
        things.extend(item.map(|item| (item, item)));
        blocks.is_some() || item.is_some()
    }
}

/// The name with its namespace.
fn full(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("{NAMESPACE}{name}")
    }
}

#[cfg(test)]
mod tests {
    use soulkit_protect::catalog::Life;

    use super::super::parse;
    use super::*;

    const STATES: [&str; 9] = [
        "stone",
        "oak_log[axis=x]",
        "oak_log[axis=y]",
        "torch",
        "tnt[unstable=false]",
        "tnt[unstable=true]",
        "wall_torch[facing=north]",
        "wall_torch[facing=south]",
        "cobblestone_wall",
    ];
    const HAS: [&str; 6] = [
        "stone",
        "oak_log",
        "torch",
        "tnt",
        "stick",
        "crafting_table",
    ];

    /// Logs are those of oak, unless there are none.
    struct Small {
        has_logs: bool,
    }

    const SMALL: Small = Small { has_logs: true };

    impl Source for Small {
        fn states(&self) -> impl Iterator<Item = String> {
            STATES.into_iter().map(full)
        }
        fn names(&self, _: &str) -> Vec<String> {
            HAS.into_iter().map(full).collect()
        }
        fn tag(&self, registry: &str, tag: &str) -> Option<Vec<String>> {
            let is_it = tag == "minecraft:logs" && registry == BLOCKS;
            (is_it && self.has_logs).then(|| vec![full("oak_log")])
        }
        fn key(&self, name: &str) -> Option<u32> {
            let mut items = HAS.into_iter().map(full);
            items
                .position(|item| item == name)
                .and_then(|at| u32::try_from(100 + 7 * at).ok())
        }
        fn life(&self, _: &str) -> Life {
            Life::Nothing
        }
    }

    fn list(text: &str, is_whitelist: bool) -> (Blacklist, Vec<Problem>) {
        let (sections, faults) = parse(text);
        assert_eq!(faults, []);
        Blacklist::new(sections, is_whitelist, &SMALL, "worlds/world")
    }

    /// The first states and items that are refused.
    fn refused(list: &Blacklist, on: On) -> (Vec<u32>, Vec<u32>) {
        let is_refused = |thing| {
            let answer = list.ask(on, thing, |_| false);
            answer.is_some_and(|answer| answer.is_refused)
        };
        (
            (0..10).filter(|&n| is_refused(Thing::Block(n))).collect(),
            (90..150).filter(|&n| is_refused(Thing::Item(n))).collect(),
        )
    }

    #[test]
    fn a_name_means_block_and_item_with_all_states() {
        let (list, notes) = list(
            "[torch,#logs]\non-break=deny\n[workbench, minecraft:stick]\non-drop=deny\n\
             [flying_pig,stone,#pigs]\non-place=log,deny",
            false,
        );
        assert_eq!(
            refused(&list, On::Break),
            (vec![1, 2, 3, 6, 7], vec![107, 114])
        );
        assert_eq!(refused(&list, On::Drop), (vec![], vec![128, 135]));
        assert_eq!(refused(&list, On::Place), (vec![0], vec![100]));
        let of = |on| list.asks(on);
        assert_eq!(On::ALL.into_iter().filter(|&on| of(on)).count(), 3);
        assert!(list.does(Deed::Log) && !list.does(Deed::Kick));
        let lines = notes.iter().map(|note| (note.line, note.file.as_str()));
        let place = (Some(5), "worlds/world/blacklist.txt");
        assert_eq!(lines.collect::<Vec<_>>(), [place, place]);
    }

    #[test]
    fn all_sections_of_a_thing_count_except_for_whoever_they_ignore() {
        let (list, _) = list(
            "[tnt]\nignore-groups=Staff\non-place=deny,tell\nmessage=No\n\
             [tnt,stone]\non-place=log,kick\ncomment=Look\nmessage=Later",
            false,
        );
        let tnt = Thing::Block(5);
        let answer = list.ask(On::Place, tnt, |_| false).unwrap();
        assert!(answer.is_refused && answer.deeds.has(Deed::Kick) && answer.deeds.has(Deed::Tell));
        assert_eq!((answer.message, answer.comment), (Some("No"), Some("Look")));
        assert_eq!(answer.thing, Thing::Block(4));

        let staff = |section: &Section| section.ignored_groups == ["staff"];
        let answer = list.ask(On::Place, tnt, staff).unwrap();
        assert!(!answer.is_refused && answer.deeds.has(Deed::Log));
        assert_eq!(answer.message, Some("Later"));
        // Whoever has no exceptions is not looked at.
        let nobody = |_: &Section| panic!("asked");
        assert!(list.ask(On::Place, Thing::Block(0), nobody).is_some());
        assert!(list.ask(On::Place, Thing::Block(1), nobody).is_none());
        assert!(list.ask(On::Break, tnt, nobody).is_none());
    }

    #[test]
    fn a_whitelist_permits_only_what_it_names() {
        let text = "[stone]\non-place=allow\non-use=allow,log\non-break=deny\n\
            [tnt]\nignore-perms=boom\non-place=log";
        let (list, _) = list(text, true);
        assert_eq!(refused(&list, On::Place).0, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(refused(&list, On::Break).0.len(), 10);
        let stone = list.ask(On::Use, Thing::Item(100), |_| false).unwrap();
        assert!(!stone.is_refused && stone.deeds.has(Deed::Log));
        assert_eq!(
            list.ask(On::Place, Thing::Block(0), |_| true)
                .map(|a| a.is_refused),
            Some(false)
        );
        assert_eq!(list.ask(On::Place, Thing::Block(4), |_| true), None);
        assert!(On::ALL.into_iter().all(|on| list.asks(on)));
    }

    #[test]
    fn a_list_follows_tags_that_go_and_come() {
        let (list, _) = list("[stone,#logs,#pigs]\non-break=deny", false);
        assert!(list.renewed(&SMALL, "").is_none());
        let without = Small { has_logs: false };
        let (fewer, notes) = list.renewed(&without, "").unwrap();
        assert_eq!((refused(&fewer, On::Break).0, notes.len()), (vec![0], 1));
        assert!(fewer.renewed(&without, "").is_none());
        assert_eq!(fewer.renewed(&SMALL, ""), Some((list, vec![])));
    }

    #[test]
    fn a_list_without_known_things_asks_nothing() {
        let (list, notes) = list("[nothing]\non-use=deny", false);
        assert_eq!(notes.len(), 1);
        assert!(On::ALL.into_iter().all(|on| !list.asks(on)));
        let (empty, notes) = Blacklist::new(Vec::new(), false, &SMALL, "");
        assert_eq!((empty, notes), (Blacklist::default(), vec![]));
    }
}
