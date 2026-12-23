//! Which blocks belong to a region.

use std::sync::Arc;

use soulkit::polygon::{Polygon, Row};
use soulkit::pos::{BlockBox, BlockPos};
use soulkit::selection::{Area, Selection};

/// The shape of a region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A box, both corners included.
    Box(BlockBox),
    /// A polygon between two heights.
    Prism(Arc<Prism>),
    /// No place: a template for other regions, or the region for the whole world.
    Nowhere,
}

/// A polygon on the ground plan with its lowest and highest block. The blocks of the outline
/// belong to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prism {
    outline: Polygon,
    min_y: i32,
    max_y: i32,
}

impl Prism {
    /// The prism between two heights, given in any order; both belong to it.
    pub fn new(outline: Polygon, a: i32, b: i32) -> Self {
        Self {
            outline,
            min_y: a.min(b),
            max_y: a.max(b),
        }
    }

    /// The ground plan.
    pub const fn outline(&self) -> &Polygon {
        &self.outline
    }

    /// The lowest and the highest block.
    pub const fn heights(&self) -> [i32; 2] {
        [self.min_y, self.max_y]
    }

    /// The box around it.
    pub fn bounds(&self) -> BlockBox {
        let ([min_x, min_z], [max_x, max_z]) = (self.outline.min(), self.outline.max());
        BlockBox::new(
            BlockPos::new(min_x, self.min_y, min_z),
            BlockPos::new(max_x, self.max_y, max_z),
        )
    }

    /// Whether the block belongs to it.
    pub fn contains(&self, at: BlockPos) -> bool {
        (self.min_y..=self.max_y).contains(&at.y) && self.outline.contains(at.x, at.z)
    }
}

impl Shape {
    /// The shape as other plugins read it, in the world with this id at the server; `None`
    /// without a place.
    pub fn selection(&self, world: &str) -> Option<Selection> {
        let area = match self {
            Self::Box(area) => Area::Cuboid([area.min(), area.max()]),
            Self::Prism(prism) => Area::Polygon {
                heights: prism.heights(),
                corners: prism.outline().corners().to_vec(),
            },
            Self::Nowhere => return None,
        };
        Some(Selection::Area {
            world: world.to_owned(),
            area,
        })
    }

    /// The box around it; `None` without a place.
    pub fn bounds(&self) -> Option<BlockBox> {
        match self {
            Self::Box(area) => Some(*area),
            Self::Prism(prism) => Some(prism.bounds()),
            Self::Nowhere => None,
        }
    }

    /// Whether the block belongs to it.
    pub fn contains(&self, at: BlockPos) -> bool {
        match self {
            Self::Box(area) => area.contains(at),
            Self::Prism(prism) => prism.contains(at),
            Self::Nowhere => false,
        }
    }

    /// Whether it has a block in common with a box. For a prism this goes through the rows of
    /// both, so it is nothing for hot paths.
    pub fn meets(&self, area: &BlockBox) -> bool {
        let Some(common) = self.bounds().and_then(|bounds| bounds.intersection(area)) else {
            return false;
        };
        let Self::Prism(prism) = self else {
            return true;
        };
        let (min, max) = (i64::from(common.min().x), i64::from(common.max().x));
        let mut row = Row::default();
        (common.min().z..=common.max().z).any(|z| {
            let spans = prism.outline.row(z, &mut row);
            spans.iter().any(|&[from, to]| from <= max && min <= to)
        })
    }

    /// Whether the two have a block in common. Like [`Self::meets`], nothing for hot paths.
    pub fn overlaps(&self, other: &Self) -> bool {
        let (Self::Prism(one), Self::Prism(two)) = (self, other) else {
            let (shape, area) = match self {
                Self::Box(area) => (other, Some(*area)),
                _ => (self, other.bounds()),
            };
            return area.is_some_and(|area| shape.meets(&area));
        };
        let Some(common) = one.bounds().intersection(&two.bounds()) else {
            return false;
        };
        let (mut row, mut other_row) = (Row::default(), Row::default());
        (common.min().z..=common.max().z).any(|z| {
            let spans = one.outline.row(z, &mut row);
            let others = two.outline.row(z, &mut other_row);
            let meets = |&[from, to]: &[i64; 2]| others.iter().any(|&[a, b]| a <= to && from <= b);
            spans.iter().any(meets)
        })
    }

