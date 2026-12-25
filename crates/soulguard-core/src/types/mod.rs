//! Types of blocks, items and beings that lists of flags name, one bit for each.
//!
//! A server's types stand once in an [`Index`]. What a list names is found when a region gets it or
//! its file is read, so a question looks up a bit and compares no names.

mod again;
mod items;
pub(crate) mod old;

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::sync::Arc;

use soulkit_protect::BlockState;
use soulkit_protect::catalog::{self, Harm};

use crate::decide::Identity;
use crate::flag::{Entries, Kind, OF_TYPES, Value};
use crate::set::RegionSet;
use crate::settings::BlockSet;

pub use again::renewed;
pub(crate) use items::can_be_disabled;
pub use items::{BENCH_WORDS, Bench, DISABLED, THROWN};

const BLOCKS: &str = "minecraft:block";
const BEINGS: &str = "minecraft:entity_type";
const NAMESPACE: &str = "minecraft:";

/// What a list can name of a server besides what the shared catalog asks for.
pub trait Source: catalog::Source {
    /// The number of a state of the block with this name; `None` if there is no such block.
    fn block(&self, name: &str) -> Option<BlockState>;
}

/// The words for many beings at once, as they stand in lists.
pub const CATEGORIES: [&str; 4] = ["ALL", "ALL_HOSTILE", "ALL_NEUTRAL", "ALL_PEACEFUL"];

/// Beings that fight only when somebody makes them.
const NEUTRAL: [&str; 11] = [
    "bee",
    "dolphin",
    "fox",
    "goat",
    "iron_golem",
    "llama",
    "panda",
    "polar_bear",
    "snow_golem",
    "trader_llama",
    "wolf",
];
/// The game counts it among the monsters, because nobody minds it.
const BAT: &str = "bat";

/// The types of one server in the order of their numbers.
#[derive(Debug, Default)]
pub struct Index {
    /// The first state of each block.
    blocks: Box<[u32]>,
    /// The states that stand in water.
    soaked: BlockSet,
    beings: Box<[(u32, Temper)]>,
    items: Box<[u32]>,
    /// The places of blocks that are benches.
    benches: Box<[(usize, Bench)]>,
}

/// To which of the [`CATEGORIES`] a being belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Temper {
    Hostile,
    Neutral,
    Peaceful,
    /// A thing without a life, which only its own name means.
    Thing,
}

/// The types a list names.
#[derive(Default)]
pub struct Types {
    index: Arc<Index>,
    /// By the place in the index.
    bits: Box<[u64]>,
    has_water: bool,
    has_fire: bool,
    unknown: Box<[Arc<str>]>,
}

impl Index {
    /// Reads the types of a server. `harm` says what kind of being has a number.
    pub fn new(source: &impl Source, harm: impl Fn(u32) -> Harm) -> Self {
        let (mut blocks, mut soaked) = (Vec::new(), BlockSet::default());
        // The states of a block follow each other.
        let mut last = String::new();
        for (state, number) in source.states().zip(0..) {
            let name = state.split_once('[').map_or(&*state, |(name, _)| name);
            if name != last {
                name.clone_into(&mut last);
                blocks.push(number);
            }
            if state.contains("waterlogged=true") {
                soaked.insert(number);
            }
        }
        let names = source.names(BEINGS).into_iter();
        let mut beings: Vec<_> = names
            .filter_map(|name| {
                let number = source.key(&name)?;
                Some((number, Temper::of(&name, harm(number))))
            })
            .collect();
        beings.sort_unstable_by_key(|(number, _)| *number);
        let mut index = Self {
            blocks: blocks.into(),
            soaked,
            beings: beings.into(),
            items: items::all(source),
            benches: Box::default(),
        };
        index.benches = items::bench_blocks(&index, source);
        index
    }

    #[inline]
    fn block(&self, BlockState(state): BlockState) -> Option<usize> {
        self.blocks
            .partition_point(|first| *first <= state)
            .checked_sub(1)
    }

    #[inline]
    fn being(&self, number: u32) -> Option<usize> {
        let place = self
            .beings
            .binary_search_by_key(&number, |(being, _)| *being);
        place.ok()
    }

