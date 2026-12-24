//! The answer for a whole box at once, as editors ask before they change millions of blocks.
//!
//! The answer depends only on which regions contain a block. So the box is cut where a region
//! begins or ends, along each axis, and each piece is decided once per set of regions. A region
//! that does not fill its box is cut into its columns.

use std::collections::HashMap;

use soulkit::pos::{BlockBox, BlockPos};
use soulkit_protect::{Case, Ground as _};

use super::ground::Near;
use super::here::Ranked;
use super::{Acting, Here, Protection, Why};
use crate::flag::{Standing, WORLDEDIT};
use crate::set::Entry;

/// What holds in a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    /// No region has a say anywhere in it.
    Nothing,
    /// It may happen everywhere, because regions permit it.
    Allowed,
    /// It may happen nowhere. In different places it can be for different reasons; this is one.
    Refused(Why),
    /// Not the same everywhere.
    Mixed,
}

/// The answer for one block; `None` if no region has a say there.
type Answer = Option<Result<(), Why>>;

/// So many regions are told apart by the bits of a number.
const BITS: usize = 64;

/// The blocks of a box along one axis, cut where the regions in it change.
struct Slab {
    from: i32,
    to: i32,
    /// The regions whose box goes through here.
    regions: u64,
}

impl Protection<'_> {
    /// Whether a tool may do something in a box, for each block as [`Spot::answer`] says it for
    /// hands, but once for all blocks in the same regions. Where the case comes from does not
    /// count. Beside it the setting `edits-only-inside-regions` and the flag `worldedit` can
    /// refuse, and only refuse.
    ///
    /// `passes` says whether a refusal does not hold for the subject. It is asked last, once for
    /// all blocks in the same regions.
    ///
    /// `part` gets the pieces that together are the box, each with whether it may happen there;
    /// `None` where no region has a say. Without it the answer ends at the first difference.
    ///
    /// [`Spot::answer`]: soulkit_protect::Spot::answer
    pub fn area(
        &self,
        case: &Case,
        within: BlockBox,
        passes: &dyn Fn(Why) -> bool,
        mut part: Option<&mut dyn FnMut(BlockBox, Option<bool>)>,
    ) -> Area {
        let tool = Tool {
            needs: self.world().tools_need(),
            asks_flag: self.world().used().has(WORLDEDIT),
            passes,
        };
        let mut whole = Whole(None);
        let mut rest = vec![within];
        while let Some(within) = rest.pop() {
            let Some(near) = self.spot(case.action, within) else {
                let answer = tool.outside(self, case, within.min());
                whole.add(answer);
                if let Some(part) = &mut part {
                    part(within, answer.map(|answer| answer.is_ok()));
                }
                continue;
            };
            if near.entries.as_slice().len() > BITS
                && let Some(halves) = halves(&within)
            {
                rest.extend(halves);
                continue;
            }
            near.pieces((case, &tool), within, |piece, answer| {
                whole.add(answer);
                if let Some(part) = &mut part {
                    part(piece, answer.map(|answer| answer.is_ok()));
                }
                part.is_some() || whole.0 != Some(Area::Mixed)
            });
            if part.is_none() && whole.0 == Some(Area::Mixed) {
                break;
            }
        }
        whole.0.unwrap_or(Area::Nothing)
    }
}

/// What holds for tools and not for hands.
struct Tool<'a> {
    /// What a player has to be in one of the regions at a block.
    needs: Option<Standing>,
    asks_flag: bool,
    passes: &'a dyn Fn(Why) -> bool,
}

