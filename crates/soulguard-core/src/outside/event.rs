//! The data of SoulGuard's own events: lines of `key=value`. Where a value can have several
//! lines, `\n` stands for the end of one, and `\\` for `\`.

use std::fmt::{Display, Write as _};

use soulkit::pos::BlockPos;

use crate::region::{People, RegionId};
use crate::rule::movement::At;
use crate::set::{Change, RegionNo, RegionSet};
use crate::store::uuid;

/// Regions have changed.
pub const REGION: &str = "soulguard:region";
/// A player is about to come into a region or out of one. Whoever cancels it keeps them back.
pub const CROSS: &str = "soulguard:cross";
/// A player has come into a region or out of one.
pub const CROSSED: &str = "soulguard:crossed";
/// A player may not hit another one here. Whoever cancels it lets the hit happen.
pub const PVP: &str = "soulguard:pvp";

/// The lines of one event.
struct Lines(String);

impl Lines {
    fn of(key: &str, value: impl Display) -> Self {
        Self(String::new()).with(key, value)
    }

    fn with(mut self, key: &str, value: impl Display) -> Self {
        let value = value.to_string();
        let value = value.replace('\\', "\\\\").replace('\r', "");
        let value = value.replace('\n', "\\n");
        // Writing into a text does not fail.
        let _ = writeln!(self.0, "{key}={value}");
        self
    }

    /// Names the plugin that is behind it.
    fn by(self, plugin: Option<&str>) -> Self {
        match plugin {
            Some(plugin) => self.with("by", plugin),
            None => self,
        }
    }
}

/// A region of a world, whose id at the server is `world`, has changed, by the plugin with this
/// id if it was one. `None` if it is not where the change says.
pub fn one_region(
    world: &str,
    change: Change,
    (old, new): (&RegionSet, &RegionSet),
    by: Option<&str>,
) -> Option<String> {
    let (what, set, number) = match change {
        Change::Made(number) => ("made", new, number),
        Change::Changed(number) => ("changed", new, number),
        Change::Removed(number) => ("removed", old, number),
    };
    let region = set.get(number)?;
    let parent = set.parent(number).and_then(|parent| set.get(parent));
    let shape = region.shape.selection(world);
    let mut lines = Lines::of("change", what)
        .with("world", world)
        .with("region", &region.id)
        .with(
            "shape",
            shape.map_or_else(String::new, |shape| shape.to_string()),
        )
        .with("priority", region.priority)
        .with("parent", parent.map_or("", |parent| parent.id.as_str()))
        .with("owners", people(&region.owners))
        .with("members", people(&region.members));
    for flag in region.flags.all().iter() {
        if let Some(value) = region.flags.get(flag) {
            lines = lines.with(&format!("flag.{flag}"), value);
            if let Some(group) = region.flags.own_group(flag) {
                lines = lines.with(&format!("group.{flag}"), group.name());
            }
        }
    }
    Some(lines.by(by).0)
}

/// Everything about the regions of a world can be different: they were read, or many of them
/// have changed at once.
pub fn all_regions(world: &str, by: Option<&str>) -> String {
    Lines::of("change", "all").with("world", world).by(by).0
}