    #[inline]
    fn item(&self, number: u32) -> Option<usize> {
        self.items.binary_search(&number).ok()
    }

    /// Whether the block stands in water.
    #[inline]
    pub fn is_soaked(&self, block: BlockState) -> bool {
        self.soaked.has(block)
    }
}

impl Temper {
    fn of(name: &str, harm: Harm) -> Self {
        let name = name.strip_prefix(NAMESPACE).unwrap_or(name);
        match harm {
            _ if NEUTRAL.contains(&name) => Self::Neutral,
            Harm::Monster if name != BAT => Self::Hostile,
            Harm::ArmorStand => Self::Peaceful,
            harm if harm.is_alive() => Self::Peaceful,
            _ => Self::Thing,
        }
    }

    /// Whether a word for many beings, in lower case, means it; `None`: it is no such word.
    fn is_in(self, category: &str) -> Option<bool> {
        Some(match category {
            "all" => self != Self::Thing,
            "all_hostile" => self == Self::Hostile,
            "all_neutral" => self == Self::Neutral,
            "all_peaceful" => self == Self::Peaceful,
            _ => return None,
        })
    }
}

impl Types {
    /// What the names of a list stand for.
    pub fn find(index: &Arc<Index>, of: Entries, names: &[Arc<str>], source: &impl Source) -> Self {
        let (mut places, mut unknown) = (BTreeSet::new(), Vec::new());
        for entry in names {
            let name = entry.to_lowercase();
            let is_known = match of {
                Entries::Blocks => find_blocks(index, &name, source, &mut places),
                Entries::Items | Entries::Thrown => items::find(index, &name, source, &mut places),
                Entries::Disabled => items::find_disabled(index, &name, source, &mut places),
                Entries::Benches => items::find_bench(&name, &mut places),
                _ => find_beings(index, of, &name, source, &mut places),
            };
            if !is_known {
                unknown.push(Arc::clone(entry));
            }
        }
        let mut bits = vec![0; places.last().map_or(0, |last| last / 64 + 1)];
        for place in &places {
            bits[place / 64] |= 1 << (place % 64);
        }
        let mut types = Self {
            index: Arc::clone(index),
            bits: bits.into(),
            unknown: unknown.into(),
            ..Self::default()
        };
        if of == Entries::Blocks {
            let has = |name| {
                source
                    .block(name)
                    .is_some_and(|block| types.has_block(block))
            };
            (types.has_water, types.has_fire) = (has("minecraft:water"), has("minecraft:fire"));
        }
        types
    }

    #[inline]
    fn has(&self, place: Option<usize>) -> bool {
        place.is_some_and(|place| {
            let word = self.bits.get(place / 64);
            word.is_some_and(|word| word >> (place % 64) & 1 == 1)
        })
    }

    /// Whether the list names this block.
    #[inline]
    pub fn has_block(&self, block: BlockState) -> bool {
        self.has(self.index.block(block))
    }

    /// Whether it names the type of being with this number.
    #[inline]
    pub fn has_being(&self, number: u32) -> bool {
        self.has(self.index.being(number))
    }

    /// Whether it names the item with this number. Things that are thrown have the same number as
    /// their item, because the server gives each name one.
    #[inline]
    pub fn has_item(&self, number: u32) -> bool {
        self.has(self.index.item(number))
    }

    /// Whether it names a bench. `with_ender`: the word for all means ender chests as well.
    pub fn has_bench(&self, bench: Bench, with_ender: bool) -> bool {
        items::names(|place| self.has(Some(place)), bench, with_ender)
    }

    /// Whether it names the bench this block is.
    pub fn has_bench_block(&self, block: BlockState, with_ender: bool) -> bool {
        let place = self.index.block(block);
        let mut benches = self.index.benches.iter();
        let bench = benches.find(|(at, _)| Some(*at) == place);
        bench.is_some_and(|(_, bench)| self.has_bench(*bench, with_ender))
    }

    /// Whether it names water.
    pub const fn has_water(&self) -> bool {
        self.has_water
    }

    /// Whether it names fire.
    pub const fn has_fire(&self) -> bool {
        self.has_fire
    }

    /// Whether the block stands in water.
    pub fn is_soaked(&self, block: BlockState) -> bool {
        self.index.is_soaked(block)
    }

