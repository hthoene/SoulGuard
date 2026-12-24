//! Which chunks stay loaded because of the flag `chunk-unload`.
//!
//! The flag is about the place, not about anybody in it: the chunks of each region where it is
//! `deny`, by itself or by a parent, count. A world keeps only so many. The regions with the
//! highest priority come first, equal ones by their names, and one that does not fit is left out
//! as a whole. So the same regions always give the same chunks, whatever was changed before.

use std::cmp::Reverse;
use std::collections::HashSet;

use soulkit::polygon::Row;
use soulkit::pos::ChunkPos;

use crate::flag::{CHUNK_UNLOAD, State};
use crate::region::{Region, RegionId, Shape};
use crate::set::RegionSet;

/// Chunks a world keeps at most, even without a limit in the settings.
pub const MOST: u32 = 1_000_000;

/// The first chunk behind the end of every world, in each direction.
const END: i32 = 1_875_000;

/// The chunks of a world that stay loaded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// The chunks, each once however many regions want it.
    pub chunks: HashSet<ChunkPos>,
    /// The regions that would go beyond the limit, the most important one first.
    pub refused: Vec<Refused>,
    /// Whether the flag is set for the whole world, where it does nothing.
    pub is_global: bool,
}

/// A region whose chunks are not kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// Its name.
    pub id: RegionId,
    /// The chunks of the box around it.
    pub chunks: u64,
}

impl Kept {
    /// What these regions keep if a world may keep this many chunks; 0 for as many as possible.
    /// Looks at each region, so it is nothing for hot paths.
    pub fn of(regions: &RegionSet, most: u32) -> Self {
        let mut kept = Self::default();
        if !regions.used().has(CHUNK_UNLOAD) {
            return kept;
        }
        let global = regions.global().and_then(|global| regions.get(global));
        kept.is_global = global.is_some_and(is_denied);
        let mut wanted: Vec<_> = regions
            .iter()
            .filter(|(number, region)| {
                let mut line = regions.line(*number).map(|(_, region)| region);
                region.shape != Shape::Nowhere
                    && line
                        .find(|region| region.flags.has(CHUNK_UNLOAD))
                        .is_some_and(is_denied)
            })
            .map(|(_, region)| region)
            .collect();
        wanted.sort_unstable_by_key(|region| (Reverse(region.priority), &region.id));
        let most = limit(most) as usize;
        let mut new = Vec::new();
        for region in wanted {
            let room = most - kept.chunks.len();
            new.clear();
            let fits = each_chunk(&region.shape, |chunk| {
                if !kept.chunks.contains(&chunk) {
                    new.push(chunk);
                }
                new.len() <= room
            });
            if fits {
                kept.chunks.extend(&new);
            } else {
                let (id, chunks) = (region.id.clone(), around(&region.shape));
                kept.refused.push(Refused { id, chunks });
            }
        }
        kept
    }
}

/// How many chunks a world may keep with this setting.
pub fn limit(most: u32) -> u32 {
    if most == 0 { MOST } else { most.min(MOST) }
}

/// How many chunks a region lies in. For one that is kept: a larger one takes its time.
pub fn count(shape: &Shape) -> usize {
    let mut count = 0;
    each_chunk(shape, |_| {
        count += 1;
        true
    });
    count
}

fn is_denied(region: &Region) -> bool {
    region.flags.state(CHUNK_UNLOAD) == Some(State::Deny)
}

/// The first and last chunk of a shape in both directions, as far as there is a world.
fn bounds(shape: &Shape) -> Option<[[i32; 2]; 2]> {
    let area = shape.bounds()?;
    let within = |from: i32, to: i32| {
        let (from, to) = ((from >> 4).max(1 - END), (to >> 4).min(END - 1));
        (from <= to).then_some([from, to])
    };
    let (min, max) = (area.min(), area.max());
    Some([within(min.x, max.x)?, within(min.z, max.z)?])
}

/// The chunks of the box around a shape.
fn around(shape: &Shape) -> u64 {
    let sides = bounds(shape).unwrap_or([[0, -1]; 2]);
    let [x, z] = sides.map(|[from, to]| u64::from((to + 1).abs_diff(from)));
    x * z
}

