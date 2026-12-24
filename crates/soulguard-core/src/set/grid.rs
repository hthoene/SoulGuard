//! Finding the regions at a place, however many there are.
//!
//! The world is divided into cells of several sizes: 16, 64, 256 … blocks. A region stands in the
//! cells of the smallest size that is at least as wide as itself, so in at most four. A question
//! looks into one cell for each size that is in use. Height plays no part.
//!
//! The cells lie in a hash table, which is cut into parts so that a change copies little. A cell
//! is not marked with its place: whether a region found there is wanted, its box tells.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use soulkit::pos::{BlockBox, BlockPos};

/// Sizes of cells: 16 blocks and each four times as wide as the one before. The last one is wide
/// enough for any region.
const LEVELS: usize = 15;
const PARTS: usize = 1024;
/// Set in an entry's number if the region does not fill its box.
const PARTLY: u32 = 1 << 31;
const BUCKETS_PER_ROW: usize = 4;

/// The grid. Without entries it needs no memory.
#[derive(Clone, Debug, Default)]
pub(super) struct Grid {
    parts: Arc<[Part]>,
    /// The levels in use, as bits.
    levels: u32,
    /// Regions of each level.
    count: [u32; LEVELS],
}

/// A piece of the hash table in one block of memory: first rows with the begin and end of four
/// buckets each, then the entries, sorted by bucket.
#[derive(Clone, Debug, Default)]
struct Part {
    rows: Arc<[Row]>,
    /// Number of buckets less one.
    mask: usize,
}

type Row = [i32; 8];

/// A region as it stands in a cell: everything needed to say whether it lies at a place, without
/// looking at the region.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Entry(Row);

impl Entry {
    /// A region with this number and box. `is_partly`: it does not fill the box.
    pub(super) const fn new(area: &BlockBox, number: u32, is_partly: bool, priority: i32) -> Self {
        let (min, max) = (area.min(), area.max());
        let number = if is_partly { number | PARTLY } else { number };
        Self([
            min.x,
            min.y,
            min.z,
            max.x,
            max.y,
            max.z,
            number.cast_signed(),
            priority,
        ])
    }

    /// The region's number.
    #[inline]
    pub(crate) const fn number(&self) -> u32 {
        self.0[6].cast_unsigned() & !PARTLY
    }

    /// Whether the region does not fill its box.
    #[inline]
    pub(crate) const fn is_partly(&self) -> bool {
        self.0[6] < 0
    }

    #[inline]
    pub(crate) const fn priority(&self) -> i32 {
        self.0[7]
    }

    /// Where the box begins and ends along x, y or z, which are 0, 1 and 2.
    #[inline]
    pub(crate) const fn along(&self, axis: usize) -> [i32; 2] {
        [self.0[axis], self.0[axis + 3]]
    }

    /// Whether the block lies in the box.
    #[inline]
    pub(crate) const fn contains(&self, at: BlockPos) -> bool {
        let row = &self.0;
        row[0] <= at.x
            && at.x <= row[3]
            && row[1] <= at.y
            && at.y <= row[4]
            && row[2] <= at.z
            && at.z <= row[5]
    }

    #[inline]
    pub(super) const fn meets(&self, area: &BlockBox) -> bool {
        let (row, min, max) = (&self.0, area.min(), area.max());
        row[0] <= max.x
            && min.x <= row[3]
            && row[1] <= max.y
            && min.y <= row[4]
            && row[2] <= max.z
            && min.z <= row[5]
    }

    #[inline]
    fn level(&self) -> usize {
        let row = &self.0;
        level(row[3].abs_diff(row[0]).max(row[5].abs_diff(row[2])))
    }

    /// The cells the region stands in, at most four.
    fn cells(&self) -> impl Iterator<Item = Cell> + use<> {
        let level = self.level();
        cells(level, [self.0[0], self.0[2]], [self.0[3], self.0[5]])
    }
}

/// The smallest level whose cells are wide enough for two blocks so far apart.
#[inline]
const fn level(distance: u32) -> usize {
    let bits = 32 - distance.leading_zeros();
    bits.saturating_sub(4).div_ceil(2) as usize
}

/// A cell of a level by its coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cell {
    level: usize,
    x: i64,
    z: i64,
}

/// The coordinate of the cell that holds a block's.
#[inline]
const fn cell(level: usize, block: i32) -> i64 {
    block as i64 >> (4 + 2 * level)
}

/// The cells of a level between two corners.
fn cells(level: usize, min: [i32; 2], max: [i32; 2]) -> impl Iterator<Item = Cell> {
    let [min_x, min_z] = min.map(|n| cell(level, n));
    let [max_x, max_z] = max.map(|n| cell(level, n));
    (min_z..=max_z).flat_map(move |z| (min_x..=max_x).map(move |x| Cell { level, x, z }))
}

