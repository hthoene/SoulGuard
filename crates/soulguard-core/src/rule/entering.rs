//! Who may come in besides what `entry` says: by level, by permission and by how many are inside.
//! Section 2.9 of `docs/extra-flags.md`.

use std::collections::HashMap;

use soulkit::pos::BlockPos;

use super::movement::At;
use crate::decide::{Acting, Here, Why};
use crate::flag::{
    ENTRY_DENY_PERMISSION, ENTRY_MAX_LEVEL, ENTRY_MIN_LEVEL, ENTRY_PERMISSION, Flag, FlagSet,
    Level, PLAYER_COUNT_LIMIT, Value,
};
use crate::set::{RegionNo, RegionSet};
use crate::view::{View, World, WorldKey};

/// The flags that can refuse somebody.
pub static ALL: FlagSet = FlagSet::of(&[
    ENTRY_MIN_LEVEL,
    ENTRY_MAX_LEVEL,
    ENTRY_PERMISSION,
    ENTRY_DENY_PERMISSION,
    PLAYER_COUNT_LIMIT,
]);

/// What only the server knows of somebody who wants to come in. Asked only where a flag needs it.
pub trait Guest {
    /// Whether their number, compared with that of the level, `fits`. One nobody knows does not.
    fn is_at(&self, level: &Level, fits: fn(i64, i64) -> bool) -> bool;
    /// Whether they have this permission.
    fn has(&self, permission: &str) -> bool;
}

/// Whether somebody may stand at a place by level and permission. Asked at every step, like
/// `entry`.
pub fn admits(here: &Here<'_>, acting: &Acting<'_>, guest: &impl Guest) -> Result<(), Why> {
    let level = |flag, fits: fn(i64, i64) -> bool| match here.source(flag, acting) {
        Some((region, Value::Level(level))) if !guest.is_at(level, fits) => {
            Err(Why::Flag { flag, region })
        }
        _ => Ok(()),
    };
    level(ENTRY_MIN_LEVEL, |has, least| has >= least)?;
    level(ENTRY_MAX_LEVEL, |has, most| has <= most)?;
    let permission = |flag: Flag| match here.source(flag, acting) {
        Some((region, Value::Text(node))) => Some((Why::Flag { flag, region }, guest.has(node))),
        _ => None,
    };
    let refused = match permission(ENTRY_PERMISSION) {
        Some((why, has)) => (!has).then_some(why),
        None => permission(ENTRY_DENY_PERMISSION).and_then(|(why, has)| has.then_some(why)),
    };
    refused.map_or(Ok(()), Err)
}

/// How many players may be in a region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    /// The region that has the flag.
    pub region: RegionNo,
    /// The region whose players count.
    pub counted: RegionNo,
    /// So many.
    pub most: usize,
}

impl Limit {
    /// The limit at a place, whose regions are `here`; `None` if there is none.
    pub fn at(here: &Here<'_>, at: &At<'_>, acting: &Acting<'_>) -> Option<Self> {
        let (region, value) = here.source(PLAYER_COUNT_LIMIT, acting)?;
        let &Value::Whole(most @ 1..) = value else {
            return None;
        };
        let set = &at.world.regions;
        // A region that has it from a parent somewhere else, or from a template, counts its own.
        let counted = if is_in(set, region, at.block) {
            region
        } else {
            let inherits = |child: &RegionNo| set.line(*child).any(|(above, _)| above == region);
            here.regions().find(inherits)?
        };
        Some(Self {
            region,
            counted,
            most: usize::try_from(most).unwrap_or(usize::MAX),
        })
    }

    /// Whether somebody who comes from there comes in at all.
    pub fn is_crossed(&self, from: Option<&At<'_>>, to: &At<'_>) -> bool {
        let was_in = |from: &At<'_>| {
            from.world.key == to.world.key && is_in(&from.world.regions, self.counted, from.block)
        };
        !from.is_some_and(was_in)
    }

    /// Why nobody else gets in.
    pub const fn why(&self) -> Why {
        Why::Flag {
            flag: PLAYER_COUNT_LIMIT,
            region: self.region,
        }
    }
}

/// Whether the block belongs to the region; to that for the whole world all of them do.
pub(crate) fn is_in(set: &RegionSet, region: RegionNo, block: BlockPos) -> bool {
    set.global() == Some(region)
        || set
            .get(region)
            .is_some_and(|region| region.shape.contains(block))
}

