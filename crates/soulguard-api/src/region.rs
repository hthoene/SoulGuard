//! Regions with everything they have, one by one and in lists.

use std::collections::BTreeMap;
use std::fmt::{self, Display};

use soulkit_api::sdk::calls::Data;
use soulkit_api::sdk::{Ctx, Uuid};
use soulkit_api::{
    Fault, Form, Function, Page, Shape, Unknown, Value, Version, Versions, Wrong, record, words,
};

use crate::SOULGUARD;

/// Somebody who owns a region or is a member of it. As text a UUID, `n:<name>` or `g:<group>`.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Person {
    /// A player by UUID.
    Player(Uuid),
    /// A player by name, as on servers without online mode and in old data.
    Name(String),
    /// Everybody in a permission group.
    Group(String),
    /// A kind this version does not know, as it was sent. Only in answers.
    Other(String),
}

impl PartialEq for Person {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Player(one), Self::Player(two)) => one.to_u128() == two.to_u128(),
            (Self::Name(one), Self::Name(two))
            | (Self::Group(one), Self::Group(two))
            | (Self::Other(one), Self::Other(two)) => one == two,
            _ => false,
        }
    }
}

impl From<Uuid> for Person {
    fn from(player: Uuid) -> Self {
        Self::Player(player)
    }
}

impl Display for Person {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Player(uuid) => {
                let hex = format!("{:032x}", uuid.to_u128());
                for (index, digit) in hex.chars().enumerate() {
                    if matches!(index, 8 | 12 | 16 | 20) {
                        f.write_str("-")?;
                    }
                    write!(f, "{digit}")?;
                }
                Ok(())
            }
            Self::Name(name) => write!(f, "n:{name}"),
            Self::Group(group) => write!(f, "g:{group}"),
            Self::Other(text) => f.write_str(text),
        }
    }
}

impl Value for Person {
    fn form() -> Form {
        Form::new("somebody as text: a UUID, `n:<name>` or `g:<permission group>`")
    }

    fn into_data(self) -> Data {
        Data::Text(self.to_string())
    }

    fn read(data: &Data, unknown: Unknown) -> Result<Self, Wrong> {
        let text = String::read(data, unknown)?;
        match text.split_once(':') {
            Some(("n" | "g", "")) => return Err(Wrong::new("nothing stands behind the colon")),
            Some(("n", name)) => return Ok(Self::Name(name.to_owned())),
            Some(("g", group)) => return Ok(Self::Group(group.to_owned())),
            _ => {}
        }
        match Uuid::read(data, unknown) {
            Ok(uuid) => Ok(Self::Player(uuid)),
            Err(_) if unknown == Unknown::Skipped => Ok(Self::Other(text)),
            Err(_) => Err(Wrong::new(
                "it is neither a UUID nor n:<name> nor g:<permission group>",
            )),
        }
    }

    fn size(&self) -> usize {
        5 + match self {
            Self::Player(_) => 36,
            Self::Name(text) | Self::Group(text) | Self::Other(text) => 2 + text.len(),
        }
    }
}

record! {
    /// A region.
    #[non_exhaustive]
    pub struct Region {
        /// Its name. Upper and lower case make no difference between two names.
        name: String,
        /// Its blocks. Missing for a template and for `__global__`, the region for the whole world.
        area: Option<Shape>,
        /// Its rank: the higher one decides.
        priority: i32 = 0,
        /// The name of its parent.
        parent: Option<String>,
        /// Its owners.
        owners: Vec<Person> = Vec::new(),
        /// Its members who are no owners.
        members: Vec<Person> = Vec::new(),
        /// The flags it sets itself, without those of its parents: each by its name, with the value as
        /// players type it.
        flags: BTreeMap<String, String> = BTreeMap::new(),
        /// For whom flags hold, where that is not as usual for the flag: `all`, `members`, `owners`,
        /// `nonmembers` or `nonowners`.
        groups: BTreeMap<String, String> = BTreeMap::new(),
        /// Only in answers, if they were asked for: the versions of the parts above, by their names, and
        /// of each flag and group that is set, `flags.pvp`. `flags` stands for all flags together, and
        /// `groups` for all groups. What is not in it is not there: its version is `none`.
        versions: Versions = Versions::new(),
    }
}

