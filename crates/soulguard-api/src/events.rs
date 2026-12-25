//! What SoulGuard tells on its own.

use soulkit_api::sdk::calls::Data;
use soulkit_api::sdk::{BlockPos, Uuid};
use soulkit_api::{Event, Lines, Shape, Unknown, Value, Wrong, record, words};

use crate::region::{Person, Region};

words! {
    /// What has become of a region.
    pub enum What {
        /// It is new.
        Made = "made",
        /// Something about it is different.
        Changed = "changed",
        /// It is gone; what is told of it is the last there was.
        Removed = "removed",
        /// Regions were read from the file, or more than a hundred have changed at once. No region is
        /// named: ask for those that matter.
        All = "all",
    }
}

record! {
    /// Regions of a world have changed.
    #[non_exhaustive]
    pub struct RegionChanged {
        /// What has become of it.
        change: What,
        /// The id of the world.
        world: String,
        /// The id of the plugin that did it through this interface. `None` for commands and files.
        by: Option<String>,
        /// The region, unless it is about all of them.
        region: Option<Region>,
    }
}

words! {
    /// How a player comes from one place to another.
    pub enum Way {
        /// On foot, swimming, flying.
        Walk = "walk",
        /// On or in something.
        Ride = "ride",
        /// By a teleport or a portal.
        Teleport = "teleport",
        /// After dying.
        Respawn = "respawn",
    }
}

record! {
    /// A player comes into regions or out of some. One step, however many regions it is about.
    #[non_exhaustive]
    pub struct Crossing {
        /// Who.
        player: Uuid,
        /// How.
        way: Way,
        /// The id of the world they come from, if that is known.
        from_world: Option<String>,
        /// The block they come from, if that is known.
        from: Option<BlockPos>,
        /// The id of the world they go to.
        world: String,
        /// The block they go to.
        to: BlockPos,
        /// The regions they leave.
        left: Vec<String>,
        /// The regions they enter.
        entered: Vec<String>,
    }
}

record! {
    /// A region refuses that a player hurts another one.
    #[non_exhaustive]
    pub struct Fight {
        /// Who hurts.
        attacker: Uuid,
        /// Who is hurt.
        victim: Uuid,
        /// The id of the world.
        world: String,
        /// The place that refuses: that of the victim or, where nobody may hit from, of the attacker.
        at: BlockPos,
        /// The region that decides, if it is one.
        region: Option<String>,
    }
}

record! {
    /// The file with the regions of a world was written, or could not be.
    #[non_exhaustive]
    pub struct Saved {
        /// The id of the world.
        world: String,
        /// Whether the regions are on the disk, as they were a moment ago.
        saved: bool,
        /// Why not.
        text: Option<String>,
    }
}

impl Saved {
    /// The file was written, or could not be for this reason.
    pub const fn new(world: String, text: Option<String>) -> Self {
        let saved = text.is_none();
        Self { world, saved, text }
    }
}

/// The regions of a world were saved, or could not be. It has fields and no other name.
pub const SAVED: Event<Saved> = Event::new(
    "soulguard:saved",
    "The file with the regions of a world was written, or could not be. The second is told once and \
     not for each attempt.",
);

/// Regions have changed, a moment ago. The plugin that has changed them hears it as well.
pub const REGION: Event<RegionChanged> = Event::of_lines(
    "soulguard:region",
    "Regions of a world have changed.",
    changed,
)
.and_fields("soulguard:region-fields");

/// A player is about to come into a region or out of one, and regions permit it. Whoever cancels it
/// keeps them where they are.
pub const CROSS: Event<Crossing> = Event::of_lines(
    "soulguard:cross",
    "A player is about to come into a region or out of one. Cancelling keeps them back.",
    crossing,
)
.and_fields("soulguard:cross-fields");

/// A player has come into a region or out of one.
pub const CROSSED: Event<Crossing> = Event::of_lines(
    "soulguard:crossed",
    "A player has come into a region or out of one.",
    crossing,
)
.and_fields("soulguard:crossed-fields");

/// A region refuses that a player hurts another one. Whoever cancels it permits it.
pub const PVP: Event<Fight> = Event::of_lines(
    "soulguard:pvp",
    "A region refuses that a player hurts another one. Cancelling permits it.",
    fight,
)
.and_fields("soulguard:pvp-fields");

fn changed(lines: &Lines<'_>) -> Result<RegionChanged, Wrong> {
    let named = lines.get("region");
    Ok(RegionChanged {
        change: What::from(lines.need("change")?.as_str()),
        world: lines.need("world")?,
        by: lines.get("by"),
        region: named.map(|name| region(lines, name)).transpose()?,
    })
}

