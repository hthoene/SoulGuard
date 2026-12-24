//! The placeholders `%soulguard_…%`: what other plugins show of the regions around a player.
//!
//! A new one is a line in [`ALL`].

use soulkit::pos::BlockPos;

use crate::decide::{Acting, Here, Identity, Protection};
use crate::flag::{Default, Flag, Kind, Standing, State};
use crate::region::{People, Region, RegionId};
use crate::rule::entering::is_in;
use crate::rule::movement::At;
use crate::view::{View, World, WorldKey};

/// Whose regions are asked for, and what only the server knows.
#[derive(Clone, Copy)]
#[expect(missing_debug_implementations, reason = "it holds closures")]
pub struct Asked<'a> {
    /// Where the player is.
    pub at: At<'a>,
    /// The player.
    pub player: u128,
    /// Names and groups of players.
    pub identity: &'a dyn Identity,
    /// The name of a player by UUID, if it is known without waiting.
    pub name_of: &'a dyn Fn(u128) -> Option<String>,
    /// The id of the world at the server.
    pub world_id: &'a dyn Fn() -> Option<String>,
    /// Whether regions do not hold the player up here. Asked only where they would.
    pub passes: &'a dyn Fn() -> bool,
    /// How many regions of this world the player owns. [`Asked::count`] finds out.
    pub count: &'a dyn Fn() -> usize,
}

type Read = fn(&Asked<'_>) -> String;

/// The placeholders without a name of their own in them.
const ALL: &[(&str, Read)] = &[
    ("region", |asked| {
        names(asked).into_iter().next().unwrap_or_default()
    }),
    ("regions", |asked| names(asked).join(", ")),
    ("owners", |asked| people(asked, |region| &region.owners)),
    ("members", |asked| people(asked, |region| &region.members)),
    ("can_build", |asked| {
        (asked.may_build() || (asked.passes)()).to_string()
    }),
    ("edit_region", edit_region),
    ("region_count", |asked| (asked.count)().to_string()),
];

/// Before the name of a flag.
const FLAG: &str = "flag_";

/// Before the name of a region. This one is about no player.
const PLAYERS: &str = "players_in_region_";

/// How many players are in the region a placeholder names, over all worlds that have one of this
/// name; `None` if it is another placeholder. `places` answers where the players are.
pub fn players_in<P>(name: &str, view: &View, places: impl FnOnce() -> P) -> Option<usize>
where
    P: IntoIterator<Item = (WorldKey, BlockPos)>,
{
    let Ok(id) = RegionId::parse(name.strip_prefix(PLAYERS)?) else {
        return Some(0);
    };
    let regions = view.worlds().filter_map(|world| {
        let set = &world.regions;
        Some((world.key, set, set.find(&id)?))
    });
    let regions: Vec<_> = regions.collect();
    if regions.is_empty() {
        return Some(0);
    }
    let is_inside = |&(key, block): &(WorldKey, BlockPos)| {
        let mut regions = regions.iter();
        regions.any(|&(world, set, region)| world == key && is_in(set, region, block))
    };
    Some(places().into_iter().filter(is_inside).count())
}

/// One of the placeholders.
#[derive(Clone, Copy, Debug)]
pub struct Placeholder(What);

#[derive(Clone, Copy, Debug)]
enum What {
    Known(Read),
    Flag(Flag),
}

impl Placeholder {
    /// The one with this name, given without `soulguard_`.
    pub fn find(name: &str) -> Option<Self> {
        if let Some(flag) = name.strip_prefix(FLAG) {
            let flag = Flag::find(flag).or_else(|| Flag::find(&flag.replace('_', "-")));
            return flag.map(|flag| Self(What::Flag(flag)));
        }
        let mut all = ALL.iter();
        all.find(|(known, _)| *known == name)
            .map(|&(_, read)| Self(What::Known(read)))
    }

    /// Its value, empty where nothing can be said.
    pub fn read(self, asked: &Asked<'_>) -> String {
        match self.0 {
            What::Known(read) => read(asked),
            What::Flag(flag) => flag_value(asked, flag),
        }
    }
}

impl<'a> Asked<'a> {
    /// The regions the player owns in this world. Looks at every region there.
    pub fn count(world: &World, player: u128, identity: &dyn Identity) -> usize {
        let acting = Acting::player(player, identity);
        let set = &world.regions;
        let own = set.iter();
        own.filter(|&(number, _)| acting.standing(set, number) == Standing::Owner)
            .count()
    }

    fn here(&self) -> Here<'a> {
        self.at.here()
    }

    fn world(&self) -> &'a World {
        self.at.world
    }

    fn block(&self) -> BlockPos {
        self.at.block
    }

    fn may_build(&self) -> bool {
        Protection::new(self.world(), self.identity).may_build(self.player, self.block())
    }
}