/// Calls `found` for each chunk a shape has a block in, once each, until it says `false`. Answers
/// whether it has seen all of them.
fn each_chunk(shape: &Shape, mut found: impl FnMut(ChunkPos) -> bool) -> bool {
    let Some([[min_x, max_x], [min_z, max_z]]) = bounds(shape) else {
        return true;
    };
    let mut row = Row::default();
    let mut spans: Vec<[i32; 2]> = Vec::new();
    for z in min_z..=max_z {
        spans.clear();
        if let Shape::Prism(prism) = shape {
            for block in z * 16..z * 16 + 16 {
                let pieces = prism.outline().row(block, &mut row).iter();
                spans.extend(pieces.map(|piece| {
                    let [from, to] = piece.map(|x| x.div_euclid(16));
                    let [min, max] = [min_x, max_x].map(i64::from);
                    #[allow(clippy::cast_possible_truncation, reason = "between two i32")]
                    [from.max(min) as i32, to.min(max) as i32]
                }));
            }
            spans.sort_unstable();
        } else {
            spans.push([min_x, max_x]);
        }
        let mut next = min_x;
        for &[from, to] in &spans {
            for x in from.max(next)..=to {
                if !found(ChunkPos { x, z }) {
                    return false;
                }
            }
            next = next.max(to + 1);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulkit::polygon::Polygon;
    use soulkit::pos::{BlockBox, BlockPos};
    use soulkit::testing::Rng;

    use super::*;
    use crate::flag::Value;
    use crate::region::Prism;
    use crate::set::RegionNo;

    fn id(name: &str) -> RegionId {
        RegionId::parse(name).unwrap()
    }

    /// A box over these chunks in a row.
    fn chunks(from: i32, to: i32) -> Shape {
        let corner = |x: i32| BlockPos::new(x, 0, 0);
        Shape::Box(BlockBox::new(corner(from * 16 + 15), corner(to * 16)))
    }

    fn add(regions: &mut RegionSet, name: &str, shape: Shape, state: Option<State>) -> RegionNo {
        let mut region = Region::new(id(name), shape);
        if let Some(state) = state {
            assert!(region.flags.set(CHUNK_UNLOAD, Value::State(state)));
        }
        regions.insert(region).unwrap()
    }

    /// The kept chunks of the row, and who is left out.
    fn kept(regions: &RegionSet, most: u32) -> (Vec<i32>, Vec<String>) {
        let kept = Kept::of(regions, most);
        let mut row: Vec<_> = kept.chunks.iter().map(|chunk| chunk.x).collect();
        row.sort_unstable();
        let refused = kept.refused.iter();
        let refused = refused.map(|one| format!("{} {}", one.id, one.chunks));
        (row, refused.collect())
    }

    #[test]
    fn a_region_that_does_not_fit_is_left_out_as_a_whole() {
        let deny = Some(State::Deny);
        let mut regions = RegionSet::default();
        assert_eq!(kept(&regions, 5), (vec![], vec![]));
        add(&mut regions, "b", chunks(-1, 1), deny);
        let last = add(&mut regions, "c", chunks(1, 4), deny);
        add(&mut regions, "d", chunks(8, 8), deny);
        add(&mut regions, "e", chunks(20, 29), None);
        let one = |name: &str| vec![name.to_owned()];
        assert_eq!(kept(&regions, 0), (vec![-1, 0, 1, 2, 3, 4, 8], vec![]));
        assert_eq!(kept(&regions, 7).1, [""; 0]);
        assert_eq!(kept(&regions, 6), (vec![-1, 0, 1, 2, 3, 4], one("d 1")));
        // A smaller one behind it still fits.
        assert_eq!(kept(&regions, 5), (vec![-1, 0, 1, 8], one("c 4")));
        regions.change(last, |region| region.priority = 1).unwrap();
        assert_eq!(kept(&regions, 5), (vec![1, 2, 3, 4, 8], one("b 3")));
    }

    #[test]
    fn children_keep_their_chunks_unless_they_say_otherwise() {
        let mut regions = RegionSet::default();
        let template = add(&mut regions, "shape", Shape::Nowhere, Some(State::Deny));
        let child = add(&mut regions, "child", chunks(0, 1), None);
        let other = add(&mut regions, "other", chunks(5, 5), Some(State::Allow));
        for region in [child, other] {
            regions.set_parent(region, Some(template)).unwrap();
        }
        assert_eq!(kept(&regions, 9), (vec![0, 1], vec![]));
        assert!(!Kept::of(&regions, 9).is_global);
        add(
            &mut regions,
            "__global__",
            Shape::Nowhere,
            Some(State::Deny),
        );
        assert_eq!(kept(&regions, 9), (vec![0, 1], vec![]));
        assert!(Kept::of(&regions, 9).is_global);
    }

    #[test]
    fn the_largest_region_ends_with_the_world() {
        let corner = |n| BlockPos::new(n, 0, n);
        let all = Shape::Box(BlockBox::new(corner(i32::MIN), corner(i32::MAX)));
        assert_eq!(around(&all), 3_749_999 * 3_749_999);
        assert_eq!(around(&chunks(2_000_000, 2_000_001)), 0);
        assert_eq!(count(&chunks(2_000_000, 2_000_001)), 0);
        let mut regions = RegionSet::default();
        add(&mut regions, "all", all, Some(State::Deny));
        let edge = 30_000_000;
        let outline = Polygon::new(&[[-edge, -edge], [edge, -edge], [0, edge]]).unwrap();
        let prism = Shape::Prism(Arc::new(Prism::new(outline, 0, 0)));
        add(&mut regions, "prism", prism, Some(State::Deny));
        let kept = Kept::of(&regions, 0);
        assert_eq!((kept.chunks.len(), kept.refused.len()), (0, 2));
    }

    #[test]
    fn a_polygon_keeps_just_the_chunks_it_has_blocks_in() {
        let mut random = Rng::new(7);
        for _ in 0..300 {
            let mut at = || random.below(120).cast_signed() - 60;
            let corners: Vec<_> = (0..6).map(|_| [at(), at()]).collect();
            let Some(outline) = Polygon::new(&corners) else {
                continue;
            };
            let shape = Shape::Prism(Arc::new(Prism::new(outline, 0, 0)));
            let mut expected = HashSet::new();
            for x in -64..64 {
                for z in -64..64 {
                    if shape.contains(BlockPos::new(x, 0, z)) {
                        expected.insert(ChunkPos {
                            x: x >> 4,
                            z: z >> 4,
                        });
                    }
                }
            }
            let mut found = HashSet::new();
            assert!(each_chunk(&shape, |chunk| {
                assert!(found.insert(chunk));
                true
            }));
            assert_eq!(found, expected, "{corners:?}");
            assert_eq!(count(&shape), expected.len());
        }
    }
}
