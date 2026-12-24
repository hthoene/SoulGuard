//! What comes of reaching another place by the extra flags: commands that run, where one is sent,
//! ender pearls that vanish, and what goes on as long as one is inside. Sections 2.1, 2.2, 2.5 and
//! 2.9 of `docs/extra-flags.md`.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use soulkit::pos::BlockPos;

use super::movement::At;
use crate::decide::{Acting, Why};
use crate::flag::{
    CHAMBERED_ENDERPEARL, COMMAND_ON_ENTRY, COMMAND_ON_EXIT, CONSOLE_COMMAND_ON_ENTRY,
    CONSOLE_COMMAND_ON_EXIT, CONSOLE_COMMAND_REPEAT, CONSOLE_COMMAND_TIMER, Flag, FlagSet, List,
    PLAY_SOUNDS, Place, TELEPORT_ON_ENTRY, TELEPORT_ON_EXIT, Value, repeat,
};
use crate::set::RegionNo;
use crate::store;
use crate::view::{World, WorldKey};

/// The flags that run something on a step.
const RUNS: FlagSet = FlagSet::of(&[
    COMMAND_ON_ENTRY,
    COMMAND_ON_EXIT,
    CONSOLE_COMMAND_ON_ENTRY,
    CONSOLE_COMMAND_ON_EXIT,
]);
/// Those that send somebody elsewhere.
const LEADS: FlagSet = FlagSet::of(&[TELEPORT_ON_ENTRY, TELEPORT_ON_EXIT]);
/// Those that do something of their own as long as somebody is inside.
const INSIDE: FlagSet = FlagSet::of(&[PLAY_SOUNDS, CONSOLE_COMMAND_REPEAT, CONSOLE_COMMAND_TIMER]);
/// All of them.
pub(super) const ALL: FlagSet = RUNS.union(&LEADS).union(&INSIDE).with(CHAMBERED_ENDERPEARL);

/// Commands that run, those of one region after the other.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Runs<'a> {
    /// The player runs them.
    pub player: Vec<&'a List>,
    /// The console does.
    pub console: Vec<&'a List>,
}

impl Runs<'_> {
    /// Whether there is nothing to run.
    pub const fn is_empty(&self) -> bool {
        self.player.is_empty() && self.console.is_empty()
    }
}

/// What runs because somebody has left the regions at one place, and because they have entered
/// those at another one. A list that holds at both places does not run.
pub fn runs<'a>(from: &At<'a>, to: &At<'a>, acting: &Acting<'_>) -> [Runs<'a>; 2] {
    if !from.uses_any(&RUNS) && !to.uses_any(&RUNS) {
        return [Runs::default(), Runs::default()];
    }
    let (old, new) = (from.here(), to.here());
    let only = |flag, here: &crate::decide::Here<'a>, other: &crate::decide::Here<'a>| {
        let mut lists = here.lists(flag, acting);
        if !lists.is_empty() {
            let others = other.lists(flag, acting);
            lists.retain(|list| !others.contains(list));
        }
        lists
    };
    let left = Runs {
        player: only(COMMAND_ON_EXIT, &old, &new),
        console: only(CONSOLE_COMMAND_ON_EXIT, &old, &new),
    };
    let entered = Runs {
        player: only(COMMAND_ON_ENTRY, &new, &old),
        console: only(CONSOLE_COMMAND_ON_ENTRY, &new, &old),
    };
    [left, entered]
}

/// Whether the ender pearls somebody has thrown vanish because they enter a region that says so.
pub fn takes_pearls(from: &At<'_>, to: &At<'_>, acting: &Acting<'_>) -> bool {
    let flag = CHAMBERED_ENDERPEARL;
    if !to.uses(flag) {
        return false;
    }
    let Err(Why::Flag { region, .. }) = to.here().permits(flag, acting) else {
        return false;
    };
    from.world.key != to.world.key || !from.here().has_source(flag, region, acting)
}

/// Where a region sends somebody.
#[derive(Clone, Copy, Debug)]
pub struct Lead<'a> {
    /// The flag that says so.
    pub flag: Flag,
    /// The world of the region.
    pub world: &'a World,
    /// The region that has the flag.
    pub region: RegionNo,
    /// Where to.
    pub place: &'a Place,
}