impl Region {
    /// A region with nothing but a name.
    pub const fn new(name: String) -> Self {
        Self {
            name,
            area: None,
            priority: 0,
            parent: None,
            owners: Vec::new(),
            members: Vec::new(),
            flags: BTreeMap::new(),
            groups: BTreeMap::new(),
            versions: Versions::new(),
        }
    }

    /// The version of one of its values, `flags.pvp`, if versions were asked for.
    pub fn version(&self, field: &str) -> Version {
        let version = self.versions.get(field).cloned();
        version.unwrap_or_else(Version::none)
    }
}

record! {
    /// Which region is meant.
    pub struct Which {
        /// The id of the world, `minecraft:overworld`.
        world: String,
        /// The name of the region.
        name: String,
        /// Whether the answer has the versions of all values.
        versions: bool = false,
    }
}

impl Which {
    /// The region with this name.
    pub fn of(world: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            world: world.into(),
            name: name.into(),
            versions: false,
        }
    }

    /// With the versions of its values.
    #[must_use]
    pub fn with_versions(self) -> Self {
        Self {
            versions: true,
            ..self
        }
    }
}

words! {
    /// A part of a region.
    pub enum Part {
        /// `area`.
        Area = "area",
        /// `priority`.
        Priority = "priority",
        /// `parent`.
        Parent = "parent",
        /// `owners`.
        Owners = "owners",
        /// `members`.
        Members = "members",
        /// `flags` and `groups`.
        Flags = "flags",
    }
}

record! {
    /// Which regions of a world to list. [`List::of`] means all of them. Several conditions hold
    /// together.
    pub struct List {
        /// The id of the world.
        world: String,
        /// Only those with a block in this area, which lies in the same world.
        area: Option<Shape>,
        /// Only those this player owns, also through a permission group or a parent.
        owner: Option<Uuid>,
        /// Only those this player is a member or an owner of, also through a permission group or a
        /// parent.
        member: Option<Uuid>,
        /// Only those behind this name, in the order of the alphabet: `next` of the part before.
        after: Option<String>,
        /// How many at most, up to 1000. There can be fewer although others follow.
        count: u32 = 100,
        /// Only these parts of each region, and its name, which saves time. What is left out looks as
        /// if the region had none. Missing: everything.
        only: Option<Vec<Part>>,
        /// Whether each region has the versions of these parts.
        versions: bool = false,
    }
}

impl List {
    /// All regions of a world.
    pub fn of(world: impl Into<String>) -> Self {
        Self {
            world: world.into(),
            area: None,
            owner: None,
            member: None,
            after: None,
            count: 100,
            only: None,
            versions: false,
        }
    }
}

/// One region; [`region`] asks for it.
pub const GET: Function<Which, Region> = Function::restricted(
    "region.get",
    "A region with everything it has. `not-found` if there is none of this name.",
);

/// A part of the regions of a world; [`regions`] asks for all parts.
pub const LIST: Function<List, Page<Region>> = Function::restricted(
    "regions.list",
    "The regions of a world by name, in parts. It looks at every region there, so it is nothing \
     for each step of a player.",
);

/// The region with this name.
pub fn region(ctx: &Ctx<'_>, world: &str, name: &str) -> Result<Region, Fault> {
    SOULGUARD.call(ctx, &GET, Which::of(world, name))
}

/// All regions a list asks for, one part after another.
pub fn regions(ctx: &Ctx<'_>, list: &List) -> Result<Vec<Region>, Fault> {
    Page::all(|after| {
        let after = after.or_else(|| list.after.clone());
        SOULGUARD.call(
            ctx,
            &LIST,
            List {
                after,
                ..list.clone()
            },
        )
    })
}