/// The names of the regions here, the highest first.
fn names(asked: &Asked<'_>) -> Vec<String> {
    let set = &asked.world().regions;
    let here = set.containing(asked.block()).into_iter();
    here.filter_map(|region| Some(set.get(region)?.id.to_string()))
        .collect()
}

/// The highest region here that the player may change with editing tools because they belong to it,
/// written as a selection. With this name `//wer` of SoulEdit asks every plugin that protects.
fn edit_region(asked: &Asked<'_>) -> String {
    let (world, acting) = (asked.world(), Acting::player(asked.player, asked.identity));
    let (set, needs) = (&world.regions, world.tools_need());
    let is_own = |region| acting.standing(set, region) >= needs.unwrap_or(Standing::Member);
    let mut here = set.containing(asked.block()).into_iter();
    let own = here.find(|&region| is_own(region));
    let shape = own.and_then(|region| Some(&set.get(region)?.shape));
    let selection = shape.and_then(|shape| shape.selection(&(asked.world_id)()?));
    selection.map(|area| area.to_string()).unwrap_or_default()
}

/// The people of the highest region here.
fn people(asked: &Asked<'_>, of: fn(&Region) -> &People) -> String {
    let set = &asked.world().regions;
    let first = set.containing(asked.block()).into_iter().next();
    let Some(people) = first.and_then(|region| set.get(region)).map(of) else {
        return String::new();
    };
    let name = |player| (asked.name_of)(player).unwrap_or_else(|| crate::store::uuid(player));
    let players = people.players().map(name);
    let names = people.names().iter().map(ToString::to_string);
    let groups = people.groups().iter().map(|group| format!("g:{group}"));
    let all: Vec<_> = players.chain(names).chain(groups).collect();
    all.join(", ")
}

/// What a flag comes to for the player here, its default included.
fn flag_value(asked: &Asked<'_>, flag: Flag) -> String {
    let (here, acting) = (asked.here(), Acting::player(asked.player, asked.identity));
    let shown = match flag.kind() {
        Kind::State => here
            .state(flag, &acting)
            .map(|state| state.name().to_owned()),
        Kind::List(_) => {
            let mut entries: Vec<String> = Vec::new();
            here.list(flag, &acting, |entry| {
                if !entries.iter().any(|known| **known == **entry) {
                    entries.push(entry.to_string());
                }
            })
            .then(|| entries.join(", "))
        }
        _ => here.value(flag, &acting).map(ToString::to_string),
    };
    shown.unwrap_or_else(|| match flag.default() {
        Default::Build if asked.may_build() => State::Allow.name().to_owned(),
        Default::Build => State::Deny.name().to_owned(),
        Default::State(state) => state.name().to_owned(),
        Default::Switch(on) => on.to_string(),
        Default::Whole(number) => number.to_string(),
        Default::Decimal(number) => number.to_string(),
        Default::Text(text) => text.to_owned(),
        Default::OurText | Default::Nothing => String::new(),
    })
}

#[cfg(test)]
mod tests {
    use soulkit::pos::BlockBox;

    use super::*;
    use crate::decide::Nobody;
    use crate::flag::{New, Value};
    use crate::region::{Person, RegionId, Shape};
    use crate::view::WorldKey;

    const ANNA: u128 = 1;
    const BEN: u128 = 2;