impl Tool<'_> {
    /// The answer of these regions, after the one for hands.
    fn judge(&self, by_hand: Answer, here: &Ranked<'_>, acting: &Acting<'_>) -> Answer {
        let mut answer = by_hand;
        if !matches!(answer, Some(Err(_))) {
            // Whoever is no player builds nothing.
            let needs = self.needs.filter(|_| acting.is_player());
            if needs.is_some_and(|needs| !here.belongs(acting, needs)) {
                answer = Some(Err(Why::Outside));
            } else if self.asks_flag
                && let Err(why) = here.permits(WORLDEDIT, acting)
            {
                answer = Some(Err(why));
            }
        }
        answer
            .map(|answer| answer.or_else(|why| if (self.passes)(why) { Ok(()) } else { Err(why) }))
    }

    /// The same where no region lies and that for the whole world does not hold up hands.
    fn outside(&self, protection: &Protection<'_>, case: &Case, at: BlockPos) -> Answer {
        if self.needs.is_none() && !self.asks_flag {
            return None;
        }
        let acting = Acting::new(case.subject, protection.world(), protection.identity());
        let here = Here::new(protection.world(), at);
        self.judge(None, here.ranked(), &acting)
    }
}

/// What the pieces so far come to; `None` before the first.
struct Whole(Option<Area>);

impl Whole {
    fn add(&mut self, answer: Answer) {
        let new = match answer {
            None => Area::Nothing,
            Some(Ok(())) => Area::Allowed,
            Some(Err(why)) => Area::Refused(why),
        };
        self.0 = Some(match (self.0, new) {
            (None, new) => new,
            (Some(Area::Refused(why)), Area::Refused(_)) => Area::Refused(why),
            (Some(old), new) if old == new => old,
            _ => Area::Mixed,
        });
    }
}

/// The box cut in the middle of its longest side; `None` for a single block.
fn halves(within: &BlockBox) -> Option<[BlockBox; 2]> {
    let (min, max) = (within.min(), within.max());
    let [x, y, z] = [(min.x, max.x), (min.y, max.y), (min.z, max.z)].map(|(a, b)| b.abs_diff(a));
    let longest = x.max(y).max(z);
    if longest == 0 {
        return None;
    }
    let (mut end, mut start) = (max, min);
    let (end_of_first, start_of_second, from, to) = if x == longest {
        (&mut end.x, &mut start.x, min.x, max.x)
    } else if y == longest {
        (&mut end.y, &mut start.y, min.y, max.y)
    } else {
        (&mut end.z, &mut start.z, min.z, max.z)
    };
    *end_of_first = from.midpoint(to);
    *start_of_second = *end_of_first + 1;
    Some([BlockBox::new(min, end), BlockBox::new(start, max)])
}

/// Cuts one axis from `from` to `to`. `span` says where a region begins and ends on it, and
/// whether it is cut into single blocks.
fn slabs(
    entries: &[Entry],
    [from, to]: [i32; 2],
    span: impl Fn(&Entry) -> ([i32; 2], bool),
) -> Vec<Slab> {
    let mut starts = vec![from];
    for entry in entries {
        let ([first, last], is_single) = span(entry);
        let (first, last) = (first.max(from), last.min(to));
        if is_single {
            starts.extend(first..=last);
        } else {
            starts.push(first);
        }
        if last < to {
            starts.push(last + 1);
        }
    }
    starts.sort_unstable();
    starts.dedup();
    let ends = starts.iter().skip(1).map(|next| next - 1).chain([to]);
    let slab = |(&from, to)| {
        let is_through = |entry: &Entry| {
            let ([first, last], _) = span(entry);
            first <= from && from <= last
        };
        let regions = entries.iter().take(BITS).enumerate();
        let regions = regions.fold(0, |bits, (index, entry)| {
            bits | u64::from(is_through(entry)) << index
        });
        Slab { from, to, regions }
    };
    starts.iter().zip(ends).map(slab).collect()
}