/// Where somebody is sent who has come from one place to another: the first one that holds for
/// them counts. `leaves` is whether this way out counts for [`TELEPORT_ON_EXIT`].
pub fn leads<'a>(
    from: &At<'a>,
    to: &At<'a>,
    leaves: bool,
    acting: &Acting<'_>,
) -> impl Iterator<Item = Lead<'a>> + use<'a> {
    let lead = |flag, at: &At<'a>, other: &At<'a>| {
        if !at.uses_any(&LEADS) {
            return None;
        }
        let (region, value) = at.here().source(flag, acting)?;
        let Value::Place(place) = value else {
            return None;
        };
        let was_there =
            at.world.key == other.world.key && other.here().has_source(flag, region, acting);
        (!was_there).then_some(Lead {
            flag,
            world: at.world,
            region,
            place,
        })
    };
    let entered = lead(TELEPORT_ON_ENTRY, to, from);
    let left = leaves.then(|| lead(TELEPORT_ON_EXIT, from, to)).flatten();
    entered.into_iter().chain(left)
}

/// The regions that have sent a player on without a step of their own in between. Each does so
/// once, or two that lead into each other would never let go.
#[derive(Debug, Default)]
pub struct Chain {
    used: Vec<(Flag, WorldKey, RegionNo)>,
    /// Where the last one leads.
    to: Option<(WorldKey, BlockPos)>,
}

impl Chain {
    /// The player has reached a place. Unless it is where they were sent, a new chain begins.
    /// Returns whether it is.
    pub fn reach(&mut self, at: &At<'_>) -> bool {
        let is_near = |(world, to): (WorldKey, BlockPos)| {
            // They may have fallen or gone a little further by now.
            let near = |a: i32, b: i32| a.abs_diff(b) <= 2;
            let b = at.block;
            world == at.world.key && near(to.x, b.x) && near(to.y, b.y) && near(to.z, b.z)
        };
        let is_sent = self.to.take().is_some_and(is_near);
        if !is_sent {
            *self = Self::default();
        }
        is_sent
    }

    /// Whether this region may send them on, which counts as done then.
    pub fn takes(&mut self, lead: &Lead<'_>, world: WorldKey, to: BlockPos) -> bool {
        let link = (lead.flag, lead.world.key, lead.region);
        if self.used.contains(&link) {
            return false;
        }
        self.used.push(link);
        self.to = Some((world, to));
        true
    }
}

/// What goes on for somebody at a place, each entry once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inside {
    /// Entries of [`PLAY_SOUNDS`].
    pub sounds: Vec<Arc<str>>,
    /// Entries of [`CONSOLE_COMMAND_REPEAT`].
    pub repeats: Vec<Arc<str>>,
    /// Entries of [`CONSOLE_COMMAND_TIMER`].
    pub timers: Vec<Arc<str>>,
}

/// What goes on for a player at a place. `is_held_up` is asked only where there are commands.
pub fn inside(at: &At<'_>, acting: &Acting<'_>, is_held_up: impl FnOnce() -> bool) -> Inside {
    let mut inside = Inside::default();
    if !at.uses_any(&INSIDE) {
        return inside;
    }
    let here = at.here();
    let add = |entries: &mut Vec<Arc<str>>, entry: &Arc<str>| {
        if !entries.contains(entry) {
            entries.push(Arc::clone(entry));
        }
    };
    here.list(PLAY_SOUNDS, acting, |entry| add(&mut inside.sounds, entry));
    let commands = |flag| {
        let mut entries = Vec::new();
        let lists = here.lists(flag, acting).into_iter();
        lists
            .flat_map(|list| list.iter())
            .for_each(|entry| add(&mut entries, entry));
        entries
    };
    let (repeats, timers) = (
        commands(CONSOLE_COMMAND_REPEAT),
        commands(CONSOLE_COMMAND_TIMER),
    );
    if !(repeats.is_empty() && timers.is_empty()) && is_held_up() {
        (inside.repeats, inside.timers) = (repeats, timers);
    }
    inside
}

/// A command for one player: with their name and UUID where it asks for them. Other names are left
/// alone, because players could choose what stands there. A name with unusual characters, such as
/// `@a`, would mean something else to a command, so the UUID stands for it.
pub fn fill(line: &str, name: &str, player: u128) -> String {
    let id = store::uuid(player);
    let is_plain = |c: u8| c.is_ascii_alphanumeric() || b"_.-".contains(&c);
    let is_plain = !name.is_empty() && name.bytes().all(is_plain);
    let name = if is_plain { name } else { &id };
    let names = ["%player%", "%username%", "{player}", "{username}"].map(|key| (key, name));
    let all = names
        .into_iter()
        .chain([("%uuid%", &*id), ("{uuid}", &*id)]);
    all.fold(line.to_owned(), |line, (key, value)| {
        line.replace(key, value)
    })
}