impl Cell {
    /// The number of its part, and bits for the bucket in it.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "only a mix of the bits is wanted"
    )]
    #[inline]
    const fn place(self) -> (usize, usize) {
        let key = (self.x as u64) << 32 ^ self.z as u64 & 0xffff_ffff ^ (self.level as u64) << 28;
        let mixed = key.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mixed = (mixed ^ mixed >> 32).wrapping_mul(0xd6e8_feb8_6659_fd93);
        ((mixed >> 54) as usize % PARTS, (mixed >> 32) as usize)
    }
}

impl Part {
    /// The part with these entries. Repeated ones count once.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        reason = "a world has at most 100,000 regions with four cells each"
    )]
    fn build(number: usize, mut entries: Vec<Entry>) -> Self {
        entries.sort_unstable_by_key(Entry::number);
        entries.dedup_by_key(|entry| entry.number());
        if entries.is_empty() {
            return Self::default();
        }
        let buckets = entries.len().next_power_of_two().max(BUCKETS_PER_ROW);
        let mask = buckets - 1;
        let mut sorted = Vec::with_capacity(entries.len());
        for entry in entries {
            let places = entry.cells().map(Cell::place);
            let here = places.filter(|place| place.0 == number);
            sorted.extend(here.map(|place| (place.1 & mask, entry)));
        }
        sorted.sort_by_key(|&(bucket, entry)| (bucket, entry.number()));
        sorted.dedup();
        let head = buckets / BUCKETS_PER_ROW;
        let mut rows = vec![Row::default(); head];
        let mut end = head;
        let mut rest = sorted.iter().peekable();
        for bucket in 0..buckets {
            let start = end;
            while rest.next_if(|entry| entry.0 == bucket).is_some() {
                end += 1;
            }
            let column = bucket % BUCKETS_PER_ROW * 2;
            rows[bucket / BUCKETS_PER_ROW][column] = start as i32;
            rows[bucket / BUCKETS_PER_ROW][column + 1] = end as i32;
        }
        rows.extend(sorted.iter().map(|(_, entry)| entry.0));
        Self {
            rows: rows.into(),
            mask,
        }
    }

    /// All entries; one that stands in several cells comes several times.
    fn entries(&self) -> impl Iterator<Item = Entry> {
        let head = if self.rows.is_empty() {
            0
        } else {
            (self.mask + 1) / BUCKETS_PER_ROW
        };
        self.rows.iter().skip(head).copied().map(Entry)
    }

    /// The entries of a bucket.
    #[allow(clippy::cast_sign_loss, reason = "written by `build` from a `usize`")]
    #[inline]
    fn bucket(&self, bits: usize) -> &[Row] {
        let bucket = bits & self.mask;
        let Some(row) = self.rows.get(bucket / BUCKETS_PER_ROW) else {
            return &[];
        };
        let column = bucket % BUCKETS_PER_ROW * 2;
        let (start, end) = (row[column], row[column + 1]);
        self.rows.get(start as usize..end as usize).unwrap_or(&[])
    }
}

impl Grid {
    /// The grid of many regions at once.
    pub(super) fn of(entries: impl Iterator<Item = Entry>) -> Self {
        let mut parts = vec![Vec::new(); PARTS];
        let mut grid = Self::default();
        for entry in entries {
            grid.count(entry.level(), 1);
            for cell in entry.cells() {
                parts[cell.place().0].push(entry);
            }
        }
        if !grid.is_empty() {
            let parts = parts.into_iter().enumerate();
            grid.parts = parts
                .map(|(at, entries)| Part::build(at, entries))
                .collect();
        }
        grid
    }

    #[inline]
    pub(super) const fn is_empty(&self) -> bool {
        self.levels == 0
    }

    pub(super) fn insert(&mut self, entry: Entry) {
        self.edit(entry, |entries| entries.push(entry));
        self.count(entry.level(), 1);
    }

    pub(super) fn remove(&mut self, entry: Entry) {
        self.edit(entry, |entries| {
            entries.retain(|other| other.number() != entry.number());
        });
        self.count(entry.level(), -1);
    }

    /// Takes out and puts in many at once: each part they touch is built only once.
    pub(super) fn replace(&mut self, old: &[Entry], new: &[Entry]) {
        if self.parts.is_empty() {
            self.parts = vec![Part::default(); PARTS].into();
        }
        let mut touched: BTreeMap<usize, [Vec<Entry>; 2]> = BTreeMap::new();
        for (side, (entries, change)) in [(old, -1), (new, 1)].into_iter().enumerate() {
            for entry in entries {
                self.count(entry.level(), change);
                for cell in entry.cells() {
                    touched.entry(cell.place().0).or_default()[side].push(*entry);
                }
            }
        }
        let parts = Arc::make_mut(&mut self.parts);
        for (number, [old, new]) in touched {
            let old: HashSet<u32> = old.iter().map(Entry::number).collect();
            let kept = parts[number].entries();
            let kept = kept.filter(|entry| !old.contains(&entry.number()));
            parts[number] = Part::build(number, kept.chain(new).collect());
        }
    }

