//! Lists of flags follow the tags of the server when data packs are reloaded.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use crate::decide::Identity;
use crate::flag::{Flags, Kind, OF_TYPES, Value};
use crate::set::RegionSet;

/// The same regions, whose lists with tags name what these stand for now; `None` if that is the
/// same as before. The second answer is which entries stand for nothing any more. Looks at every
/// region, but equal lists are looked up once.
pub fn renewed(
    regions: &RegionSet,
    identity: &dyn Identity,
) -> Option<(RegionSet, BTreeSet<Arc<str>>)> {
    if !regions.used().meets(&OF_TYPES) {
        return None;
    }
    let mut gone = BTreeSet::new();
    let mut known = HashMap::new();
    let mut again = |flags: &Flags| {
        let mut next = None::<Flags>;
        for flag in OF_TYPES.iter() {
            let (Kind::List(of), Some(Value::List(list))) = (flag.kind(), flags.value(flag)) else {
                continue;
            };
            if !list.iter().any(|entry| entry.starts_with('#')) {
                continue;
            }
            // Whoever has not looked yet finds the new ones.
            let Some(old) = list.types(|_| None) else {
                continue;
            };
            let types = known.entry((of, list.to_vec()));
            let types = types.or_insert_with(|| identity.find_types(of, list));
            let Some(new) = types.as_ref().filter(|new| !new.is_same(old)) else {
                continue;
            };
            let is_new = |name: &&Arc<str>| !old.unknown().contains(name);
            gone.extend(new.unknown().iter().filter(is_new).cloned());
            let next = next.get_or_insert_with(|| flags.clone());
            // The value is of the same kind.
            let _ = next.set(flag, Value::List(list.with_types(Arc::clone(new))));
        }
        next
    };
    // Many regions can share their flags, and go on sharing them.
    let mut shared = HashMap::new();
    let mut next = None::<RegionSet>;
    for (number, region) in regions.iter() {
        let flags = shared.entry(region.flags.address());
        if let Some(flags) = flags.or_insert_with(|| again(&region.flags)) {
            let next = next.get_or_insert_with(|| regions.clone());
            // Only names and places are ever refused.
            let _ = next.change(number, |region| region.flags = flags.clone());
        }
    }
    Some((next?, gone))
}

#[cfg(test)]
mod tests {
    use super::super::testing::{block, find};
    use super::super::{Types, prepare};
    use super::*;
    use crate::flag::{DENY_BLOCK_BREAK, Entries};
    use crate::region::{Region, RegionId, Shape};

    /// A server on which every tag stands for this name.
    struct Tagged(&'static str);

    impl Identity for Tagged {
        fn is_named(&self, _: u128, _: &str) -> bool {
            false
        }

        fn is_in_group(&self, _: u128, _: &str) -> bool {
            false
        }

        fn find_types(&self, of: Entries, names: &[Arc<str>]) -> Option<Arc<Types>> {
            let names = names.iter().map(|name| match name.strip_prefix('#') {
                Some(_) => self.0.into(),
                None => Arc::clone(name),
            });
            Some(find(of, &names.collect::<Vec<_>>()))
        }
    }

    #[test]
    fn lists_follow_tags_that_change_go_and_come() {
        let mut regions = RegionSet::default();
        for (id, text) in [("a", "torch,#mine:shops"), ("b", "torch")] {
            let mut region = Region::new(RegionId::parse(id).unwrap(), Shape::Nowhere);
            let value = Value::parse(DENY_BLOCK_BREAK.kind(), text, "").unwrap();
            assert!(region.flags.set(DENY_BLOCK_BREAK, value));
            regions.insert(region).unwrap();
        }
        assert_eq!(prepare(&regions, &Tagged("stone")).len(), 0);
        let named = |regions: &RegionSet| {
            let lists = regions.iter().map(|(_, region)| &region.flags);
            let lists = lists.map(|flags| match flags.value(DENY_BLOCK_BREAK) {
                Some(Value::List(list)) => list.types(|_| None).unwrap(),
                _ => panic!("no list"),
            });
            let has =
                |types: &Types| ["torch", "stone", "fire"].map(|name| types.has_block(block(name)));
            lists.map(has).collect::<Vec<_>>()
        };
        let other = [true, false, false];
        assert_eq!(named(&regions), [[true, true, false], other]);
        assert!(renewed(&regions, &Tagged("stone")).is_none());
        for (tag, told, missing) in [
            ("fire", [true, false, true], 0),
            ("gone", other, 1),
            ("stone", [true, true, false], 0),
        ] {
            let (next, gone) = renewed(&regions, &Tagged(tag)).unwrap();
            assert_eq!((named(&next), gone.len()), (vec![told, other], missing));
            // Nothing to write down, and nothing to tell others.
            assert_eq!(regions.changes(&next, 9), Some(vec![]));
            assert!(renewed(&next, &Tagged(tag)).is_none());
            regions = next;
        }
    }
}
