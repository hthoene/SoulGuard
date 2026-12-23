//! What is different between two states of a world's regions.

use std::sync::Arc;

use super::{RegionNo, RegionSet};
use crate::region::RegionId;

/// What has become of a region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// It is new.
    Made(RegionNo),
    /// Something about it is different. The number is that in the new state.
    Changed(RegionNo),
    /// It is gone. The number is that in the old state.
    Removed(RegionNo),
}

impl RegionSet {
    /// What is different in `new`, the state after some changes to this one; `None` if that is
    /// more than `most` regions. What both share is not looked at.
    pub fn changes(&self, new: &Self, most: usize) -> Option<Vec<Change>> {
        let mut changes = Vec::new();
        if self.is_same(new) {
            return Some(changes);
        }
        for block in 0..self.blocks.len().max(new.blocks.len()) {
            let (old, now) = (self.blocks.get(block), new.blocks.get(block));
            if let (Some(old), Some(now)) = (old, now)
                && Arc::ptr_eq(old, now)
            {
                continue;
            }
            for place in 0..super::regions::BLOCK {
                let number = RegionNo::at(block, place);
                match (self.node(number), new.node(number)) {
                    (None, None) => {}
                    (Some(old), Some(now)) if old.region.id == now.region.id => {
                        let parents = (self.parent_id(number), new.parent_id(number));
                        if old.region != now.region || parents.0 != parents.1 {
                            changes.push(Change::Changed(number));
                        }
                    }
                    (old, now) => {
                        changes.extend(old.map(|_| Change::Removed(number)));
                        changes.extend(now.map(|_| Change::Made(number)));
                    }
                }
                if changes.len() > most {
                    return None;
                }
            }
        }
        Some(changes)
    }

    fn parent_id(&self, number: RegionNo) -> Option<&RegionId> {
        self.parent(number)
            .and_then(|parent| self.get(parent))
            .map(|parent| &parent.id)
    }
}

#[cfg(test)]
mod tests {
    use soulkit::pos::{BlockBox, BlockPos};

    use super::*;
    use crate::region::{Region, Shape};
    use crate::set::Children;

    #[test]
    fn only_what_is_different_is_named() {
        let id = |number: i32| RegionId::parse(&format!("r{number}")).unwrap();
        let region = |number: i32| {
            let at = BlockPos::new(number * 10, 0, 0);
            Region::new(id(number), Shape::Box(BlockBox::new(at, at)))
        };
        let mut old = RegionSet::default();
        for number in 0..200 {
            old.insert(region(number)).unwrap();
        }
        let mut new = old.clone();
        assert_eq!(old.changes(&new, 0), Some(Vec::new()));
        let find = |set: &RegionSet, number| set.find(&id(number)).unwrap();
        let (first, last, gone) = (find(&old, 0), find(&old, 199), find(&old, 100));
        new.change(first, |region| region.priority = 5).unwrap();
        new.set_parent(last, Some(first)).unwrap();
        new.remove(gone, Children::Refuse).unwrap();
        let made = new.insert(region(500)).unwrap();
        let mut changes = old.changes(&new, 4).unwrap();
        changes.sort_by_key(|change| format!("{change:?}"));
        let expected = [
            Change::Changed(first),
            Change::Changed(last),
            Change::Made(made),
            Change::Removed(gone),
        ];
        assert_eq!(changes, expected);
        assert_eq!(old.changes(&new, 3), None);
    }
}