    /// Changes the parts in which the entry stands.
    fn edit(&mut self, entry: Entry, change: impl Fn(&mut Vec<Entry>)) {
        if self.parts.is_empty() {
            self.parts = vec![Part::default(); PARTS].into();
        }
        let parts = Arc::make_mut(&mut self.parts);
        let mut touched: Vec<usize> = entry.cells().map(|cell| cell.place().0).collect();
        touched.sort_unstable();
        touched.dedup();
        for number in touched {
            let mut entries: Vec<Entry> = parts[number].entries().collect();
            change(&mut entries);
            parts[number] = Part::build(number, entries);
        }
    }

    /// The levels in use.
    #[inline]
    fn levels(&self) -> impl Iterator<Item = usize> + use<> {
        let mut rest = self.levels;
        std::iter::from_fn(move || {
            let level = rest.trailing_zeros() as usize;
            rest &= rest.wrapping_sub(1);
            (level < LEVELS).then_some(level)
        })
    }

    /// Notes that a level has a region more or less.
    fn count(&mut self, level: usize, change: i32) {
        let count = &mut self.count[level];
        *count = count.saturating_add_signed(change);
        let bit = 1 << level;
        self.levels = if *count > 0 {
            self.levels | bit
        } else {
            self.levels & !bit
        };
    }

    #[inline]
    fn cell(&self, cell: Cell) -> &[Row] {
        let (part, bits) = cell.place();
        self.parts.get(part).map_or(&[], |part| part.bucket(bits))
    }

    /// Each region whose box holds the block, once.
    #[inline]
    pub(super) fn at(&self, at: BlockPos, mut found: impl FnMut(Entry)) {
        for level in self.levels() {
            let cell = Cell {
                level,
                x: cell(level, at.x),
                z: cell(level, at.z),
            };
            for entry in self.cell(cell) {
                let entry = Entry(*entry);
                // Cells of two levels can share a bucket.
                if entry.contains(at) && entry.level() == level {
                    found(entry);
                }
            }
        }
    }

    /// Each region whose box meets this one, once.
    #[inline]
    pub(super) fn near(&self, area: &BlockBox, mut found: impl FnMut(Entry)) {
        let (min, max) = (area.min(), area.max());
        for level in self.levels() {
            for here in cells(level, [min.x, min.z], [max.x, max.z]) {
                for entry in self.cell(here) {
                    let entry = Entry(*entry);
                    // Of all cells both boxes share, the one with the first common block counts.
                    if entry.meets(area)
                        && entry.level() == level
                        && here.x == cell(level, entry.0[0].max(min.x))
                        && here.z == cell(level, entry.0[2].max(min.z))
                    {
                        found(entry);
                    }
                }
            }
        }
    }

    /// How many cells `near` would look into.
    #[inline]
    pub(super) fn cost(&self, area: &BlockBox) -> u64 {
        let (min, max) = (area.min(), area.max());
        let along = |level, a, b| cell(level, a).abs_diff(cell(level, b)) + 1;
        self.levels()
            .map(|level| along(level, min.x, max.x).saturating_mul(along(level, min.z, max.z)))
            .fold(0, u64::saturating_add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_stands_in_the_smallest_cells_wide_enough() {
        let levels = [0, 15, 16, 63, 64, u32::MAX].map(level);
        assert_eq!(levels, [0, 0, 1, 1, 2, 14]);
    }

    #[test]
    fn the_widest_region_is_found_everywhere() {
        let (low, high) = (i32::MIN, i32::MAX);
        let all = BlockBox::new(
            BlockPos::new(low, low, low),
            BlockPos::new(high, high, high),
        );
        let mut grid = Grid::default();
        grid.insert(Entry::new(&all, 7, false, 0));
        for x in [low, -1, 0, high] {
            let mut found = Vec::new();
            grid.at(BlockPos::new(x, 0, -x.saturating_add(1)), |entry| {
                found.push(entry.number());
            });
            assert_eq!(found, [7]);
        }
        let mut count = 0;
        grid.near(&all, |_| count += 1);
        assert_eq!(count, 1);
        grid.remove(Entry::new(&all, 7, false, 0));
        assert_eq!(grid.count, [0; LEVELS]);
    }
}