impl Near<'_> {
    /// Hands over the pieces of the box these regions were looked for in, joined along x where
    /// the answer is the same, until `each` says `false`.
    fn pieces(
        &self,
        (case, tool): (&Case, &Tool<'_>),
        within: BlockBox,
        mut each: impl FnMut(BlockBox, Answer) -> bool,
    ) {
        let acting = match self.begin(case) {
            Ok(acting) => acting,
            Err(why) => {
                let answer = if (tool.passes)(why) { Ok(()) } else { Err(why) };
                each(within, Some(answer));
                return;
            }
        };
        let entries = self.entries.as_slice();
        let (min, max) = (within.min(), within.max());
        let xs = slabs(entries, [min.x, max.x], |entry| {
            (entry.along(0), entry.is_partly())
        });
        let ys = slabs(entries, [min.y, max.y], |entry| (entry.along(1), false));
        let zs = slabs(entries, [min.z, max.z], |entry| {
            (entry.along(2), entry.is_partly())
        });
        let partly = entries.iter().take(BITS).enumerate();
        let partly = partly.fold(0, |bits, (index, entry)| {
            bits | u64::from(entry.is_partly()) << index
        });
        let mut answers = Answers {
            near: self,
            case,
            tool,
            acting,
            known: HashMap::new(),
            last: None,
        };
        for y in &ys {
            for z in &zs {
                let row = y.regions & z.regions;
                let mut piece: Option<(i32, i32, Answer)> = None;
                for x in &xs {
                    let at = BlockPos::new(x.from, y.from, z.from);
                    let regions = self.without_others(row & x.regions, partly, at);
                    let answer = answers.of(regions, at);
                    match &mut piece {
                        Some((_, to, before)) if *before == answer => *to = x.to,
                        _ => {
                            let done = piece.replace((x.from, x.to, answer));
                            if !hand_over(done, y, z, &mut each) {
                                return;
                            }
                        }
                    }
                }
                if !hand_over(piece, y, z, &mut each) {
                    return;
                }
            }
        }
    }

    /// Without those regions whose box holds the block but who themselves do not.
    fn without_others(&self, regions: u64, partly: u64, at: BlockPos) -> u64 {
        let set = &self.protection.world().regions;
        let mut left = regions;
        let mut asked = regions & partly;
        while asked != 0 {
            let index = asked.trailing_zeros();
            asked &= asked - 1;
            let entry = self.entries.as_slice().get(index as usize);
            if !entry.is_some_and(|entry| set.is_in(entry, at)) {
                left &= !(1 << index);
            }
        }
        left
    }
}

fn hand_over(
    piece: Option<(i32, i32, Answer)>,
    y: &Slab,
    z: &Slab,
    each: &mut impl FnMut(BlockBox, Answer) -> bool,
) -> bool {
    piece.is_none_or(|(from, to, answer)| {
        let (min, max) = (
            BlockPos::new(from, y.from, z.from),
            BlockPos::new(to, y.to, z.to),
        );
        each(BlockBox::new(min, max), answer)
    })
}

/// The answers so far, by the regions a block lies in.
struct Answers<'a> {
    near: &'a Near<'a>,
    case: &'a Case,
    tool: &'a Tool<'a>,
    acting: Acting<'a>,
    known: HashMap<u64, Answer>,
    last: Option<(u64, Answer)>,
}