/// The worlds as they are at a moment, with a number that is another one after each change.
#[derive(Clone, Copy, Debug)]
pub struct Now<'a> {
    /// The number.
    pub change: u64,
    /// The worlds.
    pub view: &'a View,
}

/// Where the players are in worlds with a limit, and how many are in each region that was asked
/// for. A region is counted once per state of the worlds, and from then on follows whoever comes
/// and goes. Without such a flag it holds nothing.
#[derive(Debug, Default)]
pub struct Crowd {
    places: HashMap<u128, (WorldKey, BlockPos)>,
    counts: HashMap<(WorldKey, RegionNo), usize>,
    /// The state the counts belong to.
    change: u64,
}

impl Crowd {
    /// The player is at this place now; `None`: nowhere.
    pub fn put(&mut self, now: Now<'_>, player: u128, at: Option<(WorldKey, BlockPos)>) {
        self.keep_up(now);
        let has_limit = |world: &World| world.used().has(PLAYER_COUNT_LIMIT);
        let at = at.filter(|&(world, _)| now.view.world(world).is_some_and(has_limit));
        let before = match at {
            Some(at) => self.places.insert(player, at),
            None => self.places.remove(&player),
        };
        if before != at {
            self.shift(now, before, |count| count.saturating_sub(1));
            self.shift(now, at, |count| count.saturating_add(1));
        }
    }

    /// Whether there is room for one more, who does not count themselves.
    pub fn has_room(&mut self, now: Now<'_>, player: u128, world: &World, limit: &Limit) -> bool {
        let inside = self.count(now, world, limit.counted);
        let is_inside = self.places.get(&player).is_some_and(|&(key, block)| {
            key == world.key && is_in(&world.regions, limit.counted, block)
        });
        inside.saturating_sub(is_inside.into()) < limit.most
    }

    fn count(&mut self, now: Now<'_>, world: &World, region: RegionNo) -> usize {
        self.keep_up(now);
        let places = &self.places;
        let count = || {
            let all = places.values();
            all.filter(|&&(key, block)| key == world.key && is_in(&world.regions, region, block))
                .count()
        };
        *self.counts.entry((world.key, region)).or_insert_with(count)
    }

    /// Regions can have become others.
    fn keep_up(&mut self, now: Now<'_>) {
        if self.change != now.change {
            self.change = now.change;
            self.counts.clear();
        }
    }

