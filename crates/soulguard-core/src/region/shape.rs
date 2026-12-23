//! Which blocks belong to a region.

use std::sync::Arc;

use soulkit::polygon::{Polygon, Row};
use soulkit::pos::{BlockBox, BlockPos};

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
}

#[cfg(test)]
mod tests {
    use super::*;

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