    /// Whether it has more blocks than this. Stops counting there, so a small limit takes no time
    /// for the largest shape.
    pub fn is_larger_than(&self, blocks: u64) -> bool {
        match self {
            Self::Box(area) => area.volume() > blocks,
            Self::Prism(prism) => {
                let [_, height, _] = prism.bounds().size().map(u64::from);
                let mut row = Row::default();
                let mut count = 0_u64;
                (prism.outline.min()[1]..=prism.outline.max()[1]).any(|z| {
                    for [from, to] in prism.outline.row(z, &mut row) {
                        count = count.saturating_add((to - from + 1).unsigned_abs());
                    }
                    count.saturating_mul(height) > blocks
                })
            }
            Self::Nowhere => false,
        }
    }

    /// The same shape between two other heights.
    #[must_use]
    pub fn between(&self, low: i32, high: i32) -> Self {
        match self {
            Self::Box(area) => {
                let (min, max) = (area.min(), area.max());
                Self::Box(BlockBox::new(
                    BlockPos::new(min.x, low, min.z),
                    BlockPos::new(max.x, high, max.z),
                ))
            }
            Self::Prism(prism) => {
                Self::Prism(Arc::new(Prism::new(prism.outline.clone(), low, high)))
            }
            Self::Nowhere => Self::Nowhere,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prism(corners: &[[i32; 2]], low: i32, high: i32) -> Shape {
        let outline = Polygon::new(corners).unwrap();
        Shape::Prism(Arc::new(Prism::new(outline, low, high)))
    }

    #[test]
    fn polygons_are_compared_block_by_block() {
        let low = prism(&[[0, 0], [8, 0], [0, 8]], 60, 70);
        // Their boxes overlap, their blocks do not.
        let high = prism(&[[8, 8], [8, 1], [1, 8]], 60, 70);
        assert!(!low.overlaps(&high) && !high.overlaps(&low));
        assert!(low.overlaps(&prism(&[[8, 8], [8, 0], [0, 8]], 70, 80)));
        assert!(!low.overlaps(&prism(&[[8, 8], [8, 0], [0, 8]], 71, 80)));
        let corner = BlockPos::new(5, 65, 5);
        let corner = Shape::Box(BlockBox::new(corner, corner));
        assert!(!low.overlaps(&corner) && !corner.overlaps(&low) && corner.overlaps(&high));
        assert!(!low.overlaps(&Shape::Nowhere) && !Shape::Nowhere.overlaps(&corner));
    }

    #[test]
    fn blocks_are_counted_up_to_a_limit() {
        // 9 + 8 + ... + 1 columns with 11 blocks each.
        let shape = prism(&[[0, 0], [8, 0], [0, 8]], 60, 70);
        assert!(shape.is_larger_than(494) && !shape.is_larger_than(495));
        let edge = 30_000_000;
        let huge = [[-edge, -edge], [edge, -edge], [edge, edge]];
        assert!(prism(&huge, -64, 319).is_larger_than(30_000));
        let flat = shape.between(0, 0);
        assert!(flat.is_larger_than(44) && !flat.is_larger_than(45));
    }

    #[test]
    fn a_prism_ends_at_its_heights_and_its_outline() {
        let outline = Polygon::new(&[[0, 0], [8, 0], [0, 8]]).unwrap();
        let shape = Shape::Prism(Arc::new(Prism::new(outline, 70, 60)));
        let contains = |x, y, z| shape.contains(BlockPos::new(x, y, z));
        assert!(contains(4, 60, 4) && contains(0, 70, 0));
        assert!(!contains(5, 60, 4) && !contains(4, 59, 4) && !contains(4, 71, 4));
        let around = BlockBox::new(BlockPos::new(0, 60, 0), BlockPos::new(8, 70, 8));
        assert_eq!(shape.bounds(), Some(around));
        assert_eq!(Shape::Nowhere.bounds(), None);

        let corner = BlockPos::new(8, 65, 8);
        assert!(!shape.meets(&BlockBox::new(corner, corner.offset([-3, 0, -3]))));
        assert!(shape.meets(&BlockBox::new(corner, corner.offset([-4, 0, -4]))));
    }
}
