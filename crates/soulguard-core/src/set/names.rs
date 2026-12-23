//! Finding a region by its name.

use std::sync::Arc;

use crate::region::RegionId;

/// So many parts; a change copies one of them.
const PARTS: usize = 1024;

/// The numbers of all regions by the hash of their name. Whether a name really is the one
/// looked for, only the region says.
#[derive(Clone, Debug, Default)]
pub(super) struct Names(Arc<[Part]>);

/// The hash of each name with the number of its region.
type Part = Arc<[(u32, u32)]>;

/// The part of a name and what stands for it there.
#[allow(clippy::cast_possible_truncation, reason = "the lower half is meant")]
fn place(id: &RegionId) -> (usize, u32) {
    let hash = id.as_str().bytes().fold(0xcbf2_9ce4_8422_2325, |hash, c| {
        (hash ^ u64::from(c.to_ascii_lowercase())).wrapping_mul(0x0100_0000_01b3)
    });
    let hash = (hash ^ hash >> 32).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    ((hash >> 54) as usize % PARTS, hash as u32)
}

impl Names {
    /// The table of these names with their numbers.
    pub(super) fn of<'a>(names: impl Iterator<Item = (&'a RegionId, u32)>) -> Self {
        let mut parts = vec![Vec::new(); PARTS];
        let mut is_empty = true;
        for (id, number) in names {
            let (part, hash) = place(id);
            parts[part].push((hash, number));
            is_empty = false;
        }
        if is_empty {
            return Self::default();
        }
        Self(parts.into_iter().map(Part::from).collect())
    }

    /// The numbers that can belong to this name.
    pub(super) fn find(&self, id: &RegionId) -> impl Iterator<Item = u32> {
        let (part, hash) = place(id);
        let entries = self.0.get(part).map_or(&[][..], |part| part);
        let hits = entries.iter().filter(move |entry| entry.0 == hash);
        hits.map(|entry| entry.1)
    }

    pub(super) fn insert(&mut self, id: &RegionId, number: u32) {
        self.edit(id, |entries, hash| entries.push((hash, number)));
    }

    pub(super) fn remove(&mut self, id: &RegionId, number: u32) {
        self.edit(id, |entries, _| entries.retain(|entry| entry.1 != number));
    }

    fn edit(&mut self, id: &RegionId, change: impl FnOnce(&mut Vec<(u32, u32)>, u32)) {
        if self.0.is_empty() {
            self.0 = vec![Part::default(); PARTS].into();
        }
        let (part, hash) = place(id);
        let part = &mut Arc::make_mut(&mut self.0)[part];
        let mut entries = part.to_vec();
        change(&mut entries, hash);
        *part = entries.into();
    }
}