    /// Counts the regions at a place anew.
    fn shift(&mut self, now: Now<'_>, at: Option<(WorldKey, BlockPos)>, by: fn(usize) -> usize) {
        if self.counts.is_empty() {
            return;
        }
        let Some((key, block)) = at else { return };
        let Some(world) = now.view.world(key) else {
            return;
        };
        let set = &world.regions;
        for region in set.containing(block).into_iter().chain(set.global()) {
            if let Some(count) = self.counts.get_mut(&(key, region)) {
                *count = by(*count);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use soulkit::pos::BlockBox;
    use soulkit::testing::Rng;

    use super::*;
    use crate::decide::Nobody;
    use crate::flag::Group;
    use crate::region::{Person, Region, RegionId, Shape};

    const ANNA: u128 = 1;
    const BEN: u128 = 2;
    const KEY: WorldKey = WorldKey {
        index: 0,
        generation: 0,
    };

    /// A region between two x, or without a place.
    fn region(name: &str, x: Option<(i32, i32)>, flags: &[(Flag, &str)]) -> Region {
        let shape = x.map_or(Shape::Nowhere, |(from, to)| {
            let (min, max) = (BlockPos::new(from, 0, 0), BlockPos::new(to, 99, 9));
            Shape::Box(BlockBox::new(min, max))
        });
        let mut region = Region::new(RegionId::parse(name).unwrap(), shape);
        region.members.add(Person::Player(ANNA)).unwrap();
        for (flag, value) in flags {
            let value = Value::parse(flag.kind(), value, "world").unwrap();
            assert!(region.flags.set(*flag, value));
        }
        region
    }

    fn world(regions: impl IntoIterator<Item = Region>) -> World {
        let mut world = World::closed(KEY, "world");
        world.is_open = true;
        for region in regions {
            world.regions.insert(region).unwrap();
        }
        world
    }

    const fn block(x: i32) -> BlockPos {
        BlockPos::new(x, 64, 5)
    }

    fn at(world: &World, x: i32) -> At<'_> {
        let block = block(x);
        At { world, block }
    }

    /// Somebody with a level and a permission. The placeholder says twice the level, or nothing.
    struct Somebody(i64, &'static str);

    impl Guest for Somebody {
        fn is_at(&self, level: &Level, fits: fn(i64, i64) -> bool) -> bool {
            match level.of.as_deref() {
                None => fits(self.0, level.number),
                Some("%twice%") => fits(self.0 * 2, level.number),
                Some(_) => false,
            }
        }

        fn has(&self, permission: &str) -> bool {
            self.1 == permission
        }
    }

    #[test]
    fn level_and_permission_have_to_fit() {
        const MIN: Flag = ENTRY_MIN_LEVEL;
        const MAX: Flag = ENTRY_MAX_LEVEL;
        const NEEDS: Flag = ENTRY_PERMISSION;
        const DENIES: Flag = ENTRY_DENY_PERMISSION;
        /// Flags, level and permission of who comes, and the flag that refuses.
        type Case = (
            &'static [(Flag, &'static str)],
            i64,
            &'static str,
            Option<Flag>,
        );
        let cases: &[Case] = &[
            (&[], 0, "", None),
            (&[(MIN, "5 XP")], 4, "", Some(MIN)),
            (&[(MIN, "5 XP")], 5, "", None),
            (&[(MAX, "5 XP")], 5, "", None),
            (&[(MAX, "5 XP")], 6, "", Some(MAX)),
            (&[(MIN, "5"), (MAX, "7")], 8, "", Some(MAX)),
            (&[(MIN, "10 %twice%")], 5, "", None),
            (&[(MIN, "10 %twice%")], 4, "", Some(MIN)),
            // Nobody says a number.
            (&[(MIN, "0 %else%")], 9, "", Some(MIN)),
            (&[(MAX, "9 %else%")], 0, "", Some(MAX)),
            (&[(NEEDS, "vip")], 0, "", Some(NEEDS)),
            (&[(NEEDS, "vip")], 0, "vip", None),
            (&[(DENIES, "bad")], 0, "bad", Some(DENIES)),
            (&[(DENIES, "bad")], 0, "vip", None),
            // Only the one that lets in counts then.
            (&[(NEEDS, "vip"), (DENIES, "vip")], 0, "vip", None),
            (&[(NEEDS, "vip"), (DENIES, "bad")], 0, "", Some(NEEDS)),
        ];
        for (flags, level, permission, expected) in cases {
            let world = world([region("inn", Some((0, 9)), flags)]);
            let guest = Somebody(*level, permission);
            let refused = |x| {
                let acting = Acting::player(BEN, &Nobody);
                let refused = admits(&at(&world, x).here(), &acting, &guest).err();
                refused.map(|why| match why {
                    Why::Flag { flag, .. } => flag,
                    other => panic!("{other:?}"),
                })
            };
            assert_eq!(refused(5), *expected, "{flags:?} {level} {permission}");
            assert_eq!(refused(10), None);
        }
    }

    #[test]
    fn a_limit_holds_for_whoever_comes_in() {
        let mut town = region("town", Some((0, 9)), &[(PLAYER_COUNT_LIMIT, "3")]);
        assert!(
            town.flags
                .set_group(PLAYER_COUNT_LIMIT, Some(Group::Nonmembers))
        );
        let world = world([
            town,
            region("shop", Some((20, 29)), &[(PLAYER_COUNT_LIMIT, "0")]),
        ]);
        let limit = |player, x| {
            let (at, acting) = (at(&world, x), Acting::player(player, &Nobody));
            Limit::at(&at.here(), &at, &acting)
        };
        let ben = limit(BEN, 5).unwrap();
        assert_eq!((ben.most, ben.region), (3, ben.counted));
        assert_eq!(
            (limit(ANNA, 5), limit(BEN, 25), limit(BEN, 15)),
            (None, None, None)
        );
        let is_crossed = |from: Option<i32>| {
            let from = from.map(|x| at(&world, x));
            ben.is_crossed(from.as_ref(), &at(&world, 5))
        };
        assert!(is_crossed(None) && is_crossed(Some(-1)) && !is_crossed(Some(0)));
    }

    #[test]
    fn a_limit_from_elsewhere_counts_the_region_itself() {
        let limited = [(PLAYER_COUNT_LIMIT, "1")];
        let mut world = world([
            region("template", None, &limited),
            region("arena", Some((0, 9)), &[]),
            region("town", Some((20, 39)), &limited),
            region("house", Some((30, 49)), &[]),
        ]);
        let find = |world: &World, name| world.regions.find(&RegionId::parse(name).unwrap());
        for (child, parent) in [("arena", "template"), ("house", "town")] {
            let (child, parent) = (find(&world, child).unwrap(), find(&world, parent));
            world.regions.set_parent(child, parent).unwrap();
        }
        let counted = |world: &World, x| {
            let (at, acting) = (at(world, x), Acting::player(BEN, &Nobody));
            let limit = Limit::at(&at.here(), &at, &acting)?;
            Some(world.regions.get(limit.counted)?.id.to_string())
        };
        for (x, expected) in [(5, "arena"), (25, "town"), (35, "town"), (45, "house")] {
            assert_eq!(counted(&world, x).as_deref(), Some(expected), "{x}");
        }
        assert_eq!(counted(&world, 60), None);
        let mut global = Region::new(RegionId::global(), Shape::Nowhere);
        assert!(global.flags.set(PLAYER_COUNT_LIMIT, Value::Whole(9)));
        world.regions.insert(global).unwrap();
        assert_eq!(counted(&world, 60).as_deref(), Some("__global__"));
        let (at, acting) = (at(&world, 60), Acting::player(BEN, &Nobody));
        let limit = Limit::at(&at.here(), &at, &acting).unwrap();
        assert!(!limit.is_crossed(Some(&at), &at) && limit.is_crossed(None, &at));
    }

    #[test]
    fn two_at_once_do_not_get_the_last_place() {
        let mut view = View::default();
        view.insert(world([region(
            "inn",
            Some((0, 9)),
            &[(PLAYER_COUNT_LIMIT, "1")],
        )]));
        let (now, world) = (
            Now {
                change: 0,
                view: &view,
            },
            view.world(KEY).unwrap(),
        );
        let inn = at(world, 5);
        let limit = Limit::at(&inn.here(), &inn, &Acting::player(BEN, &Nobody)).unwrap();
        let mut crowd = Crowd::default();
        assert!(crowd.has_room(now, ANNA, world, &limit));
        crowd.put(now, ANNA, Some((KEY, block(5))));
        assert!(!crowd.has_room(now, BEN, world, &limit));
        assert!(
            crowd.has_room(now, ANNA, world, &limit),
            "Anna has her place"
        );
        crowd.put(now, ANNA, Some((KEY, block(10))));
        assert!(crowd.has_room(now, BEN, world, &limit));
    }

    #[test]
    fn counts_follow_players_and_regions() {
        let mut random = Rng::new(7);
        let mut view = View::default();
        let limited = [(PLAYER_COUNT_LIMIT, "5")];
        view.insert(world([
            region("a", Some((0, 40)), &limited),
            region("b", Some((20, 60)), &limited),
            Region::new(RegionId::global(), Shape::Nowhere),
        ]));
        let (mut crowd, mut places) = (Crowd::default(), HashMap::new());
        for change in 0..50_u32 {
            let from = random.below(80).cast_signed();
            let world = view.world_mut(KEY).unwrap();
            let id = RegionId::parse("a").unwrap();
            let a = world.regions.find(&id).unwrap();
            let shape = region("a", Some((from, from + 20)), &[]).shape;
            world
                .regions
                .change(a, |region| region.shape = shape)
                .unwrap();
            let world = view.world(KEY).unwrap();
            let now = Now {
                change: change.into(),
                view: &view,
            };
            for _ in 0..50 {
                let player = u128::from(random.below(12));
                let to =
                    (random.below(8) > 0).then(|| (KEY, block(random.below(100).cast_signed())));
                crowd.put(now, player, to);
                match to {
                    Some(to) => places.insert(player, to),
                    None => places.remove(&player),
                };
                for (number, _) in world.regions.iter() {
                    let inside = places.values();
                    let inside = inside.filter(|(_, block)| is_in(&world.regions, number, *block));
                    let count = crowd.count(now, world, number);
                    assert_eq!(count, inside.count(), "{change} {number:?}");
                }
            }
        }
        // Without the flag nothing is kept.
        let world = view.world_mut(KEY).unwrap();
        world.regions = RegionSet::default();
        let now = Now {
            change: 99,
            view: &view,
        };
        for player in 0..12 {
            crowd.put(now, player, Some((KEY, block(5))));
        }
        assert!(crowd.places.is_empty() && crowd.counts.is_empty());
    }
}