impl Answers<'_> {
    fn of(&mut self, regions: u64, at: BlockPos) -> Answer {
        if let Some((before, answer)) = self.last
            && before == regions
        {
            return answer;
        }
        // Only a single block can lie in more regions than there are bits.
        let decide = || {
            let by_hand = self.near.judge((&self.acting, self.case), at);
            let (tool, acting) = (self.tool, &self.acting);
            if tool.needs.is_none() && !tool.asks_flag && !matches!(by_hand, Some(Err(_))) {
                return by_hand;
            }
            self.near.at(at, |here| {
                tool.judge(by_hand, &self.near.ranked(here), acting)
            })
        };
        let answer = *self.known.entry(regions).or_insert_with(decide);
        self.last = Some((regions, answer));
        answer
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulkit::polygon::Polygon;
    use soulkit::testing::Rng;
    use soulkit_protect::{Action, Spot as _, Subject, What};

    use super::*;
    use crate::decide::Nobody;
    use crate::flag::{self, State, Value};
    use crate::region::{Person, Prism, Region, RegionId, Shape};
    use crate::view::{World, WorldKey};

    const ANNA: u128 = 1;

    fn world(regions: usize, rng: &mut Rng) -> World {
        let key = WorldKey {
            index: 0,
            generation: 0,
        };
        let mut world = World::closed(key, "world");
        world.is_open = true;
        let mut number = |low: i32, high: i32| {
            let wide = u64::from(high.abs_diff(low)) + 1;
            low + i32::try_from(rng.next_u64() % wide).unwrap()
        };
        for index in 0..regions {
            let corner = |number: &mut dyn FnMut(i32, i32) -> i32| {
                BlockPos::new(number(-4, 16), number(-4, 12), number(-4, 16))
            };
            let (a, b) = (corner(&mut number), corner(&mut number));
            let c = corner(&mut number);
            let outline = Polygon::new(&[[a.x, a.z], [b.x, b.z], [c.x, c.z]]);
            let shape = match outline {
                Some(outline) if number(0, 2) == 0 => {
                    Shape::Prism(Arc::new(Prism::new(outline, a.y, b.y)))
                }
                _ => Shape::Box(BlockBox::new(a, b)),
            };
            let id = RegionId::parse(&format!("r{index}")).unwrap();
            let mut region = Region::new(id, shape);
            region.priority = number(0, 3);
            if number(0, 1) == 0 {
                region.members.add(Person::Player(ANNA)).unwrap();
            }
            let flag = [flag::PASSTHROUGH, flag::BLOCK_BREAK, flag::BUILD, flag::PVP];
            let state = [State::Allow, State::Deny][usize::try_from(number(0, 1)).unwrap()];
            if let Some(&flag) = flag.get(usize::try_from(number(0, 9)).unwrap()) {
                assert!(region.flags.set(flag, Value::State(state)));
            }
            world.regions.insert(region).unwrap();
        }
        world
    }

    fn blocks(within: &BlockBox) -> impl Iterator<Item = BlockPos> + use<> {
        let (min, max) = (within.min(), within.max());
        (min.y..=max.y).flat_map(move |y| {
            (min.z..=max.z).flat_map(move |z| (min.x..=max.x).map(move |x| BlockPos::new(x, y, z)))
        })
    }

    #[test]
    fn a_box_is_answered_like_its_blocks() {
        let within = BlockBox::new(BlockPos::new(0, 0, 0), BlockPos::new(12, 8, 11));
        for seed in 0..60 {
            let mut rng = Rng::new(seed);
            let count = [0, 1, 2, 5, 12, 90][usize::try_from(seed % 6).unwrap()];
            let world = world(count, &mut rng);
            let ground = Protection::new(&world, &Nobody);
            let mut case = Case::new(Action::Break, What::Nothing);
            case.subject = Subject::Player(ANNA);
            let mut slow = Whole(None);
            let one = |at| {
                ground
                    .spot(case.action, BlockBox::new(at, at))?
                    .answer(&case, at)
            };
            let each: HashMap<BlockPos, Answer> = blocks(&within).map(|at| (at, one(at))).collect();
            for &answer in each.values() {
                slow.add(answer);
            }

            let mut seen = HashMap::new();
            let mut part = |piece: BlockBox, may| {
                for at in blocks(&piece) {
                    assert_eq!(seen.insert(at, may), None, "seed {seed}: twice {at:?}");
                }
            };
            let answer = ground.area(&case, within, &|_| false, Some(&mut part));
            assert_eq!(seen.len(), each.len(), "seed {seed}");
            for (at, may) in seen {
                let expected = each[&at].map(|answer| answer.is_ok());
                assert_eq!(may, expected, "seed {seed}: {at:?}");
            }
            let quick = ground.area(&case, within, &|_| false, None);
            let kind = |area: Option<Area>| area.map(|area| std::mem::discriminant(&area));
            assert_eq!(kind(Some(answer)), kind(slow.0), "seed {seed}");
            assert_eq!(
                kind(Some(quick)),
                kind(slow.0),
                "seed {seed}, without parts"
            );
        }
    }

    /// What `edits-only-inside-regions` and `worldedit` say at x 0, 10, ... to Anna, who is a member
    /// of one region and an owner of another: `.` nothing, `+` yes, `f` the flag, `o` outside, `n`
    /// no member.
    fn with_tools(
        needs: Option<Standing>,
        flags: &[(&str, State)],
        who: Subject,
        passes: &dyn Fn(Why) -> bool,
    ) -> String {
        let mut rng = Rng::new(0);
        let mut world = world(0, &mut rng);
        let mut settings = crate::settings::Settings::default();
        settings.regions.edits_only_inside_regions = needs;
        world.settings = Arc::new(settings);
        let at = |x| BlockPos::new(x, 64, 0);
        for (index, id) in ["", "strange", "member", "owner", "open", "__global__"]
            .into_iter()
            .enumerate()
            .skip(1)
        {
            let x = i32::try_from(index).unwrap() * 10;
            let id = RegionId::parse(id).unwrap();
            let shape = if id.as_str() == "__global__" {
                Shape::Nowhere
            } else {
                Shape::Box(BlockBox::new(at(x), at(x + 9)))
            };
            let mut region = Region::new(id.clone(), shape);
            match id.as_str() {
                "member" => assert!(region.members.add(Person::Player(ANNA)).unwrap()),
                "owner" => assert!(region.owners.add(Person::Player(ANNA)).unwrap()),
                "open" => assert!(
                    region
                        .flags
                        .set(flag::PASSTHROUGH, Value::State(State::Allow))
                ),
                _ => {}
            }
            for (_, state) in flags.iter().filter(|(name, _)| *name == id.as_str()) {
                assert!(region.flags.set(WORLDEDIT, Value::State(*state)));
            }
            if id.as_str() != "__global__" || !region.flags.is_empty() {
                world.regions.insert(region).unwrap();
            }
        }
        let ground = Protection::new(&world, &Nobody);
        let mut case = Case::new(Action::Place, What::Nothing);
        case.subject = who;
        let one = |x| match ground.area(&case, BlockBox::new(at(x), at(x + 9)), passes, None) {
            Area::Nothing => '.',
            Area::Allowed => '+',
            Area::Refused(Why::Flag { flag, .. }) if flag == WORLDEDIT => 'f',
            Area::Refused(Why::Outside) => 'o',
            Area::Refused(Why::NotMember { .. }) => 'n',
            other => panic!("{other:?} at {x}"),
        };
        (0..5).map(|number| one(number * 10)).collect()
    }

    #[test]
    fn tools_can_do_less_than_hands() {
        use State::{Allow, Deny};
        let (anna, member, owner) = (
            Subject::Player(ANNA),
            Some(Standing::Member),
            Some(Standing::Owner),
        );
        let never = |_| false;
        // The places: outside, no member, member, owner, a region that protects nothing.
        assert_eq!(with_tools(None, &[], anna, &never), ".n++.");
        assert_eq!(with_tools(member, &[], anna, &never), "on++o");
        assert_eq!(with_tools(owner, &[], anna, &never), "ono+o");
        assert_eq!(with_tools(owner, &[], Subject::Unknown, &never), ".nnn.");
        let only_there = [("__global__", Deny), ("strange", Allow), ("member", Allow)];
        assert_eq!(with_tools(None, &only_there, anna, &never), "fn+ff");
        assert_eq!(with_tools(None, &[("owner", Deny)], anna, &never), ".n+f.");
        // An allow gives no right.
        assert_eq!(with_tools(None, &[("open", Allow)], anna, &never), ".n++.");
        let flag = |why| matches!(why, Why::Flag { .. });
        assert_eq!(with_tools(member, &only_there, anna, &flag), "on++o");
        assert_eq!(with_tools(member, &only_there, anna, &|_| true), "+++++");
    }
}