/// Commands are looked at once per second, so one that is due this soon runs now.
const SLACK: Duration = Duration::from_millis(500);

fn seconds(entry: &str) -> Duration {
    Duration::from_secs(
        repeat(entry)
            .map_or(u32::MAX, |(seconds, _)| seconds)
            .into(),
    )
}

/// Whether it is time; if so, the next time follows.
fn is_over(due: &mut Duration, entry: &str, now: Duration) -> bool {
    if *due > now + SLACK {
        return false;
    }
    // In step with the time before, but what was missed does not follow later.
    let next = *due + seconds(entry);
    *due = if next > now + SLACK {
        next
    } else {
        now + seconds(entry)
    };
    true
}

/// When which command of [`CONSOLE_COMMAND_REPEAT`] is due for which player. That goes on while
/// they are outside or offline.
#[derive(Debug, Default)]
pub struct Repeats {
    due: HashMap<(u128, Arc<str>), Duration>,
    /// When there was no room last.
    full: Option<Duration>,
}

impl Repeats {
    /// So many pairs of player and command are kept. Beyond them those go whose time is over.
    const MOST: usize = 10_000;

    /// Whether the player's command is due. The first time comes after its seconds. Times count
    /// from any beginning.
    pub fn is_due(&mut self, player: u128, entry: &Arc<str>, now: Duration) -> bool {
        let key = (player, Arc::clone(entry));
        if let Some(due) = self.due.get_mut(&key) {
            return is_over(due, entry, now);
        }
        if self.due.len() >= Self::MOST {
            let is_fresh = |at: Duration| now < at + Duration::from_secs(1);
            if self.full.is_some_and(is_fresh) {
                return false;
            }
            self.full = Some(now);
            // Whoever comes back later waits the whole time once more, never less. Those inside
            // are at most a second late.
            self.due.retain(|_, due| *due + 2 * SLACK > now);
            if self.due.len() >= Self::MOST {
                return false;
            }
        }
        self.due.insert(key, now + seconds(entry));
        false
    }
}

/// The commands of [`CONSOLE_COMMAND_TIMER`] for one player inside, and when they are due.
#[derive(Debug, Default)]
pub struct Timers(Vec<(Arc<str>, Duration)>);

impl Timers {
    /// These hold from now on; those that did before go on.
    pub fn hold(&mut self, entries: Vec<Arc<str>>, now: Duration) {
        let before = std::mem::take(&mut self.0);
        let due = |entry: &Arc<str>| {
            let known = before.iter().find(|(known, _)| known == entry);
            known.map_or_else(|| now + seconds(entry), |(_, due)| *due)
        };
        self.0 = entries
            .into_iter()
            .map(|entry| (Arc::clone(&entry), due(&entry)))
            .collect();
    }

    /// Whether there are none.
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Begins afresh with all of them.
    pub fn restart(&mut self, now: Duration) {
        for (entry, due) in &mut self.0 {
            *due = now + seconds(entry);
        }
    }

    /// Those that are due.
    pub fn due(&mut self, now: Duration) -> Vec<Arc<str>> {
        let all = self.0.iter_mut();
        let due =
            all.filter_map(|(entry, due)| is_over(due, entry, now).then(|| Arc::clone(entry)));
        due.collect()
    }
}

#[cfg(test)]
mod tests {
    use soulkit::pos::BlockBox;

    use super::*;
    use crate::decide::Nobody;
    use crate::region::{Person, Region, RegionId, Shape};

    const ANNA: u128 = 1;
    const BEN: u128 = 2;

