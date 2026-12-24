//! Items and workstations that lists of flags name.

use std::collections::BTreeSet;

use super::{Index, NAMESPACE, Source, full, old};

const ITEMS: &str = "minecraft:item";
/// The words of `disable-completely` besides those for single spears.
pub const DISABLED: [&str; 7] = [
    "MACE",
    "FIREWORK_ROCKET",
    "WIND_CHARGE",
    "TOTEM_OF_UNDYING",
    "TRIDENT",
    "GOAT_HORN",
    SPEARS,
];
/// All spears; each one ends like that.
const SPEARS: &str = "SPEAR";
/// The words of `disable-throw`.
pub const THROWN: [&str; 4] = ["EGG", "SNOWBALL", "ENDER_PEARL", "EXPERIENCE_BOTTLE"];

/// Whether `disable-completely` takes this word.
pub(crate) fn can_be_disabled(word: &str) -> bool {
    let mut one = word.strip_suffix(SPEARS).into_iter();
    DISABLED.contains(&word) || one.any(|of| of.len() > 1 && of.ends_with('_'))
}

/// Something with a menu for work, or an ender chest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bench {
    /// An anvil, damaged or not.
    Anvil,
    /// A cartography table.
    Cartography,
    /// A crafting table.
    Craft,
    /// An ender chest.
    Ender,
    /// A grindstone.
    Grindstone,
    /// A loom.
    Loom,
    /// A smithing table.
    Smithing,
    /// A stonecutter.
    Stonecutter,
}

/// All benches with the word for them, the menu they open and the blocks.
const BENCHES: [(Bench, &str, &str, &[&str]); 8] = [
    (
        Bench::Anvil,
        "ANVIL",
        "minecraft:anvil",
        &["anvil", "chipped_anvil", "damaged_anvil"],
    ),
    (
        Bench::Cartography,
        "CARTOGRAPHY",
        "minecraft:cartography_table",
        &["cartography_table"],
    ),
    (
        Bench::Craft,
        "CRAFT",
        "minecraft:crafting",
        &["crafting_table"],
    ),
    // Its menu is that of any chest.
    (Bench::Ender, "ENDER", "", &["ender_chest"]),
    (
        Bench::Grindstone,
        "GRINDSTONE",
        "minecraft:grindstone",
        &["grindstone"],
    ),
    (Bench::Loom, "LOOM", "minecraft:loom", &["loom"]),
    (
        Bench::Smithing,
        "SMITHING",
        "minecraft:smithing",
        &["smithing_table"],
    ),
    (
        Bench::Stonecutter,
        "STONECUTTER",
        "minecraft:stonecutter",
        &["stonecutter"],
    ),
];
/// All of them, ender chests only if a setting says so. Its place among the bits of a list is
/// behind those of the benches.
const ALL: &str = "ALL";
/// The words of `permit-workbenches`.
pub const BENCH_WORDS: [&str; 9] = {
    let mut words = [ALL; 9];
    let mut at = 0;
    while at < BENCHES.len() {
        words[at + 1] = BENCHES[at].1;
        at += 1;
    }
    words
};

impl Bench {
    /// The one whose menu has this kind; an ender chest has none of its own.
    pub fn of_menu(kind: &str) -> Option<Self> {
        let all = BENCHES.iter().filter(|(_, _, menu, _)| !menu.is_empty());
        let mut all = all.filter(|(_, _, menu, _)| *menu == kind);
        all.next().map(|(bench, ..)| *bench)
    }
}

/// Whether bits by place name a bench. `with_ender`: the word for all means ender chests as well.
pub(super) fn names(has: impl Fn(usize) -> bool, bench: Bench, with_ender: bool) -> bool {
    has(bench as usize) || has(BENCHES.len()) && (bench != Bench::Ender || with_ender)
}

/// The place of each block that is a bench.
pub(super) fn bench_blocks(index: &Index, source: &impl Source) -> Box<[(usize, Bench)]> {
    let benches = BENCHES.iter().flat_map(|(bench, _, _, blocks)| {
        let states = blocks.iter().filter_map(|name| source.block(&full(name)));
        states.filter_map(|state| Some((index.block(state)?, *bench)))
    });
    benches.collect()
}

/// The numbers of all items in their order.
pub(super) fn all(source: &impl Source) -> Box<[u32]> {
    let names = source.names(ITEMS).into_iter();
    let items: BTreeSet<_> = names.filter_map(|name| source.key(&name)).collect();
    items.into_iter().collect()
}

/// Adds the places of the items a name in lower case stands for. Answers whether there are any.
pub(super) fn find(
    index: &Index,
    name: &str,
    source: &impl Source,
    places: &mut BTreeSet<usize>,
) -> bool {
    let mut add = |name: &str| {
        let place = source.key(&full(name)).and_then(|key| index.item(key));
        places.extend(place);
        place.is_some()
    };
    let mut add_all = |names: &[String]| names.iter().fold(false, |found, name| add(name) | found);
    if let Some(tag) = name.strip_prefix('#') {
        return add_all(&source.tag(ITEMS, &full(tag)).unwrap_or_default());
    }
    add_all(&[name.to_owned()]) || add_all(&old::today(name))
}

/// The same for what is disabled, where one word means all spears.
pub(super) fn find_disabled(
    index: &Index,
    name: &str,
    source: &impl Source,
    places: &mut BTreeSet<usize>,
) -> bool {
    if !name.eq_ignore_ascii_case(SPEARS) {
        return find(index, name, source, places);
    }
    let names = source.names(ITEMS);
    let spears = names.iter().filter(|name| name.ends_with("_spear"));
    spears.fold(false, |found, name| {
        find(index, name, source, places) | found
    })
}

/// The same for benches.
pub(super) fn find_bench(name: &str, places: &mut BTreeSet<usize>) -> bool {
    let name = name.strip_prefix(NAMESPACE).unwrap_or(name);
    let place = if name.eq_ignore_ascii_case(ALL) {
        Some(BENCHES.len())
    } else {
        let mut all = BENCHES.iter();
        all.position(|(_, word, ..)| word.eq_ignore_ascii_case(name))
    };
    places.extend(place);
    place.is_some()
}