fn fight(lines: &Lines<'_>) -> Result<Fight, Wrong> {
    Ok(Fight {
        attacker: read(lines, "attacker")?,
        victim: read(lines, "victim")?,
        world: lines.need("world")?,
        at: block(lines, "at")?,
        region: lines.get("region").filter(|name| !name.is_empty()),
    })
}

fn region(lines: &Lines<'_>, name: String) -> Result<Region, Wrong> {
    let filled = |key: &str| lines.get(key).filter(|value| !value.is_empty());
    let area = filled("shape").map(|text| text.parse::<Shape>());
    let people = |key: &str| -> Result<Vec<Person>, Wrong> {
        let all = filled(key).unwrap_or_default();
        let each = all.split(',').filter(|one| !one.is_empty());
        each.map(|one| value(key, one.to_owned())).collect()
    };
    Ok(Region {
        area: area.transpose().map_err(|wrong| wrong.within("shape"))?,
        priority: filled("priority")
            .and_then(|text| text.parse().ok())
            .unwrap_or_default(),
        parent: filled("parent"),
        owners: people("owners")?,
        members: people("members")?,
        flags: owned(lines.behind("flag.")),
        groups: owned(lines.behind("group.")),
        ..Region::new(name)
    })
}

fn owned<'a, C: FromIterator<(String, String)>>(
    pairs: impl Iterator<Item = (&'a str, String)>,
) -> C {
    pairs.map(|(key, value)| (key.to_owned(), value)).collect()
}

fn crossing(lines: &Lines<'_>) -> Result<Crossing, Wrong> {
    let names = |key: &str| {
        let names = lines.get(key).unwrap_or_default();
        names.split_whitespace().map(str::to_owned).collect()
    };
    let from = lines.get("from").map(|_| block(lines, "from"));
    Ok(Crossing {
        player: read(lines, "player")?,
        way: Way::from(lines.need("way")?.as_str()),
        from_world: lines.get("from-world"),
        from: from.transpose()?,
        world: lines.need("world")?,
        to: block(lines, "to")?,
        left: names("left"),
        entered: names("entered"),
    })
}

fn read<T: Value>(lines: &Lines<'_>, key: &str) -> Result<T, Wrong> {
    value(key, lines.need(key)?)
}

fn value<T: Value>(key: &str, text: String) -> Result<T, Wrong> {
    T::read(&Data::Text(text), Unknown::Skipped).map_err(|wrong| wrong.within(key))
}

/// A block as `x,y,z`.
fn block(lines: &Lines<'_>, key: &str) -> Result<BlockPos, Wrong> {
    let text = lines.need(key)?;
    let mut numbers = text.split(',').map(str::parse);
    match (
        numbers.next(),
        numbers.next(),
        numbers.next(),
        numbers.next(),
    ) {
        (Some(Ok(x)), Some(Ok(y)), Some(Ok(z)), None) => Ok(BlockPos { x, y, z }),
        _ => Err(Wrong::new("it is no block x,y,z").within(key)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Lines<'_> {
        Lines::new(text.as_bytes()).unwrap()
    }

    #[test]
    fn events_are_read_from_their_lines() {
        let id = "00000000-0000-0000-0000-000000000001";
        let told = format!(
            "change=made\nworld=minecraft:overworld\nregion=house\n\
             shape=cuboid minecraft:overworld 3,0,0 5,99,9\npriority=2\nparent=\n\
             owners={id},g:vip\nmembers=\nflag.greeting=Hi\\nyou\ngroup.greeting=members\nby=rent\n"
        );
        let told = changed(&lines(&told)).unwrap();
        let region = told.region.unwrap();
        assert_eq!(
            (told.change, told.by.as_deref()),
            (What::Made, Some("rent"))
        );
        assert_eq!((region.priority, &region.parent), (2, &None));
        assert_eq!(region.owners[1], Person::Group("vip".to_owned()));
        assert_eq!(region.flags["greeting"], "Hi\nyou");
        assert!(region.area.is_some() && region.members.is_empty());
        let all = changed(&lines("change=all\nworld=w\n")).unwrap();
        assert!(all.region.is_none() && all.change == What::All);

        let step = format!("player={id}\nway=walk\nworld=w\nto=1,-2,3\nleft=\nentered=a b\n");
        let step = crossing(&lines(&step)).unwrap();
        let BlockPos { x, y, z } = step.to;
        assert_eq!(([x, y, z], step.from.is_none()), ([1, -2, 3], true));
        assert_eq!((step.left.len(), step.entered.len()), (0, 2));
        let wrong = format!("attacker={id}\nvictim={id}\nworld=w\nat=1,2\nregion=\n");
        let wrong = fight(&lines(&wrong)).unwrap_err();
        assert_eq!(wrong.to_string(), "the field at: it is no block x,y,z");
    }
}