    #[test]
    fn a_player_reads_what_is_around_them() {
        let key = WorldKey {
            index: 0,
            generation: 0,
        };
        let mut world = World::closed(key, "world");
        world.is_open = true;
        for (name, from, to) in [("town", 0, 9), ("house", 5, 7)] {
            let area = BlockBox::new(BlockPos::new(from, 0, 0), BlockPos::new(to, 99, 9));
            let mut region = Region::new(RegionId::parse(name).unwrap(), Shape::Box(area));
            region.priority = i32::from(name == "house");
            region.owners.add(Person::Player(ANNA)).unwrap();
            if name == "house" {
                region.owners.add(Person::Player(7)).unwrap();
                region.members.add(Person::Name("kim".into())).unwrap();
                region.members.add(Person::Group("vip".into())).unwrap();
                for (flag, value) in [("greeting", "Hi"), ("pvp", "deny"), ("blocked-cmds", "a,b")]
                {
                    let flag = Flag::find(flag).unwrap();
                    let value = Value::parse(flag.kind(), value, "world").unwrap();
                    assert!(region.flags.set(flag, value));
                }
            }
            world.regions.insert(region).unwrap();
        }
        let read = |player, x, what: &str| {
            let asked = Asked {
                at: At {
                    world: &world,
                    block: BlockPos::new(x, 64, 5),
                },
                player,
                identity: &Nobody,
                name_of: &|player| (player == ANNA).then(|| "Anna".to_owned()),
                world_id: &|| Some("minecraft:overworld".to_owned()),
                passes: &|| false,
                count: &|| Asked::count(&world, player, &Nobody),
            };
            Placeholder::find(what).map(|one| one.read(&asked))
        };
        let seventh = "Anna, 00000000-0000-0000-0000-000000000007";
        for (player, x, what, expected) in [
            (BEN, 5, "region", "house"),
            (BEN, 5, "regions", "house, town"),
            (BEN, 20, "region", ""),
            (BEN, 5, "owners", seventh),
            (BEN, 5, "members", "kim, g:vip"),
            (BEN, 20, "members", ""),
            (BEN, 5, "can_build", "false"),
            (ANNA, 5, "can_build", "true"),
            (BEN, 20, "can_build", "true"),
            (ANNA, 5, "region_count", "2"),
            (BEN, 5, "region_count", "0"),
            (
                ANNA,
                5,
                "edit_region",
                "cuboid minecraft:overworld 5,0,0 7,99,9",
            ),
            (
                ANNA,
                1,
                "edit_region",
                "cuboid minecraft:overworld 0,0,0 9,99,9",
            ),
            (ANNA, 20, "edit_region", ""),
            (BEN, 5, "edit_region", ""),
            (BEN, 5, "flag_greeting", "Hi"),
            (BEN, 1, "flag_greeting", ""),
            (BEN, 5, "flag_pvp", "deny"),
            (BEN, 1, "flag_pvp", "deny"),
            (ANNA, 1, "flag_pvp", "allow"),
            (BEN, 5, "flag_blocked_cmds", "/a, /b"),
            (BEN, 1, "flag_entry", "allow"),
        ] {
            assert_eq!(
                read(player, x, what).as_deref(),
                Some(expected),
                "{what} {x}"
            );
        }
        let mut view = View::default();
        view.insert(world.clone());
        let places = [0, 5, 7, 9, 10].map(|x| (key, BlockPos::new(x, 64, 5)));
        let players = |name| players_in(name, &view, || places);
        assert_eq!(players("players_in_region_Town"), Some(4));
        assert_eq!(players("players_in_region_house"), Some(2));
        assert_eq!(players("players_in_region_inn"), Some(0));
        assert_eq!(players("players_in_region_%"), Some(0));
        assert_eq!(players("region"), None);
        assert_eq!(read(BEN, 5, "flag_worth"), None);
        assert_eq!(read(BEN, 5, "colour"), None);
    }

    #[test]
    fn flags_of_other_plugins_are_read_like_ours() {
        let new = New {
            name: "Shop-Tax",
            kind: "whole",
            default: Some("5"),
            group: Some("nonmembers"),
            help: "",
            plugin: "shops",
        };
        assert!(Placeholder::find("flag_shop_tax").is_none());
        let tax = Flag::add(&new).unwrap().0;
        let key = WorldKey {
            index: 0,
            generation: 0,
        };
        let mut world = World::closed(key, "world");
        world.is_open = true;
        let area = BlockBox::new(BlockPos::new(0, 0, 0), BlockPos::new(9, 99, 9));
        let mut town = Region::new(RegionId::parse("town").unwrap(), Shape::Box(area));
        town.owners.add(Person::Player(ANNA)).unwrap();
        assert!(town.flags.set(tax, Value::Whole(9)));
        world.regions.insert(town).unwrap();
        let read = |player, x| {
            let asked = Asked {
                at: At {
                    world: &world,
                    block: BlockPos::new(x, 64, 5),
                },
                player,
                identity: &Nobody,
                name_of: &|_| None,
                world_id: &|| None,
                passes: &|| false,
                count: &|| 0,
            };
            Placeholder::find("flag_shop_tax").unwrap().read(&asked)
        };
        assert_eq!(
            [read(BEN, 5), read(ANNA, 5), read(BEN, 20)],
            ["9", "5", "5"]
        );
    }
}