    /// A world with a town at x 0 to 9, Anna's shop in it at x 3 to 5, which is below it, and a
    /// market at x 4 to 12. Each flag is given as the region, its name and its value.
    fn world(flags: &[(&str, &str, &str)]) -> World {
        let key = WorldKey {
            index: 0,
            generation: 0,
        };
        let mut world = World::closed(key, "world");
        world.is_open = true;
        let regions = [("town", 0, 9, 0), ("shop", 3, 5, 2), ("market", 4, 12, 1)];
        for (name, from, to, priority) in regions {
            let (min, max) = (BlockPos::new(from, 0, 0), BlockPos::new(to, 100, 9));
            let shape = Shape::Box(BlockBox::new(min, max));
            let mut region = Region::new(RegionId::parse(name).unwrap(), shape);
            region.priority = priority;
            region.members.add(Person::Player(ANNA)).unwrap();
            for (_, flag, value) in flags.iter().filter(|(region, ..)| *region == name) {
                let flag = Flag::find(flag).unwrap();
                let value = Value::parse(flag.kind(), value, "world").unwrap();
                assert!(region.flags.set(flag, value));
            }
            world.regions.insert(region).unwrap();
        }
        let find = |name| world.regions.find(&RegionId::parse(name).unwrap()).unwrap();
        let (shop, town) = (find("shop"), find("town"));
        world.regions.set_parent(shop, Some(town)).unwrap();
        world
    }