    /// Whether both name the same of one server, and miss the same.
    fn is_same(&self, other: &Self) -> bool {
        self.bits == other.bits && self.unknown == other.unknown
    }

    /// Entries that stand for nothing on this server.
    pub fn unknown(&self) -> &[Arc<str>] {
        &self.unknown
    }
}

/// Adds the places of the blocks a name in lower case stands for. Answers whether there are any.
fn find_blocks(
    index: &Index,
    name: &str,
    source: &impl Source,
    places: &mut BTreeSet<usize>,
) -> bool {
    let mut add = |name: &str| {
        // A single state is no type.
        let block = (!name.contains('[')).then(|| source.block(name)).flatten();
        let place = block.and_then(|block| index.block(block));
        places.extend(place);
        place.is_some()
    };
    if let Some(tag) = name.strip_prefix('#') {
        let names = source.tag(BLOCKS, &full(tag)).unwrap_or_default();
        return names.iter().fold(false, |found, name| add(name) | found);
    }
    let name = match name {
        "water_bucket" => "water",
        "lava_bucket" => "lava",
        name => name,
    };
    // The game has a block of its own for torches, signs and the like at a wall.
    let mut add_with_wall = |name: &str| {
        let name = full(name);
        let found = add(&name);
        if found {
            let (namespace, name) = name.split_once(':').unwrap_or(("", &name));
            let starts = name.match_indices('_').map(|(at, _)| at + 1);
            for start in [0].into_iter().chain(starts) {
                let (before, after) = name.split_at(start);
                add(&format!("{namespace}:{before}wall_{after}"));
            }
        }
        found
    };
    add_with_wall(name)
        || old::today(name)
            .iter()
            .fold(false, |found, name| add_with_wall(name) | found)
}

/// The same for beings.
fn find_beings(
    index: &Index,
    of: Entries,
    name: &str,
    source: &impl Source,
    places: &mut BTreeSet<usize>,
) -> bool {
    if of == Entries::Mobs && Temper::Thing.is_in(name).is_some() {
        let all = index.beings.iter().enumerate();
        let meant = all.filter(|(_, (_, temper))| temper.is_in(name) == Some(true));
        places.extend(meant.map(|(place, _)| place));
        return true;
    }
    let find = |name: &str| source.key(&full(name)).and_then(|key| index.being(key));
    let short = name.strip_prefix(NAMESPACE).unwrap_or(name);
    let place = find(name).or_else(|| find(old::being(short)?));
    places.extend(place);
    place.is_some()
}

/// The name with its namespace.
fn full(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("{NAMESPACE}{name}")
    }
}

/// Finds what the lists of these regions name before anybody asks, equal lists once. Answers which
/// entries stand for nothing on this server.
pub fn prepare(regions: &RegionSet, identity: &dyn Identity) -> BTreeSet<Arc<str>> {
    let mut unknown = BTreeSet::new();
    if !regions.used().meets(&OF_TYPES) {
        return unknown;
    }
    let mut known = HashMap::new();
    for (_, region) in regions.iter() {
        for flag in OF_TYPES.iter() {
            let (Kind::List(of), Some(Value::List(list))) = (flag.kind(), region.flags.value(flag))
            else {
                continue;
            };
            let types = list.types(|names| {
                let same = known.entry((of, &**list));
                let types = same.or_insert_with(|| identity.find_types(of, names));
                types.clone()
            });
            let missing = types.into_iter().flat_map(Types::unknown);
            unknown.extend(missing.cloned());
        }
    }
    unknown
}

impl fmt::Debug for Types {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count: u32 = self.bits.iter().map(|word| word.count_ones()).sum();
        f.debug_struct("Types")
            .field("count", &count)
            .field("unknown", &self.unknown)
            .finish_non_exhaustive()
    }
}

/// A small server for tests.
#[cfg(test)]
pub(crate) mod testing {
    use soulkit_protect::catalog::Life;

    use super::*;

