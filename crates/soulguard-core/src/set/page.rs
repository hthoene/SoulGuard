//! The regions of a world in the order of the alphabet, some at a time.

use std::collections::BinaryHeap;

use super::{RegionNo, RegionSet};
use crate::region::{Region, RegionId};

impl RegionSet {
    /// The next `count` regions behind this name that are `wanted`, by the alphabet. Nothing is
    /// kept from one part to the next, so regions can come and go meanwhile, that with this name
    /// as well. Looks at every region, or at those in `among`.
    pub fn next_by_name<'a>(
        &'a self,
        after: Option<&RegionId>,
        count: usize,
        among: Option<&[RegionNo]>,
        wanted: impl Fn(RegionNo, &Region) -> bool,
    ) -> Vec<RegionNo> {
        // The last one of those found is on top and goes when an earlier one comes.
        let mut first: BinaryHeap<(&RegionId, RegionNo)> = BinaryHeap::new();
        let mut look = |number: RegionNo, region: &'a Region| {
            let id = &region.id;
            let is_behind = after.is_none_or(|after| id > after);
            let is_full = first.len() >= count;
            let is_late = is_full && first.peek().is_none_or(|(last, _)| id > *last);
            if !is_behind || is_late || !wanted(number, region) {
                return;
            }
            if is_full {
                first.pop();
            }
            first.push((id, number));
        };
        match among {
            Some(among) => {
                for &number in among {
                    if let Some(region) = self.get(number) {
                        look(number, region);
                    }
                }
            }
            None => self
                .iter()
                .for_each(|(number, region)| look(number, region)),
        }
        let sorted = first.into_sorted_vec().into_iter();
        sorted.map(|(_, number)| number).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::region::Shape;
    use crate::set::Children;

    #[test]
    fn parts_have_no_gap_and_no_repetition_while_regions_come_and_go() {
        let id = |number: usize| RegionId::parse(&format!("Region-{number:03}")).unwrap();
        let mut set = RegionSet::default();
        // Not in the order of the alphabet.
        for number in 0..250 {
            let region = Region::new(id(number * 7 % 250), Shape::Nowhere);
            set.insert(region).unwrap();
        }
        let mut found = Vec::new();
        let mut after: Option<RegionId> = None;
        loop {
            let part = set.next_by_name(after.as_ref(), 40, None, |_, _| true);
            let names = part
                .iter()
                .map(|&number| set.get(number).unwrap().id.clone());
            let names: Vec<_> = names.collect();
            let Some(last) = names.last().cloned() else {
                break;
            };
            found.extend(names);
            // The one the next part begins behind, and one that was told already come and go.
            set.remove(set.find(&last).unwrap(), Children::Refuse)
                .unwrap();
            let early = RegionId::parse(&format!("a-{}", found.len())).unwrap();
            set.insert(Region::new(early, Shape::Nowhere)).unwrap();
            after = Some(last);
        }
        assert_eq!(found, (0..250).map(id).collect::<Vec<_>>());

        let some = [set.find(&id(3)).unwrap(), set.find(&id(1)).unwrap()];
        let of = |among, wanted: &str| {
            set.next_by_name(None, 9, among, |_, region| {
                region.id.as_str().ends_with(wanted)
            })
        };
        assert_eq!(of(Some(&some), ""), [some[1], some[0]]);
        assert_eq!(of(None, "-003"), [some[0]]);
        assert_eq!(set.next_by_name(None, 0, None, |_, _| true), []);
    }
}