    fn at(world: &World, x: i32) -> At<'_> {
        let block = BlockPos::new(x, 64, 5);
        At { world, block }
    }

    #[test]
    fn commands_run_once_for_each_region() {
        let world = world(&[
            ("town", "command-on-entry", "a"),
            ("shop", "command-on-entry", "b"),
            ("market", "command-on-entry", "c, d"),
            ("town", "console-command-on-exit", "x"),
            ("shop", "console-command-on-exit", "x"),
            ("market", "command-on-exit", "y"),
        ]);
        let runs = |from, to| {
            let acting = Acting::player(BEN, &Nobody);
            let [left, entered] = runs(&at(&world, from), &at(&world, to), &acting);
            let text = |lists: Vec<&List>| {
                let lines = lists.into_iter().flat_map(|list| list.iter());
                lines.map(|line| &**line).collect::<Vec<_>>().concat()
            };
            [left.player, left.console, entered.player, entered.console].map(text)
        };
        assert_eq!(runs(-1, 0), ["", "", "/a", ""]);
        assert_eq!(runs(0, 1), ["", "", "", ""]);
        // The highest priority comes first.
        assert_eq!(runs(-1, 4), ["", "", "/b/c/d/a", ""]);
        // The same words in the town around it.
        assert_eq!(runs(3, 2), ["", "", "", ""]);
        assert_eq!(runs(4, 13), ["/y", "/x", "", ""]);
        assert_eq!(runs(3, 12), ["", "/x", "/c/d", ""]);
    }

    #[test]
    fn a_region_sends_on_whoever_was_not_in_it() {
        let world = world(&[
            ("town", "teleport-on-entry", "100,1,1"),
            ("market", "teleport-on-entry", "200,1,1"),
            ("shop", "teleport-on-exit", "300,1,1"),
        ]);
        let leads = |from, to, leaves| {
            let acting = Acting::player(BEN, &Nobody);
            let leads = leads(&at(&world, from), &at(&world, to), leaves, &acting);
            leads
                .map(|lead| lead.place.at[0].to_string())
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(leads(-1, 0, true), "100");
        // The shop has the town's value, in which they are already. It counts before the market's.
        assert_eq!(leads(0, 3, true), "");
        assert_eq!(leads(3, 4, true), "");
        assert_eq!(leads(3, 6, true), "200 300");
        // The town counts again, and they were in it all the time.
        assert_eq!(leads(6, 1, true), "");
        assert_eq!(
            (leads(3, 2, true), leads(3, 2, false)),
            ("300".into(), String::new())
        );
        assert_eq!(leads(5, 12, true), "300");
        assert_eq!(leads(3, 10, true), "200 300");
    }

    #[test]
    fn pearls_vanish_only_on_entering_the_region_that_says_so() {
        let world = world(&[
            ("town", "chambered-enderpearl", "deny"),
            ("market", "chambered-enderpearl", "allow"),
        ]);
        let takes = |from, to| {
            let acting = Acting::player(ANNA, &Nobody);
            takes_pearls(&at(&world, from), &at(&world, to), &acting)
        };
        assert!(takes(-1, 0) && takes(-1, 3) && takes(12, 5));
        // Inside, on leaving, and where a region above permits it.
        assert!(!takes(0, 1) && !takes(0, 3) && !takes(0, -1) && !takes(-1, 6));
    }

    #[test]
    fn a_chain_ends_once_each_region_was_used() {
        let world = world(&[
            ("town", "teleport-on-entry", "12,64,5"),
            ("market", "teleport-on-entry", "0,64,5"),
        ]);
        let acting = Acting::player(BEN, &Nobody);
        let mut chain = Chain::default();
        let mut goes = |from: i32, to: i32| {
            let (from, to) = (at(&world, from), at(&world, to));
            chain.reach(&to);
            let mut leads = leads(&from, &to, true, &acting);
            leads.any(|lead| {
                #[allow(clippy::cast_possible_truncation, reason = "a small whole number")]
                let to = BlockPos::new(lead.place.at[0] as i32, 64, 5);
                chain.takes(&lead, world.key, to)
            })
        };
        assert!(goes(-1, 0) && goes(0, 12));
        // From town to market to town, which was used.
        assert!(!goes(12, 0));
        assert!(goes(-1, 0));
        // Somebody else teleports them.
        assert!(goes(0, 20) || goes(20, 0));
    }

    #[test]
    fn names_are_filled_in_and_unusual_ones_are_not() {
        let id = "00000000-0000-0000-0000-000000000002";
        let line = "give %player% x{username} %uuid% %health%";
        assert_eq!(
            fill(line, "Ben_1", BEN),
            format!("give Ben_1 xBen_1 {id} %health%")
        );
        assert_eq!(fill("kill {player}", "@a", BEN), format!("kill {id}"));
    }

    #[test]
    fn what_goes_on_inside() {
        let mut world = world(&[
            ("town", "play-sounds", "a 20, b -1"),
            ("shop", "console-command-repeat", "5 x"),
            ("market", "console-command-repeat", "5 x, 6 y"),
            ("market", "console-command-timer", "7 z"),
        ]);
        let of = |world: &World, x, is_held_up| {
            let acting = Acting::player(BEN, &Nobody);
            let inside = inside(&at(world, x), &acting, || is_held_up);
            let all = [&inside.sounds, &inside.repeats, &inside.timers];
            all.map(|list| list.join("|"))
        };
        // They are switched off unless an admin wants them.
        let sounds = "a 20 MASTER 3.4028235E38 1.0|b -1 MASTER 3.4028235E38 1.0";
        assert_eq!(of(&world, 4, true), [sounds, "", ""]);
        let mut settings = crate::settings::Settings::default();
        settings.extra_flags.switched_off = crate::settings::SwitchedOff::new([]);
        world.settings = Arc::new(settings);
        assert_eq!(of(&world, 4, true), [sounds, "5 x|6 y", "7 z"]);
        assert_eq!(of(&world, 4, false), [sounds, "", ""]);
        assert_eq!(of(&world, 20, true), ["", "", ""]);
    }

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn the_time_of_a_repeated_command_goes_on_outside() {
        let mut repeats = Repeats::default();
        let entry: Arc<str> = "5 x".into();
        let mut due = |at| repeats.is_due(BEN, &entry, ms(at));
        assert!(!due(0) && !due(1000) && !due(4000) && due(4990));
        assert!(!due(6000) && !due(9000) && due(10_010));
        // Away for long: once on returning, then after the whole time.
        assert!(due(60_000) && !due(61_000) && !due(64_000) && due(65_000));
    }

    #[test]
    fn repeated_commands_are_kept_for_so_many() {
        let mut repeats = Repeats::default();
        let entry: Arc<str> = "5 x".into();
        for player in 0..20_000 {
            assert!(!repeats.is_due(player, &entry, ms(0)));
        }
        assert_eq!(repeats.due.len(), Repeats::MOST);
        assert!(!repeats.is_due(20_000, &entry, ms(7000)));
        assert_eq!(repeats.due.len(), 1);
    }

    #[test]
    fn a_timer_begins_afresh() {
        let mut timers = Timers::default();
        let entry = |text: &str| Arc::<str>::from(text);
        timers.hold(vec![entry("3 a")], ms(0));
        timers.hold(vec![entry("3 a"), entry("2 b")], ms(1000));
        let due = |timers: &mut Timers, at| timers.due(ms(at)).join("|");
        assert_eq!(due(&mut timers, 2000), "");
        assert_eq!(due(&mut timers, 3000), "3 a|2 b");
        timers.restart(ms(4000));
        assert_eq!(due(&mut timers, 5000), "");
        assert_eq!(due(&mut timers, 6000), "2 b");
        timers.hold(vec![], ms(6000));
        assert!(timers.is_empty());
    }
}