    const STATES: [&str; 13] = [
        "stone",
        "oak_log[axis=x]",
        "oak_log[axis=y]",
        "torch",
        "wall_torch[facing=north]",
        "oak_slab[waterlogged=false]",
        "oak_slab[waterlogged=true]",
        "water[level=0]",
        "water[level=1]",
        "fire",
        "crafting_table",
        "chipped_anvil[facing=north]",
        "ender_chest",
    ];
    const ITEMS: [&str; 6] = [
        "mace",
        "iron_spear",
        "wooden_spear",
        "egg",
        "experience_bottle",
        "stick",
    ];
    const ALIVE: [(&str, Harm); 6] = [
        ("zombie", Harm::Monster),
        ("bat", Harm::Monster),
        ("wolf", Harm::Animal),
        ("villager", Harm::Villager),
        ("armor_stand", Harm::ArmorStand),
        ("oak_boat", Harm::Vehicle),
    ];

    #[derive(Clone, Copy, Debug)]
    pub struct Small;

    impl catalog::Source for Small {
        fn states(&self) -> impl Iterator<Item = String> {
            STATES.into_iter().map(full)
        }
        fn names(&self, registry: &str) -> Vec<String> {
            if registry == BEINGS {
                ALIVE.map(|(name, _)| full(name)).to_vec()
            } else {
                ITEMS.map(full).to_vec()
            }
        }
        fn tag(&self, _: &str, tag: &str) -> Option<Vec<String>> {
            match tag {
                "minecraft:logs" => Some(vec![full("oak_log")]),
                "minecraft:spears" => Some(vec![full("iron_spear"), full("wooden_spear")]),
                _ => None,
            }
        }
        /// From behind, since the numbers need not stand in the order of the names.
        fn key(&self, name: &str) -> Option<u32> {
            let mut names = ALIVE.iter().map(|(name, _)| name).chain(&ITEMS);
            let place = names.position(|known| full(known) == name)?;
            u32::try_from(100 - 7 * place).ok()
        }
        fn life(&self, _: &str) -> Life {
            Life::Nothing
        }
    }

    impl Source for Small {
        fn block(&self, name: &str) -> Option<BlockState> {
            let is_it = |state: &&str| state.split('[').next().map(full).as_deref() == Some(name);
            let place = STATES.iter().position(is_it)?;
            u32::try_from(place).ok().map(BlockState)
        }
    }

    /// The state of this block with the highest number.
    pub fn block(name: &str) -> BlockState {
        let is_it = |state: &&str| state.starts_with(name);
        let place = STATES.iter().rposition(is_it).unwrap();
        BlockState(u32::try_from(place).unwrap())
    }

    /// The number of a being or an item.
    pub fn being(name: &str) -> u32 {
        catalog::Source::key(&Small, &full(name)).unwrap()
    }