/// A player comes from one place to another, each with its world's id at the server; `None` if
/// that leads into no region and out of none.
pub fn crossing(
    player: u128,
    way: &str,
    from: Option<(&At<'_>, &str)>,
    to: (&At<'_>, &str),
) -> Option<String> {
    let entered = to.0.names_without(from.map(|from| from.0));
    let left = from.map_or_else(Vec::new, |from| from.0.names_without(Some(to.0)));
    if entered.is_empty() && left.is_empty() {
        return None;
    }
    let mut lines = Lines::of("player", uuid(player)).with("way", way);
    if let Some((from, world)) = from {
        lines = lines
            .with("from-world", world)
            .with("from", block(from.block));
    }
    let lines = lines
        .with("world", to.1)
        .with("to", block(to.0.block))
        .with("left", names(&left))
        .with("entered", names(&entered));
    Some(lines.0)
}

/// A region refuses that one player hurts another. `at` is the place that refuses: that of the
/// victim, or that of the attacker where nobody may hit from.
pub fn pvp(
    (attacker, victim): (u128, u128),
    world: &str,
    at: BlockPos,
    (set, region): (&RegionSet, Option<RegionNo>),
) -> String {
    let region = region.and_then(|region| set.get(region));
    Lines::of("attacker", uuid(attacker))
        .with("victim", uuid(victim))
        .with("world", world)
        .with("at", block(at))
        .with("region", region.map_or("", |region| region.id.as_str()))
        .0
}

fn block(at: BlockPos) -> String {
    format!("{},{},{}", at.x, at.y, at.z)
}

/// Separated by spaces, which no name has, unlike commas.
fn names(ids: &[&RegionId]) -> String {
    let ids: Vec<_> = ids.iter().map(|id| id.as_str()).collect();
    ids.join(" ")
}

/// As they are typed: UUIDs, `n:` before names and `g:` before permission groups.
fn people(people: &People) -> String {
    let players = people.players().map(uuid);
    let names = people.names().iter().map(|name| format!("n:{name}"));
    let groups = people.groups().iter().map(|group| format!("g:{group}"));
    let all: Vec<_> = players.chain(names).chain(groups).collect();
    all.join(",")
}

#[cfg(test)]
mod tests {
    use soulkit::pos::BlockBox;

    use super::*;
    use crate::flag::{self, Value};
    use crate::region::{Person, Region, Shape};
    use crate::view::{World, WorldKey};

    const OVERWORLD: &str = "minecraft:overworld";

    fn region(name: &str, from: i32, to: i32) -> Region {
        let area = BlockBox::new(BlockPos::new(from, 0, 0), BlockPos::new(to, 99, 9));
        Region::new(RegionId::parse(name).unwrap(), Shape::Box(area))
    }

    #[test]
    fn a_region_is_told_with_everything_it_has() {
        let mut old = RegionSet::default();
        let town = old.insert(region("Town", 0, 9)).unwrap();
        let mut house = region("house", 3, 5);
        house.priority = 2;
        house.owners.add(Person::Player(1)).unwrap();
        house.members.add(Person::Group("vip".into())).unwrap();
        let text = Value::Text("Hi,\nC:\\".into());
        assert!(house.flags.set(flag::GREETING, text));
        let mut new = old.clone();
        let house = new.insert(house).unwrap();
        new.set_parent(house, Some(town)).unwrap();
        let told = one_region(OVERWORLD, Change::Made(house), (&old, &new), None).unwrap();
        assert_eq!(
            told,
            "change=made\nworld=minecraft:overworld\nregion=house\n\
             shape=cuboid minecraft:overworld 3,0,0 5,99,9\npriority=2\nparent=Town\n\
             owners=00000000-0000-0000-0000-000000000001\nmembers=g:vip\n\
             flag.greeting=Hi,\\nC:\\\\\n"
        );
        assert_eq!(
            one_region(OVERWORLD, Change::Removed(house), (&old, &new), None),
            None
        );
        let gone = one_region(
            OVERWORLD,
            Change::Removed(house),
            (&new, &old),
            Some("rent"),
        );
        let gone = gone.unwrap();
        assert!(gone.starts_with("change=removed\n") && gone.contains("\nregion=house\n"));
        assert!(gone.ends_with("\nby=rent\n"));
    }

    #[test]
    fn a_step_names_what_is_entered_and_left() {
        let key = WorldKey {
            index: 0,
            generation: 0,
        };
        let mut world = World::closed(key, "world");
        for (name, from, to) in [("town", 0, 9), ("a,b", 5, 7), ("house", 5, 7)] {
            world.regions.insert(region(name, from, to)).unwrap();
        }
        let at = |x| At {
            world: &world,
            block: BlockPos::new(x, 64, 5),
        };
        let step = |from: Option<i32>, to| {
            let from = from.map(at);
            let from = from.as_ref().map(|from| (from, OVERWORLD));
            let told = crossing(1, "walk", from, (&at(to), OVERWORLD))?;
            let rest = told.split_once("\nleft=")?.1;
            Some(rest.trim_end().replace("\nentered=", " > "))
        };
        assert_eq!(step(Some(4), 3), None);
        assert_eq!(step(Some(-1), 0).as_deref(), Some(" > town"));
        assert_eq!(
            step(Some(5), 9).as_deref().map(str::len),
            Some("a,b house > ".len())
        );
        assert_eq!(step(None, 20), None);
        assert_eq!(step(None, 0).as_deref(), Some(" > town"));
    }
}