    pub fn find(of: Entries, names: &[Arc<str>]) -> Arc<Types> {
        let harm = |number| {
            ALIVE
                .iter()
                .find(|(name, _)| being(name) == number)
                .unwrap()
                .1
        };
        let index = Arc::new(Index::new(&Small, harm));
        Arc::new(Types::find(&index, of, names, &Small))
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{being, block, find};
    use super::*;
    use crate::flag::Value;

    fn read(of: Entries, text: &str) -> Arc<Types> {
        let Ok(Value::List(list)) = Value::parse(Kind::List(of), text, "") else {
            panic!("no list: {text}");
        };
        find(of, &list)
    }

    #[test]
    fn a_name_means_all_states_of_a_block_and_the_one_at_a_wall() {
        for (text, states) in [
            ("minecraft:Stone", &[0][..]),
            ("#logs", &[1, 2]),
            ("TORCH", &[3, 4]),
            ("wall_torch", &[4]),
            ("oak_slab,workbench", &[5, 6, 10]),
            ("WATER_BUCKET", &[7, 8]),
            ("fire", &[9]),
        ] {
            let types = read(Entries::Blocks, text);
            let named = (0..11).filter(|state| types.has_block(BlockState(*state)));
            assert_eq!(named.collect::<Vec<_>>(), states, "{text}");
            assert_eq!(types.unknown(), [], "{text}");
            assert_eq!(types.has_water(), text == "WATER_BUCKET");
            assert_eq!(types.has_fire(), text == "fire");
        }
        let types = read(Entries::Blocks, "ston,stone,#pigs,mod:lamp,lava_bucket");
        assert_eq!(
            types
                .unknown()
                .iter()
                .map(|name| &**name)
                .collect::<Vec<_>>(),
            ["STON", "#minecraft:pigs", "mod:lamp", "LAVA_BUCKET"]
        );
        assert!(types.is_soaked(BlockState(6)) && !types.is_soaked(BlockState(5)));
        assert!(!types.has_block(BlockState(500)) && !Types::default().has_block(BlockState(0)));
    }

    #[test]
    fn words_for_many_beings_leave_things_out() {
        let all = [
            "zombie",
            "bat",
            "wolf",
            "villager",
            "armor_stand",
            "oak_boat",
        ];
        for (text, beings) in [
            ("all", &all[..5]),
            ("ALL_HOSTILE", &["zombie"]),
            ("all_neutral", &["wolf"]),
            ("ALL_PEACEFUL", &["bat", "villager", "armor_stand"]),
            ("minecraft:bat,oak_boat", &["bat", "oak_boat"]),
        ] {
            let types = read(Entries::Mobs, text);
            let named = all.iter().filter(|name| types.has_being(being(name)));
            assert_eq!(named.copied().collect::<Vec<_>>(), beings, "{text}");
            assert_eq!(types.unknown(), [], "{text}");
        }
        // The list of the original knows no such words.
        assert_eq!(read(Entries::Beings, "all,bat").unknown().len(), 1);
        assert!(!read(Entries::Mobs, "bat").has_being(1));
    }

    #[test]
    fn items_are_named_alone_by_tags_and_by_the_words_of_each_flag() {
        let all = [
            "mace",
            "iron_spear",
            "wooden_spear",
            "egg",
            "experience_bottle",
            "stick",
        ];
        for (of, text, items) in [
            (Entries::Items, "minecraft:Stick,exp_bottle", &[4, 5][..]),
            (Entries::Items, "#spears", &[1, 2]),
            (Entries::Disabled, "spear", &[1, 2]),
            (Entries::Disabled, "MACE, iron_spear", &[0, 1]),
            (Entries::Thrown, "minecraft:egg", &[3]),
        ] {
            let types = read(of, text);
            let named = (0..all.len()).filter(|item| types.has_item(being(all[*item])));
            assert_eq!(named.collect::<Vec<_>>(), items, "{text}");
            assert_eq!(types.unknown(), [], "{text}");
        }
        let unknown = read(Entries::Disabled, "trident,gold_spear,mace");
        assert_eq!(unknown.unknown(), ["TRIDENT".into(), "GOLD_SPEAR".into()]);
        for wrong in ["stick", "spears", "_spear", "#spears"] {
            let is_wrong = |of| Value::parse(Kind::List(of), wrong, "").is_err();
            assert!(
                is_wrong(Entries::Thrown) && is_wrong(Entries::Disabled),
                "{wrong}"
            );
        }
    }

    #[test]
    fn all_benches_leave_ender_chests_out_unless_a_setting_says_so() {
        let [bench, anvil, ender] = ["crafting_table", "chipped_anvil", "ender_chest"].map(block);
        for (text, with_ender, named) in [
            ("ALL", false, [true, true, false]),
            ("minecraft:all", true, [true; 3]),
            ("craft", true, [true, false, false]),
            ("ENDER,ANVIL", false, [false, true, true]),
        ] {
            let types = read(Entries::Benches, text);
            assert_eq!(types.unknown(), []);
            let blocks = [bench, anvil, ender].map(|at| types.has_bench_block(at, with_ender));
            assert_eq!(blocks, named, "{text}");
            let benches = [Bench::Craft, Bench::Anvil, Bench::Ender];
            let benches = benches.map(|bench| types.has_bench(bench, with_ender));
            assert_eq!(benches, named, "{text}");
            assert!(!types.has_bench_block(block("stone"), with_ender));
        }
        assert!(Value::parse(Kind::List(Entries::Benches), "furnace", "").is_err());
        assert_eq!(Bench::of_menu("minecraft:smithing"), Some(Bench::Smithing));
        assert_eq!(
            [Bench::of_menu(""), Bench::of_menu("minecraft:generic_9x3")],
            [None; 2]
        );
    }
}
